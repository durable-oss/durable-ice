//! Draws a [`durable_ice_component_toggle::Toggle`] with iced's toggler.
//!
//! The view reports a click as [`Intent::Toggle`] rather than the boolean
//! iced hands it, so the headless model stays the judge of what a click
//! means.
//!
//! # How declarations map onto the toggler
//!
//! A toggler has a track and a knob. The track takes `background`,
//! `border` and `radius` (unset radius keeps iced's fully round track);
//! the knob takes `accent`; the label takes the text color and the idle
//! state's font size.
//!
//! # Keyboard
//!
//! iced's toggler cannot take focus, so this view does not react to keys
//! itself. An app that manages focus can feed key presses through
//! [`Toggle::on_key`] and apply the result.
//!
//! # Examples
//!
//! ```no_run
//! use durable_ice_component_toggle::{Intent, Toggle};
//! use durable_ice_component_toggle_adapter_iced::toggle;
//! use durable_ice_iced::Sheet;
//!
//! #[derive(Debug, Clone)]
//! enum Message { Wifi(Intent) }
//!
//! fn view<'a>(sheet: &'a Sheet, wifi: &'a Toggle) -> iced::Element<'a, Message> {
//!     toggle(sheet, wifi).on_intent(Message::Wifi).into()
//! }
//! ```

#![forbid(unsafe_code)]

use durable_ice_component_toggle::{Intent, Toggle};
use durable_ice_core::Component;
use durable_ice_iced::{Sheet, background, border, fade, text_color};
use durable_ice_style::{Declarations, State};
use iced::widget::toggler as iced_toggler;
use iced::widget::toggler::Status;
use iced::{Border, Element, Theme};

/// A toggle view, styled by the `toggle` rule and, optionally, one
/// `toggle/VARIANT` rule. Build one with [`toggle`].
///
/// The toggle is drawn disabled, and produces nothing, if the model is
/// disabled or no [`ToggleView::on_intent`] was given.
pub struct ToggleView<'a, Message> {
    sheet: &'a Sheet,
    model: &'a Toggle,
    variant: Option<String>,
    on_intent: Option<Box<dyn Fn(Intent) -> Message + 'a>>,
}

/// A view of `model`.
///
/// # Examples
///
/// ```
/// use durable_ice_component_toggle::{Intent, Toggle};
/// use durable_ice_component_toggle_adapter_iced::toggle;
/// use durable_ice_iced::Sheet;
/// # #[derive(Clone)] enum Message { Wifi(Intent) }
/// let sheet = Sheet::default();
/// let wifi = Toggle::new("Wi-Fi").on(true);
/// let view: iced::Element<'_, Message> = toggle(&sheet, &wifi)
///     .variant("compact")
///     .on_intent(Message::Wifi)
///     .into();
/// ```
#[must_use]
pub fn toggle<'a, Message>(sheet: &'a Sheet, model: &'a Toggle) -> ToggleView<'a, Message> {
    ToggleView {
        sheet,
        model,
        variant: None,
        on_intent: None,
    }
}

impl<'a, Message> ToggleView<'a, Message> {
    /// Styles the toggle with `toggle/VARIANT` over `toggle`.
    #[must_use]
    pub fn variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into());
        self
    }

    /// Turns what the user did into a message. Without it the toggle is
    /// drawn disabled.
    #[must_use]
    pub fn on_intent(mut self, f: impl Fn(Intent) -> Message + 'a) -> Self {
        self.on_intent = Some(Box::new(f));
        self
    }

    /// The declarations for each iced status, in [`STATUSES`] order.
    fn resolve(&self) -> [Declarations; 6] {
        let variant = self.variant.as_deref();
        STATUSES.map(|(_, states)| self.sheet.resolve(Toggle::NAME, variant, states))
    }
}

/// iced's toggler statuses, paired with the stylesheet states each
/// draws. "On" is the `checked` state. A status that is several things at
/// once resolves all of them, in the stylesheet's precedence order.
const STATUSES: [(Status, &[State]); 6] = [
    (Status::Active { is_toggled: false }, &[State::Idle]),
    (Status::Active { is_toggled: true }, &[State::Checked]),
    (Status::Hovered { is_toggled: false }, &[State::Hovered]),
    (
        Status::Hovered { is_toggled: true },
        &[State::Hovered, State::Checked],
    ),
    (Status::Disabled { is_toggled: false }, &[State::Disabled]),
    (
        Status::Disabled { is_toggled: true },
        &[State::Checked, State::Disabled],
    ),
];

/// Where `status` sits in [`STATUSES`]. A `match` rather than a search,
/// so a status a new iced adds is a compile error here, not a widget
/// silently drawn idle.
fn slot(status: Status) -> usize {
    match status {
        Status::Active { is_toggled: false } => 0,
        Status::Active { is_toggled: true } => 1,
        Status::Hovered { is_toggled: false } => 2,
        Status::Hovered { is_toggled: true } => 3,
        Status::Disabled { is_toggled: false } => 4,
        Status::Disabled { is_toggled: true } => 5,
    }
}

/// The iced style for one status, over iced's own default toggler.
///
/// When the stylesheet sets no text color the label keeps iced's
/// default, which opacity cannot reach.
fn style(d: &Declarations, theme: &Theme, status: Status) -> iced_toggler::Style {
    let fallback = iced_toggler::default(theme, status);
    let track = border(
        d,
        Border {
            color: fallback.background_border_color,
            width: fallback.background_border_width,
            radius: fallback.border_radius.unwrap_or_default(),
        },
    );
    // The knob is drawn like a background whose color is the accent.
    let knob = Declarations {
        background: d.accent,
        opacity: d.opacity,
        ..Declarations::default()
    };
    iced_toggler::Style {
        background: background(d, Some(fallback.background)).unwrap_or(fallback.background),
        background_border_width: track.width,
        background_border_color: track.color,
        foreground: background(&knob, Some(fallback.foreground)).unwrap_or(fallback.foreground),
        foreground_border_color: fade(fallback.foreground_border_color, d),
        text_color: text_color(d, fallback.text_color),
        border_radius: d.radius.map(|_| track.radius).or(fallback.border_radius),
        ..fallback
    }
}

impl<'a, Message: 'a> From<ToggleView<'a, Message>> for Element<'a, Message> {
    fn from(view: ToggleView<'a, Message>) -> Self {
        let resolved = view.resolve();
        let idle = &resolved[0];
        let model = view.model;

        let on_toggle = if model.disabled {
            None
        } else {
            view.on_intent.map(|f| move |_on: bool| f(Intent::Toggle))
        };

        let mut widget = iced_toggler(model.on)
            .label(model.label.as_str())
            .on_toggle_maybe(on_toggle);
        if let Some(size) = idle.font_size {
            widget = widget.text_size(size);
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
    use durable_ice_iced::color;
    use durable_ice_style::Stylesheet;
    use iced::Background;

    fn sheet(src: &str) -> Sheet {
        Sheet::new(Stylesheet::from_trongo(src).unwrap())
    }

    fn styled(sheet: &Sheet, variant: Option<&str>, status: Status) -> iced_toggler::Style {
        let model = Toggle::new("x");
        let mut t = toggle::<()>(sheet, &model);
        if let Some(v) = variant {
            t = t.variant(v);
        }
        let resolved = t.resolve();
        let i = slot(status);
        style(&resolved[i], &Theme::Dark, status)
    }

    fn named(name: &str) -> iced::Color {
        color(durable_ice_style::Color::parse(name).unwrap())
    }

    const SHEET: &str = r#"{:toggle {:uno [:bg-black
        (hover :bg-white)
        (checked :bg-red-500)
        (disabled :bg-transparent)]}}"#;

    #[test]
    fn every_status_is_in_the_table() {
        for on in [false, true] {
            for status in [
                Status::Active { is_toggled: on },
                Status::Hovered { is_toggled: on },
                Status::Disabled { is_toggled: on },
            ] {
                assert!(STATUSES.iter().any(|(s, _)| *s == status));
            }
        }
    }

    #[test]
    fn off_statuses_resolve_to_their_own_state() {
        let s = sheet(SHEET);
        let bg = |status| styled(&s, None, status).background;
        assert_eq!(
            bg(Status::Active { is_toggled: false }),
            Background::Color(iced::Color::BLACK)
        );
        assert_eq!(
            bg(Status::Hovered { is_toggled: false }),
            Background::Color(iced::Color::WHITE)
        );
        assert_eq!(
            bg(Status::Disabled { is_toggled: false }),
            Background::Color(iced::Color::TRANSPARENT)
        );
    }

    #[test]
    fn on_wins_over_hover_but_not_disabled() {
        let s = sheet(SHEET);
        let bg = |status| styled(&s, None, status).background;
        let red = Background::Color(named("red-500"));
        assert_eq!(bg(Status::Active { is_toggled: true }), red);
        assert_eq!(bg(Status::Hovered { is_toggled: true }), red);
        assert_eq!(
            bg(Status::Disabled { is_toggled: true }),
            Background::Color(iced::Color::TRANSPARENT)
        );
    }

    #[test]
    fn a_disabled_on_toggle_takes_checked_where_disabled_is_silent() {
        let s = sheet(r#"{:toggle {:uno [(checked :accent-white) (disabled :bg-black)]}}"#);
        let d = styled(&s, None, Status::Disabled { is_toggled: true });
        assert_eq!(d.foreground, Background::Color(iced::Color::WHITE));
        assert_eq!(d.background, Background::Color(iced::Color::BLACK));
    }

    #[test]
    fn declarations_reach_track_knob_and_label() {
        let s = sheet(
            r#"{:toggle {:uno [:bg-black :accent-white :text-red-500 :border-white :border-2 :rounded-lg]}}"#,
        );
        let d = styled(&s, None, Status::Active { is_toggled: false });
        assert_eq!(d.background, Background::Color(iced::Color::BLACK));
        assert_eq!(d.foreground, Background::Color(iced::Color::WHITE));
        assert_eq!(d.text_color, Some(named("red-500")));
        assert_eq!(d.background_border_color, iced::Color::WHITE);
        assert_eq!(d.background_border_width, 2.0);
        assert_eq!(d.border_radius, Some(iced::border::radius(8)));
    }

    #[test]
    fn unset_fields_fall_back_to_iced() {
        let s = sheet(r#"{:toggle {:uno [:text-white]}}"#);
        for status in STATUSES.map(|(s, _)| s) {
            let ours = styled(&s, None, status);
            let theirs = iced_toggler::default(&Theme::Dark, status);
            assert_eq!(
                iced_toggler::Style {
                    text_color: theirs.text_color,
                    ..ours
                },
                theirs
            );
            assert_eq!(ours.text_color, Some(iced::Color::WHITE));
        }
    }

    #[test]
    fn opacity_fades_every_color() {
        let s = sheet(
            r#"{:toggle {:uno [:bg-white :text-white :border-white :accent-white (disabled :op-50)]}}"#,
        );
        let d = styled(&s, None, Status::Disabled { is_toggled: true });
        assert_eq!(
            d.background,
            Background::Color(iced::Color::WHITE.scale_alpha(0.5))
        );
        assert_eq!(
            d.foreground,
            Background::Color(iced::Color::WHITE.scale_alpha(0.5))
        );
        assert_eq!(d.background_border_color.a, 0.5);
        assert_eq!(d.text_color.map(|c| c.a), Some(0.5));
    }

    #[test]
    fn variants_layer_over_the_component() {
        let s = sheet(
            r#"{:toggle {:uno [:bg-black :text-white]} :toggle/danger {:uno [:bg-red-600]}}"#,
        );
        let d = styled(&s, Some("danger"), Status::Active { is_toggled: false });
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
