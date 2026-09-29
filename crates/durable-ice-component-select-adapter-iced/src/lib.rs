//! Draws a [`durable_ice_component_select::Select`] with iced.
//!
//! The view is iced's own [`pick_list`](iced::widget::pick_list()), fed from
//! the model and reporting back in the model's [`Intent`]s: opening the
//! list is [`Intent::Open`], dismissing it is [`Intent::Close`], and
//! clicking an option is [`Intent::Choose`] with that option's index in
//! the model.
//!
//! # What the pick list can and cannot show
//!
//! - **Disabled options are left out of the list.** iced's pick list has
//!   no disabled entries, and listing an option that does nothing when
//!   clicked is worse than not listing it. The model still refuses a
//!   choice of one, so the rule holds whichever way an intent arrives. A
//!   selected option that is disabled is still shown in the field.
//! - **The model's `highlighted` is not drawn.** The pick list keeps its
//!   own hover state and draws the pointer's entry, starting from the
//!   selected one when it opens. The model's keyboard highlight is for
//!   apps that draw their own list; this view never reads it.
//! - **The model's `open` is not drawn either.** The pick list opens and
//!   closes itself on clicks and reports each as an intent, so the model
//!   follows the view, not the other way round. An app that feeds keys
//!   through [`Select::on_key`](durable_ice_component_select::Select::on_key)
//!   will see `open` become true with no list on screen; keyboard
//!   handling needs a list the app draws itself.
//! - **A disabled select** is drawn in the `disabled` state and covered so
//!   the pointer cannot open it. A select given no
//!   [`on_intent`](SelectView::on_intent) is drawn the same way, showing
//!   its value with no list behind it.
//!
//! # Styling
//!
//! The field is styled under `select`:
//!
//! | iced status                   | states               |
//! | ----------------------------- | -------------------- |
//! | `Active`                      | idle                 |
//! | `Hovered`                     | `hover`              |
//! | `Opened { is_hovered: false }`| `focus`              |
//! | `Opened { is_hovered: true }` | `focus` and `hover`  |
//! | any, while disabled           | `disabled`           |
//!
//! An open list is where keyboard focus is, so an open field is drawn
//! focused; the pointer over it layers `hover` on top, as it does on
//! other focused widgets. `placeholder` colors the placeholder and
//! `accent` the arrow handle.
//!
//! The list is styled under `select-menu` ([`MENU`]): its idle rule gives
//! the list's background, border and text color, and its `checked` (or
//! `selected:`) rule gives the text and background of the current entry,
//! which iced draws for the entry under the pointer.
//!
//! # Examples
//!
//! ```no_run
//! use durable_ice_component_select::{Intent, Select};
//! use durable_ice_component_select_adapter_iced::select;
//! use durable_ice_core::Component;
//! use durable_ice_iced::Sheet;
//!
//! #[derive(Debug, Clone)]
//! enum Message { Size(Intent) }
//!
//! struct App { sheet: Sheet, size: Select }
//!
//! impl App {
//!     fn update(&mut self, message: Message) {
//!         match message {
//!             Message::Size(intent) => {
//!                 self.size.apply(intent);
//!             }
//!         }
//!     }
//!
//!     fn view(&self) -> iced::Element<'_, Message> {
//!         select(&self.sheet, &self.size).on_intent(Message::Size).into()
//!     }
//! }
//! ```

#![forbid(unsafe_code)]

use std::fmt;

use durable_ice_component_select::{Intent, MENU, Select};
use durable_ice_core::Component;
use durable_ice_iced::{Sheet, background, border, color, fade, padding};
use durable_ice_style::{Declarations, State};
use iced::widget::overlay::menu;
use iced::widget::{button as iced_button, opaque, pick_list, space, stack};
use iced::{Element, Length, Theme};

/// A select view, styled by the `select` and `select-menu` rules and,
/// optionally, their `/VARIANT` rules. Build one with [`select`].
pub struct SelectView<'a, Message> {
    sheet: &'a Sheet,
    model: &'a Select,
    variant: Option<String>,
    on_intent: Option<Box<dyn Fn(Intent) -> Message + 'a>>,
}

/// A view of `model`.
///
/// # Examples
///
/// ```
/// use durable_ice_component_select::{Intent, Select};
/// use durable_ice_component_select_adapter_iced::select;
/// use durable_ice_iced::Sheet;
/// # #[derive(Clone)] enum Message { Size(Intent) }
/// let sheet = Sheet::default();
/// let model = Select::new(["Small", "Large"]).placeholder("Size");
/// let view: iced::Element<'_, Message> = select(&sheet, &model)
///     .variant("compact")
///     .on_intent(Message::Size)
///     .into();
/// ```
#[must_use]
pub fn select<'a, Message>(sheet: &'a Sheet, model: &'a Select) -> SelectView<'a, Message> {
    SelectView {
        sheet,
        model,
        variant: None,
        on_intent: None,
    }
}

impl<'a, Message> SelectView<'a, Message> {
    /// Styles the field with `select/VARIANT` over `select`, and the list
    /// with `select-menu/VARIANT` over `select-menu`.
    #[must_use]
    pub fn variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into());
        self
    }

    /// How an intent becomes a message. Without one the select is drawn
    /// disabled and produces nothing.
    #[must_use]
    pub fn on_intent(mut self, on_intent: impl Fn(Intent) -> Message + 'a) -> Self {
        self.on_intent = Some(Box::new(on_intent));
        self
    }

    /// Whether the select is drawn inert: disabled, or with nowhere to
    /// send what the user does.
    fn inert(&self) -> bool {
        self.model.disabled || self.on_intent.is_none()
    }

    /// The field's declarations for each iced status, in [`STATUSES`]
    /// order; all of them disabled while [`Self::inert`].
    fn resolve_field(&self) -> [Declarations; 4] {
        let variant = self.variant.as_deref();
        let inert = self.inert();
        STATUSES.map(|(_, states)| {
            let states = if inert { &[State::Disabled] } else { states };
            self.sheet.resolve(Select::NAME, variant, states)
        })
    }

    /// The list's idle declarations and its current entry's.
    fn resolve_menu(&self) -> (Declarations, Declarations) {
        let variant = self.variant.as_deref();
        (
            self.sheet.resolve(MENU, variant, &[State::Idle]),
            self.sheet.resolve(MENU, variant, &[State::Checked]),
        )
    }
}

/// iced's pick list statuses, paired with the stylesheet states each
/// draws.
const STATUSES: [(pick_list::Status, &[State]); 4] = [
    (pick_list::Status::Active, &[State::Idle]),
    (pick_list::Status::Hovered, &[State::Hovered]),
    (
        pick_list::Status::Opened { is_hovered: false },
        &[State::Focused],
    ),
    (
        pick_list::Status::Opened { is_hovered: true },
        &[State::Focused, State::Hovered],
    ),
];

/// Where `status` sits in [`STATUSES`]. A `match` rather than a search,
/// so a status a new iced adds is a compile error here, not a widget
/// silently drawn idle.
fn slot(status: pick_list::Status) -> usize {
    match status {
        pick_list::Status::Active => 0,
        pick_list::Status::Hovered => 1,
        pick_list::Status::Opened { is_hovered: false } => 2,
        pick_list::Status::Opened { is_hovered: true } => 3,
    }
}

/// The field's iced style for one status, over iced's own pick list.
///
/// `placeholder_is_value` is for the inert view, which shows the chosen
/// label through the placeholder slot: it is then drawn as text.
fn style(
    d: &Declarations,
    theme: &Theme,
    status: pick_list::Status,
    placeholder_is_value: bool,
) -> pick_list::Style {
    let fallback = pick_list::default(theme, status);
    let text_color = fade(d.text_color.map_or(fallback.text_color, color), d);
    let placeholder_color = if placeholder_is_value {
        text_color
    } else {
        fade(d.placeholder.map_or(fallback.placeholder_color, color), d)
    };
    pick_list::Style {
        text_color,
        placeholder_color,
        handle_color: fade(d.accent.map_or(fallback.handle_color, color), d),
        background: background(d, Some(fallback.background)).unwrap_or(fallback.background),
        border: border(d, fallback.border),
    }
}

/// The list's iced style, over iced's own menu: `idle` for the list,
/// `current` for the entry under the pointer.
fn menu_style(idle: &Declarations, current: &Declarations, theme: &Theme) -> menu::Style {
    let fallback = menu::default(theme);
    menu::Style {
        background: background(idle, Some(fallback.background)).unwrap_or(fallback.background),
        border: border(idle, fallback.border),
        text_color: fade(idle.text_color.map_or(fallback.text_color, color), idle),
        selected_text_color: fade(
            current
                .text_color
                .map_or(fallback.selected_text_color, color),
            current,
        ),
        selected_background: background(current, Some(fallback.selected_background))
            .unwrap_or(fallback.selected_background),
        ..fallback
    }
}

/// One listed option: its index in the model, and its label.
///
/// The pick list compares entries to find the selected one, so equality
/// is by index: two options with the same label stay distinct.
#[derive(Debug, Clone)]
struct Entry {
    index: usize,
    label: String,
}

impl PartialEq for Entry {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}

impl fmt::Display for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.label)
    }
}

/// The option type of a select with no [`SelectView::on_intent`]: it has
/// no values, so its list is empty and nothing can ever be chosen, which
/// lets the pick list be built without a message to send.
#[derive(Debug, Clone, PartialEq)]
enum Inert {}

impl fmt::Display for Inert {
    fn fmt(&self, _: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {}
    }
}

/// The model's enabled options, as listed.
fn entries(model: &Select) -> Vec<Entry> {
    model
        .options
        .iter()
        .enumerate()
        .filter(|(_, o)| !o.disabled)
        .map(|(index, o)| Entry {
            index,
            label: o.label.clone(),
        })
        .collect()
}

/// Covers `field` so pointer presses never reach it.
fn cover<'a, Message: 'a>(field: Element<'a, Message>) -> Element<'a, Message> {
    stack![
        field,
        opaque(space().width(Length::Fill).height(Length::Fill))
    ]
    .into()
}

impl<'a, Message: Clone + 'a> From<SelectView<'a, Message>> for Element<'a, Message> {
    fn from(view: SelectView<'a, Message>) -> Self {
        let field = view.resolve_field();
        let (menu_idle, menu_current) = view.resolve_menu();
        let idle = &field[0];
        let pad = padding(&idle.padding, iced_button::DEFAULT_PADDING);
        let size = idle.font_size;
        let model = view.model;
        let chosen = model.selected_option().map(|o| o.label.clone());
        let menu = move |theme: &Theme| menu_style(&menu_idle, &menu_current, theme);

        let Some(on_intent) = view.on_intent else {
            // Nothing to send: an empty list of uninhabited options, with
            // the chosen label shown through the placeholder.
            let label = chosen.clone().unwrap_or_else(|| model.placeholder.clone());
            let shows_value = chosen.is_some();
            let mut list = pick_list(Vec::<Inert>::new(), None::<Inert>, |never| match never {})
                .placeholder(label)
                .padding(pad)
                .style(move |theme, status| style(&field[slot(status)], theme, status, shows_value))
                .menu_style(menu);
            if let Some(size) = size {
                list = list.text_size(size);
            }
            return cover(list.into());
        };

        let selected = model
            .selected
            .zip(chosen)
            .map(|(index, label)| Entry { index, label });
        let open = on_intent(Intent::Open);
        let close = on_intent(Intent::Close);
        let mut list = pick_list(entries(model), selected, move |e: Entry| {
            on_intent(Intent::Choose(e.index))
        })
        .padding(pad)
        .on_open(open)
        .on_close(close)
        .style(move |theme, status| style(&field[slot(status)], theme, status, false))
        .menu_style(menu);
        if !model.placeholder.is_empty() {
            list = list.placeholder(model.placeholder.clone());
        }
        if let Some(size) = size {
            list = list.text_size(size);
        }

        if model.disabled {
            cover(list.into())
        } else {
            list.into()
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use durable_ice_component_select::SelectOption;
    use durable_ice_style::Stylesheet;
    use iced::Background;
    use iced::widget::pick_list::Status;

    fn sheet(src: &str) -> Sheet {
        Sheet::new(Stylesheet::from_trongo(src).unwrap())
    }

    fn named(name: &str) -> iced::Color {
        color(durable_ice_style::Color::parse(name).unwrap())
    }

    fn styled(
        sheet: &Sheet,
        model: &Select,
        variant: Option<&str>,
        status: Status,
    ) -> pick_list::Style {
        let mut v = select::<()>(sheet, model).on_intent(|_| ());
        if let Some(name) = variant {
            v = v.variant(name);
        }
        let field = v.resolve_field();
        style(&field[slot(status)], &Theme::Dark, status, false)
    }

    fn menu_styled(sheet: &Sheet) -> menu::Style {
        let model = Select::default();
        let (idle, current) = select::<()>(sheet, &model).resolve_menu();
        menu_style(&idle, &current, &Theme::Dark)
    }

    #[test]
    fn every_status_resolves_to_its_own_states() {
        let s = sheet(
            r#"{:select {:uno [:bg-black (hover :bg-white) (focus :bg-red-500) (focus :text-white)]}}"#,
        );
        let model = Select::new(["a"]);
        let bg = |status| styled(&s, &model, None, status).background;
        assert_eq!(bg(Status::Active), Background::Color(iced::Color::BLACK));
        assert_eq!(bg(Status::Hovered), Background::Color(iced::Color::WHITE));
        assert_eq!(
            bg(Status::Opened { is_hovered: false }),
            Background::Color(named("red-500"))
        );
        // Focus and hover both apply; hover is earlier in precedence, so
        // focus's background wins and hover fills in nothing else here.
        let open_hovered = styled(&s, &model, None, Status::Opened { is_hovered: true });
        assert_eq!(open_hovered.background, Background::Color(named("red-500")));
        assert_eq!(open_hovered.text_color, iced::Color::WHITE);
    }

    #[test]
    fn hover_layers_over_an_open_field() {
        let s = sheet(r#"{:select {:uno [(focus :bg-black) (hover :border-white)]}}"#);
        let model = Select::new(["a"]);
        let d = styled(&s, &model, None, Status::Opened { is_hovered: true });
        assert_eq!(d.background, Background::Color(iced::Color::BLACK));
        assert_eq!(d.border.color, iced::Color::WHITE);
    }

    #[test]
    fn a_disabled_select_is_disabled_in_every_status() {
        let s = sheet(r#"{:select {:uno [:bg-black (hover :bg-white) (disabled :bg-red-500)]}}"#);
        let model = Select::new(["a"]).disabled(true);
        for status in STATUSES.map(|(s, _)| s) {
            assert_eq!(
                styled(&s, &model, None, status).background,
                Background::Color(named("red-500"))
            );
        }
    }

    #[test]
    fn no_intent_handler_draws_disabled() {
        let s = sheet(r#"{:select {:uno [:bg-black (disabled :bg-white)]}}"#);
        let model = Select::new(["a"]);
        let v = select::<()>(&s, &model);
        assert!(v.inert());
        assert_eq!(
            v.resolve_field()[0].background,
            Some(durable_ice_style::Color::WHITE)
        );
    }

    #[test]
    fn placeholder_and_accent_color_the_placeholder_and_handle() {
        let s = sheet(r#"{:select {:placeholder "red-500" :accent "white"}}"#);
        let d = styled(&s, &Select::new(["a"]), None, Status::Active);
        assert_eq!(d.placeholder_color, named("red-500"));
        assert_eq!(d.handle_color, iced::Color::WHITE);
    }

    #[test]
    fn an_inert_value_is_drawn_as_text_not_placeholder() {
        let s = sheet(r#"{:select {:placeholder "red-500" :color "white"}}"#);
        let field = select::<()>(&s, &Select::new(["a"])).resolve_field();
        let d = style(&field[0], &Theme::Dark, Status::Active, true);
        assert_eq!(d.placeholder_color, iced::Color::WHITE);
    }

    #[test]
    fn unset_fields_fall_back_to_iced() {
        let s = sheet(r#"{:select {:uno [:rounded-lg]}}"#);
        for status in STATUSES.map(|(s, _)| s) {
            let ours = styled(&s, &Select::new(["a"]), None, status);
            let theirs = pick_list::default(&Theme::Dark, status);
            assert_eq!(ours.background, theirs.background);
            assert_eq!(ours.text_color, theirs.text_color);
            assert_eq!(ours.placeholder_color, theirs.placeholder_color);
            assert_eq!(ours.handle_color, theirs.handle_color);
            assert_eq!(ours.border.color, theirs.border.color);
            assert_eq!(ours.border.radius, iced::border::radius(8));
        }
        let menu = menu_styled(&s);
        assert_eq!(menu, menu::default(&Theme::Dark));
    }

    #[test]
    fn the_menu_takes_its_current_entry_from_checked() {
        let s = sheet(
            r#"{:select-menu {:uno [:bg-black :text-white :border-white (selected :bg-white) (selected :text-black)]}}"#,
        );
        let m = menu_styled(&s);
        assert_eq!(m.background, Background::Color(iced::Color::BLACK));
        assert_eq!(m.text_color, iced::Color::WHITE);
        assert_eq!(m.border.color, iced::Color::WHITE);
        assert_eq!(m.selected_background, Background::Color(iced::Color::WHITE));
        assert_eq!(m.selected_text_color, iced::Color::BLACK);
    }

    #[test]
    fn opacity_fades_every_color() {
        let s = sheet(
            r#"{:select {:uno [:bg-white :text-white :border-white :op-50] :placeholder "white" :accent "white"}
               :select-menu {:uno [:bg-white :text-white (selected :bg-white) (selected :text-white) (selected :op-50)]}}"#,
        );
        let d = styled(&s, &Select::new(["a"]), None, Status::Active);
        assert_eq!(
            d.background,
            Background::Color(iced::Color::WHITE.scale_alpha(0.5))
        );
        for c in [
            d.text_color,
            d.border.color,
            d.placeholder_color,
            d.handle_color,
        ] {
            assert_eq!(c.a, 0.5);
        }
        let m = menu_styled(&s);
        assert_eq!(m.text_color.a, 1.0, "the list itself is not faded");
        assert_eq!(m.selected_text_color.a, 0.5);
        assert_eq!(
            m.selected_background,
            Background::Color(iced::Color::WHITE.scale_alpha(0.5))
        );
    }

    #[test]
    fn variants_layer_over_the_component_and_menu() {
        let s = sheet(
            r#"{:select {:uno [:bg-black :text-white]} :select/danger {:uno [:bg-red-600]}
               :select-menu/danger {:uno [:bg-red-600]}}"#,
        );
        let model = Select::new(["a"]);
        let d = styled(&s, &model, Some("danger"), Status::Active);
        assert_eq!(d.text_color, iced::Color::WHITE);
        assert_eq!(d.background, Background::Color(named("red-600")));
        let (idle, _) = select::<()>(&s, &model).variant("danger").resolve_menu();
        assert!(idle.background.is_some());
    }

    #[test]
    fn disabled_options_are_left_out_and_indices_kept() {
        let model = Select::new([
            SelectOption::new("a"),
            SelectOption::new("b").disabled(true),
            SelectOption::new("a"),
        ]);
        let listed = entries(&model);
        assert_eq!(listed.iter().map(|e| e.index).collect::<Vec<_>>(), [0, 2]);
        assert_ne!(listed[0], listed[1], "same label, different option");
        assert_eq!(listed[1].to_string(), "a");
    }

    #[test]
    fn every_view_builds() {
        let s = Sheet::default();
        let live = Select::new(["a", "b"])
            .selected(Some(1))
            .placeholder("Pick");
        let off = live.clone().disabled(true);
        let _: Element<'_, Intent> = select(&s, &live).on_intent(|i| i).into();
        let _: Element<'_, Intent> = select(&s, &off).on_intent(|i| i).into();
        let _: Element<'_, Intent> = select(&s, &live).into();
    }

    #[test]
    fn every_status_has_its_own_slot() {
        for (i, entry) in STATUSES.iter().enumerate() {
            assert_eq!(slot(entry.0), i);
        }
    }
}
