//! Draws a [`durable_ice_component_tabs::Tabs`] with iced.
//!
//! The bar is an iced container styled under `tabs`, holding a row of
//! iced buttons (a column, for a vertical bar), each styled under `tab`.
//! A tab's stylesheet state comes from the iced button's status, plus
//! `selected:` for the selected tab; a disabled tab is drawn `disabled`.
//!
//! # Keyboard
//!
//! iced buttons cannot take keyboard focus, so this adapter never sees an
//! arrow key and cannot move the selection by itself. The app decides
//! when the tab bar has the keyboard, and feeds it keys from a
//! subscription: [`durable_ice_iced::key`] turns an iced key into a
//! [`durable_ice_core::Key`], and [`Tabs::on_key`] turns that into an
//! [`Intent`] to apply like any other.
//!
//! ```no_run
//! use durable_ice_component_tabs::{Intent, Tabs};
//! use durable_ice_core::Component;
//! use iced::{Subscription, keyboard};
//!
//! #[derive(Debug, Clone)]
//! enum Message { Tabs(Intent), Key(keyboard::Key) }
//!
//! struct App { tabs: Tabs }
//!
//! impl App {
//!     fn subscription(&self) -> Subscription<Message> {
//!         keyboard::listen().filter_map(|event| match event {
//!             keyboard::Event::KeyPressed { key, .. } => Some(Message::Key(key)),
//!             _ => None,
//!         })
//!     }
//!
//!     fn update(&mut self, message: Message) {
//!         let intent = match message {
//!             Message::Tabs(intent) => Some(intent),
//!             Message::Key(key) => durable_ice_iced::key(&key).and_then(|k| self.tabs.on_key(k)),
//!         };
//!         if let Some(intent) = intent {
//!             self.tabs.apply(intent);
//!         }
//!     }
//! }
//! ```
//!
//! # Examples
//!
//! ```no_run
//! use durable_ice_component_tabs::{Intent, Tabs};
//! use durable_ice_component_tabs_adapter_iced::tabs;
//! use durable_ice_iced::Sheet;
//!
//! #[derive(Debug, Clone)]
//! enum Message { Tabs(Intent) }
//!
//! fn view<'a>(sheet: &'a Sheet, model: &'a Tabs) -> iced::Element<'a, Message> {
//!     tabs(sheet, model).variant("underline").on_intent(Message::Tabs).into()
//! }
//! ```

#![forbid(unsafe_code)]

use durable_ice_component_tabs::{Intent, TAB, Tabs};
use durable_ice_core::{Component, Orientation};
use durable_ice_iced::{Sheet, background, border, color, container_style, fade, padding};
use durable_ice_style::{Declarations, State};
use iced::widget::{Column, Row, button as iced_button, container as iced_container, text};
use iced::{Element, Theme};

/// A tab bar view: the bar styled by the `tabs` rule, each tab by the
/// `tab` rule, and both, optionally, by their `/VARIANT` rules. Build one
/// with [`tabs`].
///
/// Without [`TabsView::on_intent`] every tab is drawn disabled, as a
/// button with no `on_press` is.
pub struct TabsView<'a, Message> {
    sheet: &'a Sheet,
    model: &'a Tabs,
    variant: Option<String>,
    spacing: f32,
    on_intent: Option<Box<dyn Fn(Intent) -> Message + 'a>>,
}

/// A view of `model`.
///
/// # Examples
///
/// ```
/// use durable_ice_component_tabs::{Intent, Tabs};
/// use durable_ice_component_tabs_adapter_iced::tabs;
/// use durable_ice_iced::Sheet;
/// # #[derive(Clone)] enum Message { Tabs(Intent) }
/// let sheet = Sheet::default();
/// let model = Tabs::new(["General", "Advanced"]);
/// let bar: iced::Element<'_, Message> = tabs(&sheet, &model)
///     .on_intent(Message::Tabs)
///     .into();
/// ```
#[must_use]
pub fn tabs<'a, Message>(sheet: &'a Sheet, model: &'a Tabs) -> TabsView<'a, Message> {
    TabsView {
        sheet,
        model,
        variant: None,
        spacing: 0.0,
        on_intent: None,
    }
}

impl<'a, Message> TabsView<'a, Message> {
    /// Styles the bar with `tabs/VARIANT` over `tabs`, and each tab with
    /// `tab/VARIANT` over `tab`.
    #[must_use]
    pub fn variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into());
        self
    }

    /// The gap between tabs, in pixels; none by default. Like padding
    /// between widgets, it is layout rather than style, so it is set here.
    #[must_use]
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    /// How a click on a tab becomes the app's message. The adapter only
    /// ever produces [`Intent::Select`]; pass the intent to
    /// [`Component::apply`], which refuses disabled and already-selected
    /// tabs.
    #[must_use]
    pub fn on_intent(mut self, on_intent: impl Fn(Intent) -> Message + 'a) -> Self {
        self.on_intent = Some(Box::new(on_intent));
        self
    }

    /// The declarations for tab `index` in each iced status, in
    /// [`STATUSES`] order.
    fn resolve(&self, index: usize) -> [Declarations; 4] {
        let variant = self.variant.as_deref();
        let selected = index == self.model.selected;
        let disabled = self.model.tabs.get(index).is_some_and(|t| t.disabled);
        STATUSES.map(|(_, state)| {
            let mut states = vec![state];
            if selected {
                states.push(State::Checked);
            }
            if disabled {
                states.push(State::Disabled);
            }
            self.sheet.resolve(TAB, variant, &states)
        })
    }
}

/// iced's button statuses, paired with the stylesheet state each draws.
/// The selected tab is drawn in `Checked` as well.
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

/// The iced style for one tab in one status.
///
/// Unset fields fall back to iced's primary button for the selected tab
/// and its borderless text button for the rest, so an unstyled bar still
/// shows which tab is selected.
fn style(
    d: &Declarations,
    theme: &Theme,
    status: iced_button::Status,
    selected: bool,
) -> iced_button::Style {
    let fallback = if selected {
        iced_button::primary(theme, status)
    } else {
        iced_button::text(theme, status)
    };
    iced_button::Style {
        background: background(d, fallback.background),
        text_color: fade(d.text_color.map_or(fallback.text_color, color), d),
        border: border(d, fallback.border),
        ..fallback
    }
}

impl<'a, Message: Clone + 'a> From<TabsView<'a, Message>> for Element<'a, Message> {
    fn from(view: TabsView<'a, Message>) -> Self {
        let buttons: Vec<Element<'a, Message>> = view
            .model
            .tabs
            .iter()
            .enumerate()
            .map(|(i, tab)| {
                let resolved = view.resolve(i);
                let idle = &resolved[0];
                let selected = i == view.model.selected;

                let mut label = text(tab.label.as_str());
                if let Some(size) = idle.font_size {
                    label = label.size(size);
                }
                let on_press = match &view.on_intent {
                    Some(f) if !tab.disabled => Some(f(Intent::Select(i))),
                    _ => None,
                };

                iced_button(label)
                    .padding(padding(&idle.padding, iced_button::DEFAULT_PADDING))
                    .on_press_maybe(on_press)
                    .style(move |theme, status| {
                        let s = slot(status);
                        style(&resolved[s], theme, status, selected)
                    })
                    .into()
            })
            .collect();

        let content: Element<'a, Message> = match view.model.orientation {
            Orientation::Horizontal => Row::with_children(buttons).spacing(view.spacing).into(),
            Orientation::Vertical => Column::with_children(buttons).spacing(view.spacing).into(),
        };

        let bar = view
            .sheet
            .resolve(Tabs::NAME, view.variant.as_deref(), &[State::Idle]);
        iced_container(content)
            .padding(padding(&bar.padding, iced::Padding::ZERO))
            .style(move |_theme| container_style(&bar))
            .into()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use durable_ice_component_tabs::Tab;
    use durable_ice_style::Stylesheet;
    use iced::Background;
    use iced::widget::button::Status;

    fn sheet(src: &str) -> Sheet {
        Sheet::new(Stylesheet::from_trongo(src).unwrap())
    }

    fn model() -> Tabs {
        Tabs::new(["a", "b"]).with_tab(Tab::new("c").disabled(true))
    }

    fn styled(
        sheet: &Sheet,
        model: &Tabs,
        variant: Option<&str>,
        index: usize,
        status: Status,
    ) -> iced_button::Style {
        let mut v = tabs::<()>(sheet, model);
        if let Some(variant) = variant {
            v = v.variant(variant);
        }
        let resolved = v.resolve(index);
        let i = slot(status);
        style(&resolved[i], &Theme::Dark, status, index == model.selected)
    }

    fn bg(c: iced::Color) -> Option<Background> {
        Some(Background::Color(c))
    }

    #[test]
    fn every_status_resolves_to_its_own_state() {
        let s = sheet(
            r#"{:tab {:uno [:bg-black (hover :bg-white) (active :bg-red-500) (disabled :bg-transparent)]}}"#,
        );
        let m = model();
        let at = |status| styled(&s, &m, None, 1, status).background;
        assert_eq!(at(Status::Active), bg(iced::Color::BLACK));
        assert_eq!(at(Status::Hovered), bg(iced::Color::WHITE));
        assert_eq!(
            at(Status::Pressed),
            bg(color(durable_ice_style::Color::parse("red-500").unwrap()))
        );
        assert_eq!(at(Status::Disabled), bg(iced::Color::TRANSPARENT));
    }

    #[test]
    fn the_selected_tab_is_drawn_selected_even_under_the_pointer() {
        let s = sheet(r#"{:tab {:uno [:bg-black (hover :bg-red-500) (selected :bg-white)]}}"#);
        let m = model();
        assert_eq!(
            styled(&s, &m, None, 0, Status::Active).background,
            bg(iced::Color::WHITE)
        );
        assert_eq!(
            styled(&s, &m, None, 0, Status::Hovered).background,
            bg(iced::Color::WHITE)
        );
        assert_eq!(
            styled(&s, &m, None, 1, Status::Active).background,
            bg(iced::Color::BLACK)
        );
    }

    #[test]
    fn a_disabled_tab_is_drawn_disabled_whatever_its_status() {
        let s = sheet(r#"{:tab {:uno [:bg-black (disabled :bg-white)]}}"#);
        let m = model();
        assert_eq!(
            styled(&s, &m, None, 2, Status::Active).background,
            bg(iced::Color::WHITE)
        );
    }

    #[test]
    fn unset_fields_fall_back_to_iced() {
        let s = sheet(r#"{:tab {:uno [:rounded-lg]}}"#);
        let m = model();
        let selected = styled(&s, &m, None, 0, Status::Active);
        let primary = iced_button::primary(&Theme::Dark, Status::Active);
        assert_eq!(selected.background, primary.background);
        assert_eq!(selected.text_color, primary.text_color);
        assert_eq!(selected.border.radius, iced::border::radius(8));

        let other = styled(&s, &m, None, 1, Status::Hovered);
        let plain = iced_button::text(&Theme::Dark, Status::Hovered);
        assert_eq!(other.background, plain.background);
        assert_eq!(other.text_color, plain.text_color);
    }

    #[test]
    fn opacity_fades_every_color() {
        let s = sheet(r#"{:tab {:uno [:bg-white :text-white :border-white (disabled :op-50)]}}"#);
        let m = model();
        let d = styled(&s, &m, None, 2, Status::Disabled);
        assert_eq!(d.background, bg(iced::Color::WHITE.scale_alpha(0.5)));
        assert_eq!(d.text_color.a, 0.5);
        assert_eq!(d.border.color.a, 0.5);
    }

    #[test]
    fn variants_layer_over_the_component() {
        let s = sheet(r#"{:tab {:uno [:bg-black :text-white]} :tab/pill {:uno [:bg-red-600]}}"#);
        let m = model();
        let d = styled(&s, &m, Some("pill"), 1, Status::Active);
        assert_eq!(d.text_color, iced::Color::WHITE);
        assert_ne!(d.background, bg(iced::Color::BLACK));
    }

    #[test]
    fn the_bar_is_styled_under_tabs_and_invisible_unstyled() {
        let unstyled = container_style(&Declarations::default());
        assert_eq!(unstyled.background, None);
        assert_eq!(unstyled.border.width, 0.0);

        let s = sheet(r#"{:tabs {:uno [:bg-white :border]}}"#);
        let d = s.resolve(Tabs::NAME, None, &[State::Idle]);
        let styled = container_style(&d);
        assert_eq!(styled.background, bg(iced::Color::WHITE));
        assert_eq!(styled.border.width, 1.0);
    }

    #[test]
    fn views_build_in_both_orientations() {
        let s = Sheet::default();
        let m = model();
        let _: Element<'_, Intent> = tabs(&s, &m).on_intent(|i| i).into();
        let m = m.orientation(Orientation::Vertical);
        let _: Element<'_, Intent> = tabs(&s, &m).spacing(4.0).into();
    }

    #[test]
    fn every_status_has_its_own_slot() {
        for (i, entry) in STATUSES.iter().enumerate() {
            assert_eq!(slot(entry.0), i);
        }
    }
}
