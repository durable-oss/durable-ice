//! Conversions from stylesheet values to iced types.

use durable_ice_style::{Declarations, Sides};
use iced::widget::container;
use iced::{Background, Border, Padding, border as iced_border};

/// Converts a stylesheet color to an iced one.
///
/// # Examples
///
/// ```
/// let c = durable_ice_iced::color(durable_ice_style::Color::WHITE);
/// assert_eq!(c, iced::Color::WHITE);
/// ```
pub fn color(c: durable_ice_style::Color) -> iced::Color {
    iced::Color::from_rgba(c.r, c.g, c.b, c.a)
}

/// Multiplies a color's alpha by the declared opacity, if any.
///
/// Every color an adapter draws goes through this, which is how `op-50`
/// fades a whole widget: iced has no per-widget opacity of its own.
///
/// # Examples
///
/// ```
/// use durable_ice_style::Declarations;
/// let d = Declarations { opacity: Some(0.5), ..Default::default() };
/// assert_eq!(durable_ice_iced::fade(iced::Color::WHITE, &d).a, 0.5);
/// ```
pub fn fade(c: iced::Color, d: &Declarations) -> iced::Color {
    match d.opacity {
        Some(o) => iced::Color { a: c.a * o, ..c },
        None => c,
    }
}

/// The declared background, faded, or `fallback` faded.
///
/// Gradients pass through unfaded: iced's gradient stops are not
/// reachable to scale.
///
/// # Examples
///
/// ```
/// use durable_ice_style::{Color, Declarations};
/// let d = Declarations { background: Some(Color::WHITE), ..Default::default() };
/// let bg = durable_ice_iced::background(&d, None);
/// assert_eq!(bg, Some(iced::Background::Color(iced::Color::WHITE)));
/// ```
pub fn background(d: &Declarations, fallback: Option<Background>) -> Option<Background> {
    d.background
        .map(|c| Background::Color(color(c)))
        .or(fallback)
        .map(|bg| match bg {
            Background::Color(c) => Background::Color(fade(c, d)),
            gradient => gradient,
        })
}

/// The declared text color, faded, or `fallback` faded.
///
/// # Examples
///
/// ```
/// use durable_ice_style::Declarations;
/// let d = Declarations { opacity: Some(0.5), ..Default::default() };
/// let c = durable_ice_iced::text_color(&d, Some(iced::Color::WHITE));
/// assert_eq!(c.map(|c| c.a), Some(0.5));
/// assert_eq!(durable_ice_iced::text_color(&d, None), None);
/// ```
pub fn text_color(d: &Declarations, fallback: Option<iced::Color>) -> Option<iced::Color> {
    d.text_color.map(color).or(fallback).map(|c| fade(c, d))
}

/// The iced style for a plain box: transparent and borderless unless the
/// declarations say otherwise. Containers, tab bars and radio groups are
/// all drawn with it.
///
/// # Examples
///
/// ```
/// use durable_ice_style::{Color, Declarations};
/// let unstyled = durable_ice_iced::container_style(&Declarations::default());
/// assert_eq!((unstyled.background, unstyled.border.width), (None, 0.0));
///
/// let d = Declarations { background: Some(Color::WHITE), ..Default::default() };
/// assert!(durable_ice_iced::container_style(&d).background.is_some());
/// ```
pub fn container_style(d: &Declarations) -> container::Style {
    container::Style {
        background: background(d, None),
        text_color: text_color(d, None),
        border: border(d, Border::default()),
        ..container::Style::default()
    }
}

/// Builds padding from declared sides, taking unset sides from `fallback`.
///
/// # Examples
///
/// ```
/// use durable_ice_style::Sides;
/// let p = durable_ice_iced::padding(&Sides { top: Some(2.0), ..Sides::default() }, 8.0.into());
/// assert_eq!((p.top, p.left), (2.0, 8.0));
/// ```
pub fn padding(sides: &Sides, fallback: Padding) -> Padding {
    Padding {
        top: sides.top.unwrap_or(fallback.top),
        right: sides.right.unwrap_or(fallback.right),
        bottom: sides.bottom.unwrap_or(fallback.bottom),
        left: sides.left.unwrap_or(fallback.left),
    }
}

/// Builds a border from declarations, taking unset parts from `fallback`.
/// The color is faded.
///
/// # Examples
///
/// ```
/// use durable_ice_style::Declarations;
/// let d = Declarations { border_width: Some(2.0), ..Default::default() };
/// let b = durable_ice_iced::border(&d, iced::Border::default());
/// assert_eq!(b.width, 2.0);
/// ```
pub fn border(d: &Declarations, fallback: Border) -> Border {
    Border {
        color: fade(d.border_color.map_or(fallback.color, color), d),
        width: d.border_width.unwrap_or(fallback.width),
        radius: d.radius.map_or(fallback.radius, iced_border::radius),
    }
}
