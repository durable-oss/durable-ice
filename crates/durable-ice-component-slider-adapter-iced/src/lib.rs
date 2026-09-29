//! Draws a [`durable_ice_component_slider::Slider`] with iced's slider.
//!
//! The view reports a drag or a click on the rail as [`Intent::Set`] with
//! the value iced computed, and the model snaps and clamps it. The model
//! stays the judge of which values exist; the view passes the model's
//! step to iced only so the handle moves in the same steps while it is
//! dragged.
//!
//! # How declarations map onto the slider
//!
//! A slider has a rail and a handle. `background` colors the rail beyond
//! the handle; `accent` colors the rail up to the handle, and the handle
//! itself, since both show the value. `border` and `border-width` outline
//! the handle, and `radius` rounds the rail. Text color, padding and font
//! size have nothing to change.
//!
//! | iced status | states     |
//! | ----------- | ---------- |
//! | `Active`    | idle       |
//! | `Hovered`   | `hover`    |
//! | `Dragged`   | `active`   |
//! | any, while disabled | `disabled` |
//!
//! iced's slider has no disabled status and always reports a drag, so a
//! disabled slider is drawn `disabled` in every status and covered so the
//! pointer cannot reach it. A slider given no
//! [`on_intent`](SliderView::on_intent) has no message to report a drag
//! with, so it is drawn as its rail alone, filled to the value, in the
//! `disabled` state.
//!
//! # Keyboard
//!
//! iced's slider cannot take focus. It moves a step on Up and Down while
//! the pointer is over it, and those arrive as [`Intent::Set`] like a
//! drag. For the rest of WAI-ARIA's keys, an app that manages focus can
//! feed key presses through [`Slider::on_key`] and apply the result.
//!
//! # Examples
//!
//! ```no_run
//! use durable_ice_component_slider::{Intent, Slider};
//! use durable_ice_component_slider_adapter_iced::slider;
//! use durable_ice_iced::Sheet;
//!
//! #[derive(Debug, Clone)]
//! enum Message { Volume(Intent) }
//!
//! fn view<'a>(sheet: &'a Sheet, volume: &'a Slider) -> iced::Element<'a, Message> {
//!     slider(sheet, volume).on_intent(Message::Volume).into()
//! }
//! ```

#![forbid(unsafe_code)]

use durable_ice_component_slider::{Intent, Slider};
use durable_ice_core::Component;
use durable_ice_iced::{Sheet, background, color, fade};
use durable_ice_style::{Declarations, State};
use iced::widget::slider::{Handle, Rail, Status};
use iced::widget::{
    container as iced_container, opaque, progress_bar, slider as iced_slider, space, stack,
};
use iced::{Border, Element, Length, Theme, alignment, border as iced_border};

/// The height iced gives a slider, which the rail-only view keeps so a
/// slider does not change size when it loses its handler.
const HEIGHT: f32 = 16.0;

/// A slider view, styled by the `slider` rule and, optionally, one
/// `slider/VARIANT` rule. Build one with [`slider`].
pub struct SliderView<'a, Message> {
    sheet: &'a Sheet,
    model: &'a Slider,
    variant: Option<String>,
    width: Length,
    on_intent: Option<Box<dyn Fn(Intent) -> Message + 'a>>,
}

/// A view of `model`.
///
/// # Examples
///
/// ```
/// use durable_ice_component_slider::{Intent, Slider};
/// use durable_ice_component_slider_adapter_iced::slider;
/// use durable_ice_iced::Sheet;
/// # #[derive(Clone)] enum Message { Volume(Intent) }
/// let sheet = Sheet::default();
/// let volume = Slider::new(0.0..=100.0).value(40.0);
/// let view: iced::Element<'_, Message> = slider(&sheet, &volume)
///     .variant("compact")
///     .width(240)
///     .on_intent(Message::Volume)
///     .into();
/// ```
#[must_use]
pub fn slider<'a, Message>(sheet: &'a Sheet, model: &'a Slider) -> SliderView<'a, Message> {
    SliderView {
        sheet,
        model,
        variant: None,
        width: Length::Fill,
        on_intent: None,
    }
}

impl<'a, Message> SliderView<'a, Message> {
    /// Styles the slider with `slider/VARIANT` over `slider`.
    #[must_use]
    pub fn variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into());
        self
    }

    /// Sets the width. A slider fills the width it is given by default.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Turns what the user did into a message. Without it the slider is
    /// drawn disabled, as its rail alone.
    #[must_use]
    pub fn on_intent(mut self, f: impl Fn(Intent) -> Message + 'a) -> Self {
        self.on_intent = Some(Box::new(f));
        self
    }

    /// Whether the slider is drawn inert: disabled, or with nowhere to
    /// send what the user does.
    fn inert(&self) -> bool {
        self.model.disabled || self.on_intent.is_none()
    }

    /// The declarations for each iced status, in [`STATUSES`] order; all
    /// of them disabled while [`Self::inert`].
    fn resolve(&self) -> [Declarations; 3] {
        let variant = self.variant.as_deref();
        let inert = self.inert();
        STATUSES.map(|(_, states)| {
            let states = if inert { &[State::Disabled] } else { states };
            self.sheet.resolve(Slider::NAME, variant, states)
        })
    }
}

/// iced's slider statuses, paired with the stylesheet states each draws.
/// A dragged slider is pressed, and so also gets its hover block.
const STATUSES: [(Status, &[State]); 3] = [
    (Status::Active, &[State::Idle]),
    (Status::Hovered, &[State::Hovered]),
    (Status::Dragged, &[State::Pressed]),
];

/// Where `status` sits in [`STATUSES`]. A `match` rather than a search,
/// so a status a new iced adds is a compile error here, not a widget
/// silently drawn idle.
fn slot(status: Status) -> usize {
    match status {
        Status::Active => 0,
        Status::Hovered => 1,
        Status::Dragged => 2,
    }
}

/// The iced style for one status, over iced's own default slider.
fn style(d: &Declarations, theme: &Theme, status: Status) -> iced_slider::Style {
    let fallback = iced_slider::default(theme, status);
    // The filled rail and the handle are drawn like a background whose
    // color is the accent.
    let value = Declarations {
        background: d.accent,
        opacity: d.opacity,
        ..Declarations::default()
    };
    let (filled, empty) = fallback.rail.backgrounds;
    let filled = background(&value, Some(filled)).unwrap_or(filled);
    let empty = background(d, Some(empty)).unwrap_or(empty);
    iced_slider::Style {
        rail: Rail {
            backgrounds: (filled, empty),
            border: Border {
                radius: d
                    .radius
                    .map_or(fallback.rail.border.radius, iced_border::radius),
                ..fallback.rail.border
            },
            ..fallback.rail
        },
        handle: Handle {
            background: background(&value, Some(fallback.handle.background))
                .unwrap_or(fallback.handle.background),
            border_width: d.border_width.unwrap_or(fallback.handle.border_width),
            border_color: fade(
                d.border_color.map_or(fallback.handle.border_color, color),
                d,
            ),
            ..fallback.handle
        },
    }
}

/// The rail alone, as a progress bar styled like `style`'s rail, centered
/// in a slider's height.
fn rail<'a, Message: 'a>(model: &Slider, d: Declarations, width: Length) -> Element<'a, Message> {
    let bar = progress_bar(model.min..=model.max, model.value)
        .length(width)
        .girth(
            iced_slider::default(&Theme::Dark, Status::Active)
                .rail
                .width,
        )
        .style(move |theme| {
            let s = style(&d, theme, Status::Active);
            progress_bar::Style {
                background: s.rail.backgrounds.1,
                bar: s.rail.backgrounds.0,
                border: s.rail.border,
            }
        });
    iced_container(bar)
        .width(width)
        .height(HEIGHT)
        .align_y(alignment::Vertical::Center)
        .into()
}

/// Covers `widget` so pointer presses never reach it.
fn cover<'a, Message: 'a>(widget: Element<'a, Message>) -> Element<'a, Message> {
    stack![
        widget,
        opaque(space().width(Length::Fill).height(Length::Fill))
    ]
    .into()
}

impl<'a, Message: Clone + 'a> From<SliderView<'a, Message>> for Element<'a, Message> {
    fn from(view: SliderView<'a, Message>) -> Self {
        let [idle, hovered, dragged] = view.resolve();
        let model = view.model;

        let Some(on_intent) = view.on_intent else {
            return rail(model, idle, view.width);
        };

        let mut widget = iced_slider(model.min..=model.max, model.value, move |v| {
            on_intent(Intent::Set(v))
        })
        .width(view.width)
        .height(HEIGHT);
        if model.step.is_finite() && model.step > 0.0 {
            widget = widget.step(model.step);
        }
        let resolved = [idle, hovered, dragged];
        let widget: Element<'a, Message> = widget
            .style(move |theme, status| style(&resolved[slot(status)], theme, status))
            .into();

        if model.disabled {
            cover(widget)
        } else {
            widget
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use durable_ice_style::Stylesheet;
    use iced::Background;

    fn sheet(src: &str) -> Sheet {
        Sheet::new(Stylesheet::from_trongo(src).unwrap())
    }

    fn named(name: &str) -> iced::Color {
        color(durable_ice_style::Color::parse(name).unwrap())
    }

    fn styled(
        sheet: &Sheet,
        model: &Slider,
        variant: Option<&str>,
        status: Status,
    ) -> iced_slider::Style {
        let mut v = slider::<()>(sheet, model).on_intent(|_| ());
        if let Some(name) = variant {
            v = v.variant(name);
        }
        let resolved = v.resolve();
        style(&resolved[slot(status)], &Theme::Dark, status)
    }

    fn solid(c: iced::Color) -> Background {
        Background::Color(c)
    }

    #[test]
    fn every_status_is_in_the_table() {
        for status in [Status::Active, Status::Hovered, Status::Dragged] {
            assert!(STATUSES.iter().any(|(s, _)| *s == status));
        }
    }

    #[test]
    fn every_status_resolves_to_its_own_state() {
        let s = sheet(r#"{:slider {:uno [:bg-black (hover :bg-white) (active :bg-red-500)]}}"#);
        let model = Slider::default();
        let empty = |status| styled(&s, &model, None, status).rail.backgrounds.1;
        assert_eq!(empty(Status::Active), solid(iced::Color::BLACK));
        assert_eq!(empty(Status::Hovered), solid(iced::Color::WHITE));
        assert_eq!(empty(Status::Dragged), solid(named("red-500")));
    }

    #[test]
    fn a_dragged_slider_keeps_its_hover_block() {
        let s = sheet(r#"{:slider {:uno [(hover :accent-white) (active :bg-black)]}}"#);
        let d = styled(&s, &Slider::default(), None, Status::Dragged);
        assert_eq!(d.handle.background, solid(iced::Color::WHITE));
        assert_eq!(d.rail.backgrounds.1, solid(iced::Color::BLACK));
    }

    #[test]
    fn declarations_reach_rail_and_handle() {
        let s = sheet(
            r#"{:slider {:uno [:bg-black :accent-red-500 :border-white :border-2 :rounded-lg]}}"#,
        );
        let d = styled(&s, &Slider::default(), None, Status::Active);
        let red = solid(named("red-500"));
        assert_eq!(d.rail.backgrounds, (red, solid(iced::Color::BLACK)));
        assert_eq!(d.rail.border.radius, iced_border::radius(8));
        assert_eq!(d.handle.background, red);
        assert_eq!(d.handle.border_color, iced::Color::WHITE);
        assert_eq!(d.handle.border_width, 2.0);
    }

    #[test]
    fn unset_fields_fall_back_to_iced() {
        let s = sheet(r#"{:slider {:uno [:text-white]}}"#);
        for status in STATUSES.map(|(s, _)| s) {
            assert_eq!(
                styled(&s, &Slider::default(), None, status),
                iced_slider::default(&Theme::Dark, status)
            );
        }
    }

    #[test]
    fn a_disabled_slider_is_disabled_in_every_status() {
        let s = sheet(r#"{:slider {:uno [:bg-black (hover :bg-white) (disabled :bg-red-500)]}}"#);
        let model = Slider::default().disabled(true);
        for status in STATUSES.map(|(s, _)| s) {
            assert_eq!(
                styled(&s, &model, None, status).rail.backgrounds.1,
                solid(named("red-500"))
            );
        }
    }

    #[test]
    fn no_intent_handler_draws_disabled() {
        let s = sheet(r#"{:slider {:uno [:bg-black (disabled :bg-white)]}}"#);
        let model = Slider::default();
        let v = slider::<()>(&s, &model);
        assert!(v.inert());
        assert_eq!(
            v.resolve()[0].background,
            Some(durable_ice_style::Color::WHITE)
        );
        let _: Element<'_, ()> = v.into();
    }

    #[test]
    fn opacity_fades_every_color() {
        let s =
            sheet(r#"{:slider {:uno [:bg-white :accent-white :border-white (disabled :op-50)]}}"#);
        let model = Slider::default().disabled(true);
        let d = styled(&s, &model, None, Status::Active);
        let half = solid(iced::Color::WHITE.scale_alpha(0.5));
        assert_eq!(d.rail.backgrounds, (half, half));
        assert_eq!(d.handle.background, half);
        assert_eq!(d.handle.border_color.a, 0.5);
    }

    #[test]
    fn variants_layer_over_the_component() {
        let s = sheet(
            r#"{:slider {:uno [:bg-black :accent-white]} :slider/danger {:uno [:accent-red-600]}}"#,
        );
        let d = styled(&s, &Slider::default(), Some("danger"), Status::Active);
        assert_eq!(d.rail.backgrounds.1, solid(iced::Color::BLACK));
        assert_eq!(d.handle.background, solid(named("red-600")));
    }

    #[test]
    fn views_build_with_and_without_a_handler() {
        let s = Sheet::default();
        let model = Slider::default().step(5.0);
        let _: Element<'_, Intent> = slider(&s, &model).on_intent(|i| i).into();
        let off = Slider::default().disabled(true);
        let _: Element<'_, Intent> = slider(&s, &off).on_intent(|i| i).width(100).into();
    }

    #[test]
    fn every_status_has_its_own_slot() {
        for (i, entry) in STATUSES.iter().enumerate() {
            assert_eq!(slot(entry.0), i);
        }
    }
}
