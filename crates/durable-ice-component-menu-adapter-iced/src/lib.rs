//! Draws a [`durable_ice_component_menu::Menu`] with iced: a trigger
//! button and, while the model is open, a list of items floating under
//! it.
//!
//! The list is drawn from the model, not kept by the widget: it shows
//! exactly when `open` is true and highlights exactly `highlighted`. What
//! the user does comes back as the model's [`Intent`]s, so nothing
//! changes on screen until the app applies them.
//!
//! # Pointer and keyboard
//!
//! - Clicking the trigger is [`Intent::Toggle`].
//! - Moving over an enabled item is [`Intent::Highlight`], and clicking
//!   one is [`Intent::Activate`]. Disabled items are listed but inert.
//! - A click anywhere outside the open list is [`Intent::Close`], and is
//!   swallowed: it closes the menu and does nothing else, as a native
//!   menu's dismissing click does. That includes a click on the trigger.
//! - While the list is open, keys go to it through
//!   [`Menu::on_key`](durable_ice_component_menu::Menu::on_key): arrows,
//!   Home and End move the highlight, Enter and Space activate, Escape
//!   closes.
//!
//! The trigger is not in iced's focus chain, so the keyboard cannot open
//! a closed menu through this widget. An app that wants a shortcut for
//! that feeds keys to `on_key` from a subscription.
//!
//! # Placement
//!
//! The list opens below the trigger, left edges aligned. If it would run
//! off the right of the window it is aligned by right edges instead, and
//! if there is no room below it opens above.
//!
//! # Styling
//!
//! The trigger is styled under `menu`:
//!
//! | iced status | states     |
//! | ----------- | ---------- |
//! | `Active`    | idle       |
//! | `Hovered`   | `hover`    |
//! | `Pressed`   | `active`   |
//! | `Disabled`  | `disabled` |
//!
//! with `focus` added while the list is open. A menu given no
//! [`on_intent`](MenuView::on_intent) is drawn disabled.
//!
//! The list's panel is styled under `menu-list` ([`LIST`]): background,
//! border and padding. Items are styled under `menu-item` ([`ITEM`]):
//! text color and size, padding, and a background drawn across the whole
//! width of the list. The highlighted item is drawn `hover`, a disabled
//! one `disabled`. The rule above a separated item takes its color from
//! the `menu-separator` ([`SEPARATOR`]) background. Anything unset comes
//! from iced's own menu style for the theme.
//!
//! # Examples
//!
//! ```no_run
//! use durable_ice_component_menu::{Change, Intent, Menu};
//! use durable_ice_component_menu_adapter_iced::menu;
//! use durable_ice_core::Component;
//! use durable_ice_iced::Sheet;
//!
//! #[derive(Debug, Clone)]
//! enum Message { File(Intent) }
//!
//! struct App { sheet: Sheet, file: Menu }
//!
//! impl App {
//!     fn update(&mut self, message: Message) {
//!         match message {
//!             Message::File(intent) => match self.file.apply(intent) {
//!                 Some(Change::Activated(0)) => { /* open */ }
//!                 _ => {}
//!             },
//!         }
//!     }
//!
//!     fn view(&self) -> iced::Element<'_, Message> {
//!         menu(&self.sheet, &self.file).on_intent(Message::File).into()
//!     }
//! }
//! ```

#![forbid(unsafe_code)]

use durable_ice_component_menu::{ITEM, Intent, LIST, Menu, SEPARATOR};
use durable_ice_core::Component;
use durable_ice_iced::{Sheet, background, border, color, fade, padding};
use durable_ice_style::{Declarations, State};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree};
use iced::advanced::{Clipboard, Shell, Widget, mouse, overlay, renderer};
use iced::widget::overlay::menu as iced_menu;
use iced::widget::{button as iced_button, container, text};
use iced::{
    Background, Border, Color, Element, Event, Length, Padding, Point, Rectangle, Renderer, Size,
    Theme, Vector, keyboard,
};

/// The space between the trigger and the list, in pixels.
const GAP: f32 = 4.0;

/// The height a separator adds above its item, rule included.
const SEPARATOR_HEIGHT: f32 = 9.0;

/// A menu view, styled by the `menu`, `menu-list`, `menu-item` and
/// `menu-separator` rules and, optionally, their `/VARIANT` rules. Build
/// one with [`menu`].
pub struct MenuView<'a, Message> {
    sheet: &'a Sheet,
    model: &'a Menu,
    variant: Option<String>,
    min_width: f32,
    on_intent: Option<Box<dyn Fn(Intent) -> Message + 'a>>,
}

/// A view of `model`.
///
/// # Examples
///
/// ```
/// use durable_ice_component_menu::{Intent, Menu};
/// use durable_ice_component_menu_adapter_iced::menu;
/// use durable_ice_iced::Sheet;
/// # #[derive(Clone)] enum Message { Main(Intent) }
/// let sheet = Sheet::default();
/// let model = Menu::new("\u{2630}", ["About", "Exit"]);
/// let view: iced::Element<'_, Message> = menu(&sheet, &model)
///     .variant("toolbar")
///     .min_width(160.0)
///     .on_intent(Message::Main)
///     .into();
/// ```
#[must_use]
pub fn menu<'a, Message>(sheet: &'a Sheet, model: &'a Menu) -> MenuView<'a, Message> {
    MenuView {
        sheet,
        model,
        variant: None,
        min_width: 0.0,
        on_intent: None,
    }
}

impl<'a, Message> MenuView<'a, Message> {
    /// Styles every part with its `/VARIANT` rule over the plain one:
    /// `menu/VARIANT`, `menu-list/VARIANT` and so on.
    #[must_use]
    pub fn variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into());
        self
    }

    /// The narrowest the open list may be, in pixels, padding included.
    /// It is as wide as its widest item otherwise. A width that is not a
    /// non-negative number is ignored.
    #[must_use]
    pub fn min_width(mut self, width: f32) -> Self {
        if width.is_finite() && width >= 0.0 {
            self.min_width = width;
        }
        self
    }

    /// How an intent becomes a message. Without one the menu is drawn
    /// disabled and never opens.
    #[must_use]
    pub fn on_intent(mut self, on_intent: impl Fn(Intent) -> Message + 'a) -> Self {
        self.on_intent = Some(Box::new(on_intent));
        self
    }

    /// Whether the menu is drawn inert: disabled, or with nowhere to send
    /// what the user does.
    fn inert(&self) -> bool {
        self.model.disabled || self.on_intent.is_none()
    }

    fn resolve(&self, name: &str, states: &[State]) -> Declarations {
        self.sheet.resolve(name, self.variant.as_deref(), states)
    }

    /// The trigger's declarations for each iced status, in [`STATUSES`]
    /// order: `focus` layered on while open, and all of them disabled
    /// while [`Self::inert`].
    fn resolve_trigger(&self) -> [Declarations; 4] {
        let inert = self.inert();
        let open = self.model.open;
        STATUSES.map(|(_, state)| {
            if inert {
                self.resolve(Menu::NAME, &[State::Disabled])
            } else if open {
                self.resolve(Menu::NAME, &[state, State::Focused])
            } else {
                self.resolve(Menu::NAME, &[state])
            }
        })
    }

    /// The list's declarations.
    fn resolve_list(&self) -> Styles {
        Styles {
            list: self.resolve(LIST, &[State::Idle]),
            items: ITEM_STATES.map(|state| self.resolve(ITEM, &[state])),
            separator: self.resolve(SEPARATOR, &[State::Idle]),
        }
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
/// so a status a new iced adds is a compile error here, not a trigger
/// silently drawn idle.
fn slot(status: iced_button::Status) -> usize {
    match status {
        iced_button::Status::Active => 0,
        iced_button::Status::Hovered => 1,
        iced_button::Status::Pressed => 2,
        iced_button::Status::Disabled => 3,
    }
}

/// The trigger's iced style for one status, over iced's own primary
/// button, as the button adapter draws it.
fn trigger_style(
    d: &Declarations,
    theme: &Theme,
    status: iced_button::Status,
) -> iced_button::Style {
    let fallback = iced_button::primary(theme, status);
    iced_button::Style {
        background: background(d, fallback.background),
        text_color: fade(d.text_color.map_or(fallback.text_color, color), d),
        border: border(d, fallback.border),
        ..fallback
    }
}

/// The states an item can be drawn in, in [`Styles::items`] order.
const ITEM_STATES: [State; 3] = [State::Idle, State::Hovered, State::Disabled];

/// Everything the open list is drawn with, resolved once per view.
#[derive(Debug, Clone, Default)]
struct Styles {
    list: Declarations,
    /// Idle, highlighted and disabled items.
    items: [Declarations; 3],
    separator: Declarations,
}

/// How an item looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    Idle,
    Highlighted,
    Disabled,
}

impl Look {
    fn of(model: &Menu, index: usize) -> Self {
        if !model.is_available(index) {
            Look::Disabled
        } else if model.highlighted == Some(index) {
            Look::Highlighted
        } else {
            Look::Idle
        }
    }
}

impl Styles {
    fn item(&self, look: Look) -> &Declarations {
        match look {
            Look::Idle => &self.items[0],
            Look::Highlighted => &self.items[1],
            Look::Disabled => &self.items[2],
        }
    }

    /// The panel's fill and outline.
    fn panel(&self, theme: &Theme) -> (Background, Border) {
        let fallback = iced_menu::default(theme);
        (
            background(&self.list, Some(fallback.background)).unwrap_or(fallback.background),
            border(&self.list, fallback.border),
        )
    }

    /// An item's fill, if it has one, and its text color.
    fn item_colors(&self, theme: &Theme, look: Look) -> (Option<Background>, Color) {
        let fallback = iced_menu::default(theme);
        let d = self.item(look);
        let (fill, ink) = match look {
            Look::Idle => (None, fallback.text_color),
            Look::Highlighted => (
                Some(fallback.selected_background),
                fallback.selected_text_color,
            ),
            // Unstyled, a disabled item is the idle text at half strength,
            // so it reads as disabled with no stylesheet at all.
            Look::Disabled => (None, fallback.text_color.scale_alpha(0.5)),
        };
        let ink = fade(d.text_color.map_or(ink, color), d);
        (background(d, fill), ink)
    }

    /// The color of the rule above a separated item.
    fn separator(&self, theme: &Theme) -> Color {
        let fallback = iced_menu::default(theme).border.color;
        fade(
            self.separator.background.map_or(fallback, color),
            &self.separator,
        )
    }
}

/// The widget a [`MenuView`] becomes: the trigger, and one element per
/// item for the list.
struct Dropdown<'a, Message> {
    model: &'a Menu,
    styles: Styles,
    min_width: f32,
    /// `None` while inert, so an inert menu never draws its list.
    on_intent: Option<Box<dyn Fn(Intent) -> Message + 'a>>,
    /// The trigger, then each item, in model order.
    children: Vec<Element<'a, Message>>,
}

impl<'a, Message: Clone + 'a> From<MenuView<'a, Message>> for Element<'a, Message> {
    fn from(view: MenuView<'a, Message>) -> Self {
        let trigger = view.resolve_trigger();
        let styles = view.resolve_list();
        let model = view.model;
        let inert = view.inert();

        let idle = &trigger[0];
        let mut label = text(model.label.clone());
        if let Some(size) = idle.font_size {
            label = label.size(size);
        }
        let press = match &view.on_intent {
            Some(f) if !inert => Some(f(Intent::Toggle)),
            _ => None,
        };
        let pad = padding(&idle.padding, iced_button::DEFAULT_PADDING);
        let trigger = iced_button(label)
            .padding(pad)
            .on_press_maybe(press)
            .style(move |theme, status| trigger_style(&trigger[slot(status)], theme, status));

        let items = model.items.iter().enumerate().map(|(i, item)| {
            let d = styles.item(Look::of(model, i));
            let mut label = text(item.label.clone());
            if let Some(size) = d.font_size {
                label = label.size(size);
            }
            container(label)
                .padding(padding(&d.padding, Padding::from([4, 10])))
                .into()
        });
        let children = std::iter::once(trigger.into()).chain(items).collect();

        Element::new(Dropdown {
            model,
            styles,
            min_width: view.min_width,
            on_intent: if inert { None } else { view.on_intent },
            children,
        })
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Dropdown<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
    }

    fn size(&self) -> Size<Length> {
        self.children[0].as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let node = self.children[0]
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        layout::Node::with_children(node.size(), vec![node])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(trigger) = layout.children().next() {
            self.children[0].as_widget_mut().operate(
                &mut tree.children[0],
                trigger,
                renderer,
                operation,
            );
        }
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        if let Some(trigger) = layout.children().next() {
            self.children[0].as_widget_mut().update(
                &mut tree.children[0],
                event,
                trigger,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        layout
            .children()
            .next()
            .map_or_else(Default::default, |trigger| {
                self.children[0].as_widget().mouse_interaction(
                    &tree.children[0],
                    trigger,
                    cursor,
                    viewport,
                    renderer,
                )
            })
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if let Some(trigger) = layout.children().next() {
            self.children[0].as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                trigger,
                cursor,
                viewport,
            );
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        _renderer: &Renderer,
        _viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        if !self.model.open || self.model.items.is_empty() {
            return None;
        }
        let on_intent = self.on_intent.as_deref()?;
        let (_, items) = self.children.split_first_mut()?;
        let (_, trees) = tree.children.split_first_mut()?;
        Some(overlay::Element::new(Box::new(List {
            model: self.model,
            styles: &self.styles,
            min_width: self.min_width,
            on_intent,
            items,
            trees,
            anchor: layout.bounds() + translation,
        })))
    }
}

/// The open list, floating over everything else.
struct List<'a, 'b, Message> {
    model: &'b Menu,
    styles: &'a Styles,
    min_width: f32,
    on_intent: &'a (dyn Fn(Intent) -> Message + 'b),
    items: &'a mut [Element<'b, Message>],
    trees: &'a mut [Tree],
    /// The trigger's bounds, in window coordinates.
    anchor: Rectangle,
}

/// Where the list goes: below `anchor`, left edges aligned, unless that
/// runs off `window`. Past the right edge it aligns right edges instead;
/// past the bottom it opens above, if there is more room there.
fn place(anchor: Rectangle, list: Size, window: Size) -> Point {
    let x = if anchor.x + list.width <= window.width {
        anchor.x
    } else {
        (anchor.x + anchor.width - list.width).max(0.0)
    };
    let below = anchor.y + anchor.height + GAP;
    let fits_below = below + list.height <= window.height;
    let more_room_below = window.height - below >= anchor.y - GAP;
    let y = if fits_below || more_room_below {
        below
    } else {
        (anchor.y - GAP - list.height).max(0.0)
    };
    Point::new(x, y)
}

impl<Message> List<'_, '_, Message> {
    fn padding(&self) -> Padding {
        padding(&self.styles.list.padding, Padding::new(4.0))
    }

    /// Item `index`'s highlight and hit area: its row, across the whole
    /// inside of the list rather than just under its label.
    fn row(&self, layout: Layout<'_>, index: usize) -> Option<Rectangle> {
        let panel = layout.bounds();
        let item = layout.children().nth(index)?.bounds();
        let pad = self.padding();
        Some(Rectangle {
            x: panel.x + pad.left,
            width: panel.width - pad.left - pad.right,
            ..item
        })
    }

    /// The item under the cursor, if any.
    fn item_at(&self, layout: Layout<'_>, cursor: mouse::Cursor) -> Option<usize> {
        (0..self.items.len()).find(|&i| self.row(layout, i).is_some_and(|r| cursor.is_over(r)))
    }

    fn publish(&self, intent: Intent, shell: &mut Shell<'_, Message>) {
        shell.publish((self.on_intent)(intent));
    }
}

impl<Message> overlay::Overlay<Message, Theme, Renderer> for List<'_, '_, Message> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        let pad = self.padding();
        let limits = layout::Limits::new(
            Size::ZERO,
            Size::new(
                (bounds.width - pad.left - pad.right).max(0.0),
                f32::INFINITY,
            ),
        );
        let mut nodes = Vec::with_capacity(self.items.len());
        let mut y = pad.top;
        let mut width: f32 = 0.0;
        for (i, (item, tree)) in self.items.iter_mut().zip(self.trees.iter_mut()).enumerate() {
            if i > 0 && self.model.items.get(i).is_some_and(|item| item.separated) {
                y += SEPARATOR_HEIGHT;
            }
            let node = item
                .as_widget_mut()
                .layout(tree, renderer, &limits)
                .move_to(Point::new(pad.left, y));
            y += node.size().height;
            width = width.max(node.size().width);
            nodes.push(node);
        }
        let size = Size::new(
            (width + pad.left + pad.right).max(self.min_width),
            y + pad.bottom,
        );
        layout::Node::with_children(size, nodes).move_to(place(self.anchor, size, bounds))
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
        _clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        match event {
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if let Some(i) = self.item_at(layout, cursor)
                    && self.model.is_available(i)
                    && self.model.highlighted != Some(i)
                {
                    self.publish(Intent::Highlight(i), shell);
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(_)) => {
                if !cursor.is_over(layout.bounds()) {
                    self.publish(Intent::Close, shell);
                } else if let Some(i) = self.item_at(layout, cursor)
                    && self.model.is_available(i)
                {
                    self.publish(Intent::Activate(i), shell);
                }
                shell.capture_event();
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                if let Some(intent) = durable_ice_iced::key(key).and_then(|k| self.model.on_key(k))
                {
                    self.publish(intent, shell);
                    shell.capture_event();
                }
            }
            _ => {}
        }
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &Renderer,
    ) -> mouse::Interaction {
        match self.item_at(layout, cursor) {
            Some(i) if self.model.is_available(i) => mouse::Interaction::Pointer,
            _ if cursor.is_over(layout.bounds()) => mouse::Interaction::Idle,
            _ => mouse::Interaction::None,
        }
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        use iced::advanced::Renderer as _;

        let panel = layout.bounds();
        let (fill, outline) = self.styles.panel(theme);
        renderer.fill_quad(
            renderer::Quad {
                bounds: panel,
                border: outline,
                ..renderer::Quad::default()
            },
            fill,
        );

        let rule = self.styles.separator(theme);
        for (i, ((item, tree), item_layout)) in self
            .items
            .iter()
            .zip(self.trees.iter())
            .zip(layout.children())
            .enumerate()
        {
            let Some(row) = self.row(layout, i) else {
                continue;
            };
            if i > 0 && self.model.items.get(i).is_some_and(|item| item.separated) {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: Rectangle {
                            y: row.y - (SEPARATOR_HEIGHT / 2.0).ceil(),
                            height: 1.0,
                            ..row
                        },
                        ..renderer::Quad::default()
                    },
                    rule,
                );
            }

            let look = Look::of(self.model, i);
            let (fill, ink) = self.styles.item_colors(theme, look);
            if let Some(fill) = fill {
                renderer.fill_quad(
                    renderer::Quad {
                        bounds: row,
                        border: border(self.styles.item(look), Border::default()),
                        ..renderer::Quad::default()
                    },
                    fill,
                );
            }
            item.as_widget().draw(
                tree,
                renderer,
                theme,
                &renderer::Style { text_color: ink },
                item_layout,
                cursor,
                &panel,
            );
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use durable_ice_component_menu::MenuItem;
    use durable_ice_style::Stylesheet;

    fn sheet(src: &str) -> Sheet {
        Sheet::new(Stylesheet::from_trongo(src).unwrap())
    }

    fn named(name: &str) -> Color {
        color(durable_ice_style::Color::parse(name).unwrap())
    }

    fn trigger(sheet: &Sheet, model: &Menu, status: iced_button::Status) -> iced_button::Style {
        let d = menu::<()>(sheet, model).on_intent(|_| ()).resolve_trigger();
        trigger_style(&d[slot(status)], &Theme::Dark, status)
    }

    #[test]
    fn the_trigger_resolves_each_status_and_focus_while_open() {
        let s = sheet(r#"{:menu {:uno [:bg-black (hover :bg-white) (focus :text-red-500)]}}"#);
        let mut model = Menu::new("File", ["a"]);
        let closed = trigger(&s, &model, iced_button::Status::Active);
        assert_eq!(closed.background, Some(Background::Color(Color::BLACK)));
        assert_ne!(closed.text_color, named("red-500"));
        let hovered = trigger(&s, &model, iced_button::Status::Hovered);
        assert_eq!(hovered.background, Some(Background::Color(Color::WHITE)));
        model.open = true;
        assert_eq!(
            trigger(&s, &model, iced_button::Status::Active).text_color,
            named("red-500")
        );
    }

    #[test]
    fn an_inert_trigger_is_disabled_in_every_status() {
        let s = sheet(r#"{:menu {:uno [:bg-black (disabled :bg-white)]}}"#);
        let model = Menu::new("File", ["a"]);
        for d in menu::<()>(&s, &model).resolve_trigger() {
            assert_eq!(d.background, Some(durable_ice_style::Color::WHITE));
        }
        let off = model.disabled(true);
        for d in menu::<()>(&s, &off).on_intent(|_| ()).resolve_trigger() {
            assert_eq!(d.background, Some(durable_ice_style::Color::WHITE));
        }
    }

    #[test]
    fn items_take_their_look_from_the_model() {
        let mut model = Menu::new(
            "File",
            [
                MenuItem::new("a"),
                MenuItem::new("b").disabled(true),
                "c".into(),
            ],
        );
        model.open = true;
        model.highlighted = Some(2);
        assert_eq!(Look::of(&model, 0), Look::Idle);
        assert_eq!(Look::of(&model, 1), Look::Disabled);
        assert_eq!(Look::of(&model, 2), Look::Highlighted);
        model.highlighted = Some(1);
        assert_eq!(Look::of(&model, 1), Look::Disabled, "disabled wins");
    }

    #[test]
    fn the_list_is_styled_from_its_rules() {
        let s = sheet(
            r#"{:menu-list {:uno [:bg-black :border :border-white]}
               :menu-item {:uno [:text-white (hover :bg-white :text-black) (disabled :op-50)]}
               :menu-separator {:uno [:bg-red-500]}}"#,
        );
        let model = Menu::new("File", ["a"]);
        let styles = menu::<()>(&s, &model).resolve_list();
        let (fill, outline) = styles.panel(&Theme::Dark);
        assert_eq!(fill, Background::Color(Color::BLACK));
        assert_eq!((outline.color, outline.width), (Color::WHITE, 1.0));
        assert_eq!(
            styles.item_colors(&Theme::Dark, Look::Idle),
            (None, Color::WHITE)
        );
        assert_eq!(
            styles.item_colors(&Theme::Dark, Look::Highlighted),
            (Some(Background::Color(Color::WHITE)), Color::BLACK)
        );
        assert_eq!(
            styles.item_colors(&Theme::Dark, Look::Disabled).1,
            Color::WHITE.scale_alpha(0.5)
        );
        assert_eq!(styles.separator(&Theme::Dark), named("red-500"));
    }

    #[test]
    fn an_unstyled_list_falls_back_to_iceds_menu() {
        let model = Menu::new("File", ["a"]);
        let styles = menu::<()>(&Sheet::default(), &model).resolve_list();
        let theirs = iced_menu::default(&Theme::Dark);
        assert_eq!(styles.panel(&Theme::Dark).0, theirs.background);
        assert_eq!(
            styles.item_colors(&Theme::Dark, Look::Highlighted),
            (Some(theirs.selected_background), theirs.selected_text_color)
        );
        assert_eq!(
            styles.item_colors(&Theme::Dark, Look::Disabled),
            (None, theirs.text_color.scale_alpha(0.5))
        );
        assert_eq!(styles.separator(&Theme::Dark), theirs.border.color);
    }

    #[test]
    fn variants_layer_over_every_part() {
        let s = sheet(
            r#"{:menu {:uno [:text-white]} :menu/bar {:uno [:bg-red-600]}
               :menu-list/bar {:uno [:bg-red-600]}}"#,
        );
        let model = Menu::new("File", ["a"]);
        let view = menu::<()>(&s, &model).variant("bar");
        let d = &view.resolve_trigger()[0];
        assert!(d.text_color.is_some() && d.background.is_some());
        assert!(view.resolve_list().list.background.is_some());
    }

    #[test]
    fn the_list_opens_below_and_left_aligned() {
        let anchor = Rectangle::new(Point::new(20.0, 10.0), Size::new(40.0, 30.0));
        let at = place(anchor, Size::new(100.0, 80.0), Size::new(800.0, 600.0));
        assert_eq!(at, Point::new(20.0, 10.0 + 30.0 + GAP));
    }

    #[test]
    fn near_the_right_edge_the_list_aligns_right_edges() {
        let anchor = Rectangle::new(Point::new(760.0, 10.0), Size::new(40.0, 30.0));
        let at = place(anchor, Size::new(100.0, 80.0), Size::new(800.0, 600.0));
        assert_eq!(at.x, 700.0);
        let too_wide = place(anchor, Size::new(900.0, 80.0), Size::new(800.0, 600.0));
        assert_eq!(too_wide.x, 0.0);
    }

    #[test]
    fn near_the_bottom_the_list_opens_above() {
        let anchor = Rectangle::new(Point::new(20.0, 550.0), Size::new(40.0, 30.0));
        let at = place(anchor, Size::new(100.0, 80.0), Size::new(800.0, 600.0));
        assert_eq!(at.y, 550.0 - GAP - 80.0);
        // With more room below than above, it stays below and runs off.
        let tall = place(
            Rectangle::new(Point::new(20.0, 100.0), Size::new(40.0, 30.0)),
            Size::new(100.0, 900.0),
            Size::new(800.0, 600.0),
        );
        assert_eq!(tall.y, 130.0 + GAP);
    }

    #[test]
    fn min_width_ignores_nonsense() {
        let model = Menu::default();
        let s = Sheet::default();
        assert_eq!(menu::<()>(&s, &model).min_width(-1.0).min_width, 0.0);
        assert_eq!(menu::<()>(&s, &model).min_width(f32::NAN).min_width, 0.0);
        assert_eq!(menu::<()>(&s, &model).min_width(120.0).min_width, 120.0);
    }

    #[test]
    fn every_view_builds() {
        let s = Sheet::default();
        let mut live = Menu::new("File", ["a", "b"]);
        let _: Element<'_, Intent> = menu(&s, &live).on_intent(|i| i).into();
        live.open = true;
        let _: Element<'_, Intent> = menu(&s, &live).on_intent(|i| i).into();
        let _: Element<'_, Intent> = menu(&s, &live).into();
    }

    #[test]
    fn every_status_has_its_own_slot() {
        for (i, entry) in STATUSES.iter().enumerate() {
            assert_eq!(slot(entry.0), i);
        }
    }
}
