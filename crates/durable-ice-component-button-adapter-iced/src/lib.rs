//! Draws a [`durable_ice_component_button::Button`] with iced.
//!
//! # Examples
//!
//! ```no_run
//! use durable_ice_component_button_adapter_iced::button;
//! use durable_ice_iced::Sheet;
//!
//! #[derive(Debug, Clone)]
//! enum Message { Delete }
//!
//! fn view(sheet: &Sheet) -> iced::Element<'_, Message> {
//!     button(sheet, "Delete")
//!         .variant("danger")
//!         .on_press(Message::Delete)
//!         .into()
//! }
//! ```

#![forbid(unsafe_code)]

use durable_ice_component_button::Button;
use durable_ice_core::Component;
use durable_ice_iced::{Sheet, background, border, color, fade, padding};
use durable_ice_style::{Declarations, State};
use iced::widget::{button as iced_button, text};
use iced::{Element, Theme};

/// A button view, styled by the `button` rule and, optionally, one
/// `button/VARIANT` rule. Build one with [`button`].
///
/// The button is drawn disabled, and produces nothing, if the model is
/// disabled or no `on_press` message was given.
pub struct ButtonView<'a, Message> {
    sheet: &'a Sheet,
    model: Button,
    variant: Option<String>,
    on_press: Option<Message>,
}

/// A view of `model`. A label converts into a model, so
/// `button(&sheet, "Save")` works for the common case.
///
/// # Examples
///
/// ```
/// use durable_ice_component_button::Button;
/// use durable_ice_component_button_adapter_iced::button;
/// use durable_ice_iced::Sheet;
/// # #[derive(Clone)] enum Message { Save }
/// let sheet = Sheet::default();
/// let save: iced::Element<'_, Message> = button(&sheet, Button::new("Save").disabled(true))
///     .variant("primary")
///     .on_press(Message::Save)
///     .into();
/// ```
pub fn button<'a, Message>(sheet: &'a Sheet, model: impl Into<Button>) -> ButtonView<'a, Message> {
    ButtonView {
        sheet,
        model: model.into(),
        variant: None,
        on_press: None,
    }
}

impl<'a, Message> ButtonView<'a, Message> {
    /// Styles the button with `button/VARIANT` over `button`.
    #[must_use]
    pub fn variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into());
        self
    }

    /// The message produced when the button is pressed.
    #[must_use]
    pub fn on_press(mut self, message: Message) -> Self {
        self.on_press = Some(message);
        self
    }

    /// Like [`ButtonView::on_press`], but `None` leaves the button disabled.
    #[must_use]
    pub fn on_press_maybe(mut self, message: Option<Message>) -> Self {
        self.on_press = message;
        self
    }

    /// The declarations for each iced status, in [`STATUSES`] order.
    fn resolve(&self) -> [Declarations; 4] {
        let variant = self.variant.as_deref();
        STATUSES.map(|(_, state)| self.sheet.resolve(Button::NAME, variant, &[state]))
    }
}

/// iced's button statuses, paired with the stylesheet state each draws.
const STATUSES: [(iced_button::Status, State); 4] = [
    (iced_button::Status::Active, State::Idle),
    (iced_button::Status::Hovered, State::Hovered),
    (iced_button::Status::Pressed, State::Pressed),
    (iced_button::Status::Disabled, State::Disabled),
];

/// The iced style for one status, over iced's own primary button.
fn style(d: &Declarations, theme: &Theme, status: iced_button::Status) -> iced_button::Style {
    let fallback = iced_button::primary(theme, status);
    iced_button::Style {
        background: background(d, fallback.background),
        text_color: fade(d.text_color.map_or(fallback.text_color, color), d),
        border: border(d, fallback.border),
        ..fallback
    }
}

impl<'a, Message: Clone + 'a> From<ButtonView<'a, Message>> for Element<'a, Message> {
    fn from(view: ButtonView<'a, Message>) -> Self {
        let resolved = view.resolve();
        let idle = &resolved[0];

        let mut label = text(view.model.label);
        if let Some(size) = idle.font_size {
            label = label.size(size);
        }
        let on_press = if view.model.disabled {
            None
        } else {
            view.on_press
        };

        iced_button(label)
            .padding(padding(&idle.padding, iced_button::DEFAULT_PADDING))
            .on_press_maybe(on_press)
            .style(move |theme, status| {
                let i = STATUSES.iter().position(|(s, _)| *s == status).unwrap_or(0);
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
    use iced::widget::button::Status;

    fn sheet(src: &str) -> Sheet {
        Sheet::new(Stylesheet::from_trongo(src).unwrap())
    }

    fn styled(sheet: &Sheet, variant: Option<&str>, status: Status) -> iced_button::Style {
        let mut b = button::<()>(sheet, "x");
        if let Some(v) = variant {
            b = b.variant(v);
        }
        let resolved = b.resolve();
        let i = STATUSES.iter().position(|(s, _)| *s == status).unwrap();
        style(&resolved[i], &Theme::Dark, status)
    }

    #[test]
    fn every_status_resolves_to_its_own_state() {
        let s = sheet(
            r#"{:button {:uno [:bg-black (hover :bg-white) (active :bg-red-500) (disabled :bg-transparent)]}}"#,
        );
        let bg = |status| styled(&s, None, status).background;
        assert_eq!(
            bg(Status::Active),
            Some(Background::Color(iced::Color::BLACK))
        );
        assert_eq!(
            bg(Status::Hovered),
            Some(Background::Color(iced::Color::WHITE))
        );
        assert_eq!(
            bg(Status::Pressed),
            Some(Background::Color(color(
                durable_ice_style::Color::parse("red-500").unwrap()
            )))
        );
        assert_eq!(
            bg(Status::Disabled),
            Some(Background::Color(iced::Color::TRANSPARENT))
        );
    }

    #[test]
    fn unset_fields_fall_back_to_iced() {
        let s = sheet(r#"{:button {:uno [:rounded-lg]}}"#);
        let ours = styled(&s, None, Status::Active);
        let theirs = iced_button::primary(&Theme::Dark, Status::Active);
        assert_eq!(ours.background, theirs.background);
        assert_eq!(ours.text_color, theirs.text_color);
        assert_eq!(ours.border.radius, iced::border::radius(8));
    }

    #[test]
    fn opacity_fades_every_color() {
        let s =
            sheet(r#"{:button {:uno [:bg-white :text-white :border-white (disabled :op-50)]}}"#);
        let d = styled(&s, None, Status::Disabled);
        assert_eq!(
            d.background,
            Some(Background::Color(iced::Color::WHITE.scale_alpha(0.5)))
        );
        assert_eq!(d.text_color.a, 0.5);
        assert_eq!(d.border.color.a, 0.5);
    }

    #[test]
    fn variants_layer_over_the_component() {
        let s = sheet(
            r#"{:button {:uno [:bg-black :text-white]} :button/danger {:uno [:bg-red-600]}}"#,
        );
        let d = styled(&s, Some("danger"), Status::Active);
        assert_eq!(d.text_color, iced::Color::WHITE);
        assert_ne!(d.background, Some(Background::Color(iced::Color::BLACK)));
    }
}
