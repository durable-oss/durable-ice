//! Draws a [`durable_ice_component_button::Button`] with iced.
//!
//! The model decides whether a press counts. When the view is built, the
//! adapter applies [`Intent::Press`] to its own copy of the model. If
//! [`Component::apply`] refuses it (the button is disabled), the button
//! is drawn `disabled` and sends nothing. The adapter never checks
//! `disabled` itself, so the rule lives in the button crate alone.
//!
//! There are two ways to hear about a press:
//!
//! - [`ButtonView::on_press`] sends a message of the app's own. This is
//!   the usual case, for a button whose model the app does not keep.
//! - [`ButtonView::on_intent`] sends the [`Intent`], as every other
//!   durable-ice adapter does, for an app that keeps the model and
//!   applies intents to it in `update`.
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

use durable_ice_component_button::{Button, Intent};
use durable_ice_core::Component;
use durable_ice_iced::{Sheet, background, border, color, fade, padding};
use durable_ice_style::{Declarations, State};
use iced::widget::{button as iced_button, text};
use iced::{Element, Theme};

/// A button view, styled by the `button` rule and, optionally, one
/// `button/VARIANT` rule. Build one with [`button`].
///
/// The button is drawn disabled, and produces nothing, if the model
/// refuses a press or no handler was given.
pub struct ButtonView<'a, Message> {
    sheet: &'a Sheet,
    model: Button,
    variant: Option<String>,
    handler: Option<Handler<'a, Message>>,
}

/// What a press becomes.
enum Handler<'a, Message> {
    /// A message of the app's own.
    Message(Message),
    /// The intent, mapped into the app's message.
    Intent(Box<dyn Fn(Intent) -> Message + 'a>),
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
        handler: None,
    }
}

impl<'a, Message> ButtonView<'a, Message> {
    /// Styles the button with `button/VARIANT` over `button`.
    #[must_use]
    pub fn variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into());
        self
    }

    /// The message produced when the button is pressed and the model
    /// accepts the press. Replaces any earlier handler.
    #[must_use]
    pub fn on_press(mut self, message: Message) -> Self {
        self.handler = Some(Handler::Message(message));
        self
    }

    /// Like [`ButtonView::on_press`], but `None` leaves the button disabled.
    #[must_use]
    pub fn on_press_maybe(mut self, message: Option<Message>) -> Self {
        self.handler = message.map(Handler::Message);
        self
    }

    /// How a press becomes the app's message, as an [`Intent`] to apply to
    /// the app's own model. Replaces any earlier handler.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_button::{Button, Intent};
    /// use durable_ice_component_button_adapter_iced::button;
    /// use durable_ice_iced::Sheet;
    /// # #[derive(Clone)] enum Message { Save(Intent) }
    /// let sheet = Sheet::default();
    /// let model = Button::new("Save");
    /// let save: iced::Element<'_, Message> = button(&sheet, model.clone())
    ///     .on_intent(Message::Save)
    ///     .into();
    /// ```
    #[must_use]
    pub fn on_intent(mut self, on_intent: impl Fn(Intent) -> Message + 'a) -> Self {
        self.handler = Some(Handler::Intent(Box::new(on_intent)));
        self
    }

    /// The message a press sends, if the model accepts one and there is
    /// a handler to make it.
    fn press_message(&mut self) -> Option<Message> {
        self.model.apply(Intent::Press)?;
        match self.handler.take()? {
            Handler::Message(message) => Some(message),
            Handler::Intent(f) => Some(f(Intent::Press)),
        }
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

/// Where `status` sits in [`STATUSES`]. A `match` rather than a search,
/// so a status a new iced adds is a compile error here, not a widget
/// silently drawn idle.
fn slot(status: iced_button::Status) -> usize {
    match status {
        iced_button::Status::Active => 0,
        iced_button::Status::Hovered => 1,
        iced_button::Status::Pressed => 2,
        iced_button::Status::Disabled => 3,
    }
}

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
    fn from(mut view: ButtonView<'a, Message>) -> Self {
        let resolved = view.resolve();
        let idle = &resolved[0];
        let on_press = view.press_message();

        let mut label = text(view.model.label);
        if let Some(size) = idle.font_size {
            label = label.size(size);
        }

        iced_button(label)
            .padding(padding(&idle.padding, iced_button::DEFAULT_PADDING))
            .on_press_maybe(on_press)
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
        let i = slot(status);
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

    #[derive(Debug, Clone, PartialEq)]
    enum Msg {
        Save,
        Intent(Intent),
    }

    #[test]
    fn a_press_sends_the_message_or_the_intent() {
        let s = Sheet::default();
        assert_eq!(
            button(&s, "Save").on_press(Msg::Save).press_message(),
            Some(Msg::Save)
        );
        assert_eq!(
            button(&s, "Save").on_intent(Msg::Intent).press_message(),
            Some(Msg::Intent(Intent::Press))
        );
        assert_eq!(
            button(&s, "Save")
                .on_press_maybe(None::<Msg>)
                .press_message(),
            None
        );
        assert_eq!(button::<Msg>(&s, "Save").press_message(), None);
    }

    #[test]
    fn a_button_the_model_refuses_sends_nothing() {
        let s = Sheet::default();
        let off = || Button::new("Save").disabled(true);
        assert_eq!(button(&s, off()).on_press(Msg::Save).press_message(), None);
        assert_eq!(
            button(&s, off()).on_intent(Msg::Intent).press_message(),
            None
        );
    }

    #[test]
    fn the_last_handler_wins() {
        let s = Sheet::default();
        let b = button(&s, "Save")
            .on_press(Msg::Save)
            .on_intent(Msg::Intent)
            .press_message();
        assert_eq!(b, Some(Msg::Intent(Intent::Press)));
    }

    #[test]
    fn views_build_with_every_kind_of_handler() {
        let s = Sheet::default();
        let _: Element<'_, Msg> = button(&s, "a").on_press(Msg::Save).into();
        let _: Element<'_, Msg> = button(&s, "b").on_intent(Msg::Intent).into();
        let _: Element<'_, Msg> = button(&s, "c").into();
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

    #[test]
    fn every_status_has_its_own_slot() {
        for (i, entry) in STATUSES.iter().enumerate() {
            assert_eq!(slot(entry.0), i);
        }
    }
}
