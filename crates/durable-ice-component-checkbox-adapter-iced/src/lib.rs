//! Draws a [`durable_ice_component_checkbox::Checkbox`] with iced.
//!
//! The view reports a click as [`Intent::Toggle`] rather than the boolean
//! iced hands it, so the headless model stays the judge of what a click
//! means, including taking an indeterminate box to checked.
//!
//! # Indeterminate
//!
//! iced 0.14's checkbox knows only checked and unchecked. An indeterminate
//! model is drawn as a *checked* box, so it gets the checked colors and
//! the `checked` stylesheet state, with a dash (U+2013, from the default
//! font) in place of the checkmark. That is how most platforms draw it,
//! but the dash is a text glyph rather than a drawn bar, so its weight and
//! position follow the default font.
//!
//! # Keyboard
//!
//! iced's checkbox cannot take focus, so this view does not react to keys
//! itself. An app that manages focus can feed key presses through
//! [`Checkbox::on_key`] and apply the result.
//!
//! # Examples
//!
//! ```no_run
//! use durable_ice_component_checkbox::{Checkbox, Intent};
//! use durable_ice_component_checkbox_adapter_iced::checkbox;
//! use durable_ice_iced::Sheet;
//!
//! #[derive(Debug, Clone)]
//! enum Message { Terms(Intent) }
//!
//! fn view<'a>(sheet: &'a Sheet, terms: &'a Checkbox) -> iced::Element<'a, Message> {
//!     checkbox(sheet, terms).on_intent(Message::Terms).into()
//! }
//! ```

#![forbid(unsafe_code)]

use durable_ice_component_checkbox::{CheckState, Checkbox, Intent};
use durable_ice_core::Component;
use durable_ice_iced::{Sheet, background, border, color, fade, text_color};
use durable_ice_style::{Declarations, State};
use iced::widget::checkbox as iced_checkbox;
use iced::widget::checkbox::Status;
use iced::widget::text::{LineHeight, Shaping};
use iced::{Element, Font, Theme};

/// The glyph drawn in place of the checkmark for an indeterminate box.
const DASH: char = '\u{2013}';

/// A checkbox view, styled by the `checkbox` rule and, optionally, one
/// `checkbox/VARIANT` rule. Build one with [`checkbox`].
///
/// The checkbox is drawn disabled, and produces nothing, if the model is
/// disabled or no [`CheckboxView::on_intent`] was given.
pub struct CheckboxView<'a, Message> {
    sheet: &'a Sheet,
    model: &'a Checkbox,
    variant: Option<String>,
    on_intent: Option<Box<dyn Fn(Intent) -> Message + 'a>>,
}

/// A view of `model`.
///
/// # Examples
///
/// ```
/// use durable_ice_component_checkbox::{Checkbox, Intent};
/// use durable_ice_component_checkbox_adapter_iced::checkbox;
/// use durable_ice_iced::Sheet;
/// # #[derive(Clone)] enum Message { Terms(Intent) }
/// let sheet = Sheet::default();
/// let terms = Checkbox::new("I agree").indeterminate();
/// let view: iced::Element<'_, Message> = checkbox(&sheet, &terms)
///     .variant("large")
///     .on_intent(Message::Terms)
///     .into();
/// ```
#[must_use]
pub fn checkbox<'a, Message>(sheet: &'a Sheet, model: &'a Checkbox) -> CheckboxView<'a, Message> {
    CheckboxView {
        sheet,
        model,
        variant: None,
        on_intent: None,
    }
}

impl<'a, Message> CheckboxView<'a, Message> {
    /// Styles the checkbox with `checkbox/VARIANT` over `checkbox`.
    #[must_use]
    pub fn variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into());
        self
    }

    /// Turns what the user did into a message. Without it the checkbox
    /// is drawn disabled.
    #[must_use]
    pub fn on_intent(mut self, f: impl Fn(Intent) -> Message + 'a) -> Self {
        self.on_intent = Some(Box::new(f));
        self
    }

    /// The declarations for each iced status, in [`STATUSES`] order.
    fn resolve(&self) -> [Declarations; 6] {
        let variant = self.variant.as_deref();
        STATUSES.map(|(_, states)| self.sheet.resolve(Checkbox::NAME, variant, states))
    }
}

/// iced's checkbox statuses, paired with the stylesheet states each
/// draws. A status that is several things at once resolves all of them,
/// in the stylesheet's precedence order.
const STATUSES: [(Status, &[State]); 6] = [
    (Status::Active { is_checked: false }, &[State::Idle]),
    (Status::Active { is_checked: true }, &[State::Checked]),
    (Status::Hovered { is_checked: false }, &[State::Hovered]),
    (
        Status::Hovered { is_checked: true },
        &[State::Hovered, State::Checked],
    ),
    (Status::Disabled { is_checked: false }, &[State::Disabled]),
    (
        Status::Disabled { is_checked: true },
        &[State::Checked, State::Disabled],
    ),
];

/// Where `status` sits in [`STATUSES`]. A `match` rather than a search,
/// so a status a new iced adds is a compile error here, not a widget
/// silently drawn idle.
fn slot(status: Status) -> usize {
    match status {
        Status::Active { is_checked: false } => 0,
        Status::Active { is_checked: true } => 1,
        Status::Hovered { is_checked: false } => 2,
        Status::Hovered { is_checked: true } => 3,
        Status::Disabled { is_checked: false } => 4,
        Status::Disabled { is_checked: true } => 5,
    }
}

/// The iced style for one status, over iced's own primary checkbox.
///
/// `accent` colors the checkmark. When the stylesheet sets no text color
/// the label keeps iced's default, which opacity cannot reach.
fn style(d: &Declarations, theme: &Theme, status: Status) -> iced_checkbox::Style {
    let fallback = iced_checkbox::primary(theme, status);
    iced_checkbox::Style {
        background: background(d, Some(fallback.background)).unwrap_or(fallback.background),
        icon_color: fade(d.accent.map_or(fallback.icon_color, color), d),
        border: border(d, fallback.border),
        text_color: text_color(d, fallback.text_color),
    }
}

impl<'a, Message: 'a> From<CheckboxView<'a, Message>> for Element<'a, Message> {
    fn from(view: CheckboxView<'a, Message>) -> Self {
        let resolved = view.resolve();
        let idle = &resolved[0];
        let model = view.model;

        let on_toggle = if model.disabled {
            None
        } else {
            view.on_intent
                .map(|f| move |_checked: bool| f(Intent::Toggle))
        };

        let mut widget = iced_checkbox(model.state != CheckState::Unchecked)
            .label(model.label.as_str())
            .on_toggle_maybe(on_toggle);
        if let Some(size) = idle.font_size {
            widget = widget.text_size(size);
        }
        if model.state == CheckState::Indeterminate {
            widget = widget.icon(iced_checkbox::Icon {
                font: Font::DEFAULT,
                code_point: DASH,
                size: None,
                line_height: LineHeight::default(),
                shaping: Shaping::Advanced,
            });
        }

        widget
            .style(move |theme, status| {
                let i = slot(status);
                style(&resolved[i], theme, status)
            })
            .into()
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

    fn styled(sheet: &Sheet, variant: Option<&str>, status: Status) -> iced_checkbox::Style {
        let model = Checkbox::new("x");
        let mut c = checkbox::<()>(sheet, &model);
        if let Some(v) = variant {
            c = c.variant(v);
        }
        let resolved = c.resolve();
        let i = slot(status);
        style(&resolved[i], &Theme::Dark, status)
    }

    fn named(name: &str) -> iced::Color {
        color(durable_ice_style::Color::parse(name).unwrap())
    }

    const SHEET: &str = r#"{:checkbox {:uno [:bg-black
        (hover :bg-white)
        (checked :bg-red-500)
        (disabled :bg-transparent)]}}"#;

    #[test]
    fn every_status_is_in_the_table() {
        for checked in [false, true] {
            for status in [
                Status::Active {
                    is_checked: checked,
                },
                Status::Hovered {
                    is_checked: checked,
                },
                Status::Disabled {
                    is_checked: checked,
                },
            ] {
                assert!(STATUSES.iter().any(|(s, _)| *s == status));
            }
        }
    }

    #[test]
    fn unchecked_statuses_resolve_to_their_own_state() {
        let s = sheet(SHEET);
        let bg = |status| styled(&s, None, status).background;
        assert_eq!(
            bg(Status::Active { is_checked: false }),
            Background::Color(iced::Color::BLACK)
        );
        assert_eq!(
            bg(Status::Hovered { is_checked: false }),
            Background::Color(iced::Color::WHITE)
        );
        assert_eq!(
            bg(Status::Disabled { is_checked: false }),
            Background::Color(iced::Color::TRANSPARENT)
        );
    }

    #[test]
    fn checked_wins_over_hover_but_not_disabled() {
        let s = sheet(SHEET);
        let bg = |status| styled(&s, None, status).background;
        let red = Background::Color(named("red-500"));
        assert_eq!(bg(Status::Active { is_checked: true }), red);
        assert_eq!(bg(Status::Hovered { is_checked: true }), red);
        assert_eq!(
            bg(Status::Disabled { is_checked: true }),
            Background::Color(iced::Color::TRANSPARENT)
        );
    }

    #[test]
    fn a_hovered_checked_box_takes_hover_where_checked_is_silent() {
        let s = sheet(r#"{:checkbox {:uno [(hover :border-white) (checked :bg-black)]}}"#);
        let d = styled(&s, None, Status::Hovered { is_checked: true });
        assert_eq!(d.border.color, iced::Color::WHITE);
        assert_eq!(d.background, Background::Color(iced::Color::BLACK));
    }

    #[test]
    fn a_disabled_checked_box_takes_checked_where_disabled_is_silent() {
        let s = sheet(r#"{:checkbox {:uno [(checked :accent-white) (disabled :bg-black)]}}"#);
        let d = styled(&s, None, Status::Disabled { is_checked: true });
        assert_eq!(d.icon_color, iced::Color::WHITE);
        assert_eq!(d.background, Background::Color(iced::Color::BLACK));
        let unchecked = styled(&s, None, Status::Disabled { is_checked: false });
        assert_ne!(unchecked.icon_color, iced::Color::WHITE);
    }

    #[test]
    fn accent_colors_the_checkmark_and_text_color_the_label() {
        let s = sheet(r#"{:checkbox {:uno [:accent-white :text-red-500]}}"#);
        let d = styled(&s, None, Status::Active { is_checked: true });
        assert_eq!(d.icon_color, iced::Color::WHITE);
        assert_eq!(d.text_color, Some(named("red-500")));
    }

    #[test]
    fn unset_fields_fall_back_to_iced() {
        let s = sheet(r#"{:checkbox {:uno [:rounded-lg]}}"#);
        for status in STATUSES.map(|(s, _)| s) {
            let ours = styled(&s, None, status);
            let theirs = iced_checkbox::primary(&Theme::Dark, status);
            assert_eq!(ours.background, theirs.background);
            assert_eq!(ours.icon_color, theirs.icon_color);
            assert_eq!(ours.text_color, theirs.text_color);
            assert_eq!(ours.border.color, theirs.border.color);
            assert_eq!(ours.border.width, theirs.border.width);
            assert_eq!(ours.border.radius, iced::border::radius(8));
        }
    }

    #[test]
    fn opacity_fades_every_color() {
        let s = sheet(
            r#"{:checkbox {:uno [:bg-white :text-white :border-white :accent-white (disabled :op-50)]}}"#,
        );
        let d = styled(&s, None, Status::Disabled { is_checked: true });
        assert_eq!(
            d.background,
            Background::Color(iced::Color::WHITE.scale_alpha(0.5))
        );
        assert_eq!(d.icon_color.a, 0.5);
        assert_eq!(d.border.color.a, 0.5);
        assert_eq!(d.text_color.map(|c| c.a), Some(0.5));
    }

    #[test]
    fn variants_layer_over_the_component() {
        let s = sheet(
            r#"{:checkbox {:uno [:bg-black :text-white]} :checkbox/danger {:uno [:bg-red-600]}}"#,
        );
        let d = styled(&s, Some("danger"), Status::Active { is_checked: false });
        assert_eq!(d.text_color, Some(iced::Color::WHITE));
        assert_eq!(d.background, Background::Color(named("red-600")));
    }

    #[test]
    fn every_status_has_its_own_slot() {
        for (i, entry) in STATUSES.iter().enumerate() {
            assert_eq!(slot(entry.0), i);
        }
    }
}
