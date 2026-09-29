//! Draws a [`durable_ice_component_text_input::TextInput`] with iced.
//!
//! iced's own `text_input` does the editing; this crate styles it from
//! the stylesheet and turns what it reports into the model's
//! [`Intent`]s. The app applies them, and the view draws whatever the
//! model kept, so a length limit or character filter shows up as the
//! extra characters never appearing.
//!
//! # Examples
//!
//! ```no_run
//! use durable_ice_component_text_input::{Change, Intent, TextInput};
//! use durable_ice_component_text_input_adapter_iced::text_input;
//! use durable_ice_core::Component;
//! use durable_ice_iced::Sheet;
//!
//! #[derive(Debug, Clone)]
//! enum Message { Name(Intent) }
//!
//! struct App { sheet: Sheet, name: TextInput }
//!
//! impl App {
//!     fn update(&mut self, message: Message) {
//!         match message {
//!             Message::Name(intent) => {
//!                 if let Some(Change::Submitted(name)) = self.name.apply(intent) {
//!                     println!("hello, {name}");
//!                 }
//!             }
//!         }
//!     }
//!
//!     fn view(&self) -> iced::Element<'_, Message> {
//!         text_input(&self.sheet, &self.name)
//!             .on_intent(Message::Name)
//!             .into()
//!     }
//! }
//! ```

#![forbid(unsafe_code)]

use std::rc::Rc;

use durable_ice_component_text_input::{Intent, TextInput};
use durable_ice_core::Component;
use durable_ice_iced::{Sheet, background, border, color, fade, padding};
use durable_ice_style::{Declarations, State};
use iced::widget::text_input::{self as iced_text_input, Status};
use iced::widget::{Id, text_input as iced_input};
use iced::{Element, Theme};

/// A text input view, styled by the `text-input` rule and, optionally,
/// one `text-input/VARIANT` rule. Build one with [`text_input`].
///
/// The input is drawn disabled, and produces nothing, if the model is
/// disabled or no `on_intent` function was given.
pub struct TextInputView<'a, Message> {
    sheet: &'a Sheet,
    model: &'a TextInput,
    variant: Option<String>,
    on_intent: Option<Box<dyn Fn(Intent) -> Message + 'a>>,
    id: Option<Id>,
}

/// A view of `model`.
///
/// The model is borrowed rather than taken: unlike a button's label, the
/// value changes on every keystroke and lives in the app's state.
///
/// # Examples
///
/// ```
/// use durable_ice_component_text_input::{Intent, TextInput};
/// use durable_ice_component_text_input_adapter_iced::text_input;
/// use durable_ice_iced::Sheet;
/// # #[derive(Clone)] enum Message { Password(Intent) }
/// let sheet = Sheet::default();
/// let model = TextInput::new("Password").secure(true);
/// let field: iced::Element<'_, Message> = text_input(&sheet, &model)
///     .variant("login")
///     .id("password")
///     .on_intent(Message::Password)
///     .into();
/// ```
#[must_use]
pub fn text_input<'a, Message>(
    sheet: &'a Sheet,
    model: &'a TextInput,
) -> TextInputView<'a, Message> {
    TextInputView {
        sheet,
        model,
        variant: None,
        on_intent: None,
        id: None,
    }
}

impl<'a, Message> TextInputView<'a, Message> {
    /// Styles the input with `text-input/VARIANT` over `text-input`.
    #[must_use]
    pub fn variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into());
        self
    }

    /// How to wrap each [`Intent`] in a message. Without it the input is
    /// drawn disabled.
    #[must_use]
    pub fn on_intent(mut self, on_intent: impl Fn(Intent) -> Message + 'a) -> Self {
        self.on_intent = Some(Box::new(on_intent));
        self
    }

    /// Gives the input an iced widget id, so the app can move focus to
    /// it with `iced::widget::operation::focus(id)`.
    #[must_use]
    pub fn id(mut self, id: impl Into<Id>) -> Self {
        self.id = Some(id.into());
        self
    }

    /// The declarations for each iced status, in [`STATUSES`] order.
    fn resolve(&self) -> [Declarations; 5] {
        let variant = self.variant.as_deref();
        STATUSES.map(|(_, states)| self.sheet.resolve(TextInput::NAME, variant, states))
    }
}

/// iced's text input statuses, paired with the stylesheet states each
/// draws. Focused and hovered at once resolves both, so `focus` wins over
/// `hover` by [`State::PRECEDENCE`] and a focused input keeps its focus
/// ring under the pointer.
const STATUSES: [(Status, &[State]); 5] = [
    (Status::Active, &[State::Idle]),
    (Status::Hovered, &[State::Hovered]),
    (Status::Focused { is_hovered: false }, &[State::Focused]),
    (
        Status::Focused { is_hovered: true },
        &[State::Hovered, State::Focused],
    ),
    (Status::Disabled, &[State::Disabled]),
];

/// Where `status` sits in [`STATUSES`]. A `match` rather than a search,
/// so a status a new iced adds is a compile error here, not a widget
/// silently drawn idle.
fn slot(status: Status) -> usize {
    match status {
        Status::Active => 0,
        Status::Hovered => 1,
        Status::Focused { is_hovered: false } => 2,
        Status::Focused { is_hovered: true } => 3,
        Status::Disabled => 4,
    }
}

/// The iced style for one status, over iced's default text input.
///
/// The text color colors both the value and the icon. `accent` is the
/// selection color as declared, faded only by the opacity: iced draws
/// the value on top of the selection, so an opaque accent stays legible
/// as long as it contrasts with the text, and a translucent one
/// (`accent-sky-400/40`) is the stylesheet's to choose.
fn style(d: &Declarations, theme: &Theme, status: Status) -> iced_text_input::Style {
    let fallback = iced_text_input::default(theme, status);
    let text = d.text_color.map(color);
    iced_text_input::Style {
        background: background(d, Some(fallback.background)).unwrap_or(fallback.background),
        border: border(d, fallback.border),
        icon: fade(text.unwrap_or(fallback.icon), d),
        placeholder: fade(d.placeholder.map_or(fallback.placeholder, color), d),
        value: fade(text.unwrap_or(fallback.value), d),
        selection: fade(d.accent.map_or(fallback.selection, color), d),
    }
}

impl<'a, Message: Clone + 'a> From<TextInputView<'a, Message>> for Element<'a, Message> {
    fn from(view: TextInputView<'a, Message>) -> Self {
        let resolved = view.resolve();
        let idle = &resolved[0];
        let model = view.model;

        let mut input = iced_input(&model.placeholder, &model.value)
            .secure(model.secure)
            .padding(padding(&idle.padding, iced_text_input::DEFAULT_PADDING));
        if let Some(size) = idle.font_size {
            input = input.size(size);
        }
        if let Some(id) = view.id {
            input = input.id(id);
        }
        if !model.disabled
            && let Some(on_intent) = view.on_intent
        {
            // iced wants a separate closure for each event; they share
            // the one function.
            let on_intent: Rc<dyn Fn(Intent) -> Message + 'a> = Rc::from(on_intent);
            let (on_input, on_paste) = (Rc::clone(&on_intent), Rc::clone(&on_intent));
            input = input
                .on_input(move |value| on_input(Intent::Input(value)))
                .on_paste(move |value| on_paste(Intent::Paste(value)))
                .on_submit(on_intent(Intent::Submit));
        }

        input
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
    use iced::{Background, Color};

    fn sheet(src: &str) -> Sheet {
        Sheet::new(Stylesheet::from_trongo(src).unwrap())
    }

    fn styled(sheet: &Sheet, variant: Option<&str>, status: Status) -> iced_text_input::Style {
        let model = TextInput::new("x");
        let mut t = text_input::<()>(sheet, &model);
        if let Some(v) = variant {
            t = t.variant(v);
        }
        let resolved = t.resolve();
        let i = slot(status);
        style(&resolved[i], &Theme::Dark, status)
    }

    fn named(name: &str) -> Color {
        color(durable_ice_style::Color::parse(name).unwrap())
    }

    #[test]
    fn every_status_resolves_to_its_own_state() {
        let s = sheet(
            r#"{:text-input {:uno [:bg-black (hover :bg-white) (focus :bg-red-500) (disabled :bg-transparent)]}}"#,
        );
        let bg = |status| styled(&s, None, status).background;
        assert_eq!(bg(Status::Active), Background::Color(Color::BLACK));
        assert_eq!(bg(Status::Hovered), Background::Color(Color::WHITE));
        assert_eq!(
            bg(Status::Focused { is_hovered: false }),
            Background::Color(named("red-500"))
        );
        assert_eq!(bg(Status::Disabled), Background::Color(Color::TRANSPARENT));
    }

    #[test]
    fn focused_and_hovered_draws_both_with_focus_winning() {
        let s =
            sheet(r#"{:text-input {:uno [(hover :bg-white :border-white) (focus :bg-red-500)]}}"#);
        let d = styled(&s, None, Status::Focused { is_hovered: true });
        assert_eq!(d.background, Background::Color(named("red-500")));
        assert_eq!(d.border.color, Color::WHITE);
        // Focused without the pointer takes nothing from `hover`.
        let d = styled(&s, None, Status::Focused { is_hovered: false });
        assert_ne!(d.border.color, Color::WHITE);
    }

    #[test]
    fn colors_map_onto_their_parts() {
        let s = sheet(r#"{:text-input {:uno [:text-white :placeholder-red-500 :accent-sky-400]}}"#);
        let d = styled(&s, None, Status::Active);
        assert_eq!(d.value, Color::WHITE);
        assert_eq!(d.icon, Color::WHITE);
        assert_eq!(d.placeholder, named("red-500"));
        assert_eq!(d.selection, named("sky-400"));
    }

    #[test]
    fn unset_fields_fall_back_to_iced() {
        let s = sheet(r#"{:text-input {:uno [:rounded-lg]}}"#);
        for (status, _) in STATUSES {
            let ours = styled(&s, None, status);
            let theirs = iced_text_input::default(&Theme::Dark, status);
            assert_eq!(ours.background, theirs.background);
            assert_eq!(ours.value, theirs.value);
            assert_eq!(ours.placeholder, theirs.placeholder);
            assert_eq!(ours.selection, theirs.selection);
            assert_eq!(ours.icon, theirs.icon);
            assert_eq!(ours.border.color, theirs.border.color);
            assert_eq!(ours.border.radius, iced::border::radius(8));
        }
    }

    #[test]
    fn opacity_fades_every_color() {
        let s = sheet(
            r#"{:text-input {:uno [:bg-white :text-white :border-white :placeholder-white :accent-white (disabled :op-50)]}}"#,
        );
        let d = styled(&s, None, Status::Disabled);
        assert_eq!(
            d.background,
            Background::Color(Color::WHITE.scale_alpha(0.5))
        );
        for c in [d.value, d.icon, d.placeholder, d.selection, d.border.color] {
            assert_eq!(c.a, 0.5);
        }
    }

    #[test]
    fn variants_layer_over_the_component() {
        let s = sheet(
            r#"{:text-input {:uno [:bg-black :text-white]} :text-input/error {:uno [:bg-red-600]}}"#,
        );
        let d = styled(&s, Some("error"), Status::Active);
        assert_eq!(d.value, Color::WHITE);
        assert_eq!(d.background, Background::Color(named("red-600")));
    }

    #[test]
    fn views_build_enabled_disabled_and_without_a_handler() {
        let s = Sheet::default();
        let model = TextInput::new("x").value("v").max_len(3);
        let _: Element<'_, Intent> = text_input(&s, &model).on_intent(|i| i).id("f").into();
        let _: Element<'_, Intent> = text_input(&s, &model).into();
        let off = model.clone().disabled(true);
        let _: Element<'_, Intent> = text_input(&s, &off).on_intent(|i| i).into();
    }

    #[test]
    fn every_status_has_its_own_slot() {
        for (i, entry) in STATUSES.iter().enumerate() {
            assert_eq!(slot(entry.0), i);
        }
    }
}
