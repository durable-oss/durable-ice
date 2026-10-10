//! Draws a [`durable_ice_component_dock::Dock`] with iced: tab groups
//! split across the area, floating panels over it, and the drop preview
//! while a tab is dragged.
//!
//! The view is built from iced's own widgets (`stack`, `pin`, `button`,
//! `mouse_area`, `container`) inside a thin wrapper that reports where
//! the pointer is. Every gesture goes to the model: pressing a tab sends
//! [`Intent::PressTab`], grabbing a panel or a divider
//! [`Intent::GrabPanel`] or [`Intent::GrabDivider`], and from then on,
//! while [`Dock::is_tracking`], the wrapper sends
//! [`Intent::PointerMoved`] and [`Intent::PointerReleased`] wherever the
//! pointer goes. The model tells clicks from drags, finds drop targets
//! and moves panels; the view only redraws what it says. Escape during a
//! gesture sends [`Intent::CancelDrag`].
//!
//! # Styles
//!
//! | rule          | draws                                              |
//! | ------------- | -------------------------------------------------- |
//! | `dock`        | each tab strip's background                        |
//! | `dock-tab`    | each tab: `hover`, `active` (pressed), `selected` (shown) |
//! | `dock-group`  | each group's body, around the pane                 |
//! | `dock-float`  | a floating panel's frame                           |
//! | `dock-target` | the drop preview                                   |
//! | `split-pane`  | dividers: `active` while dragged                   |
//!
//! # Keyboard
//!
//! iced buttons take no keyboard focus, so tab strips do not either. As
//! with tabs, the app decides which group has the keyboard and feeds it
//! keys with [`Dock::on_key`].
//!
//! # Examples
//!
//! ```no_run
//! use durable_ice_component_dock::{Dock, Intent, Tree};
//! use durable_ice_component_dock_adapter_iced::dock;
//! use durable_ice_iced::Sheet;
//! use iced::widget::text;
//!
//! #[derive(Debug, Clone)]
//! enum Message { Dock(Intent) }
//!
//! fn view<'a>(sheet: &'a Sheet, model: &'a Dock) -> iced::Element<'a, Message> {
//!     dock(sheet, model, |pane| text(format!("This is {pane}.")).into())
//!         .on_intent(Message::Dock)
//!         .into()
//! }
//! ```

#![forbid(unsafe_code)]

use std::rc::Rc;

use durable_ice_component_dock::{
    Dock, DockLayout, FLOAT, GROUP, Grip, Id, Intent, PaneId, Rect, TAB, TARGET,
};
use durable_ice_core::{Component, Orientation};
use durable_ice_iced::{Sheet, background, border, container_style, padding, text_color};
use durable_ice_style::{Declarations, State};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, mouse, overlay, renderer};
use iced::widget::{
    button, column, container, mouse_area, pin, responsive, row, space, stack, text,
};
use iced::{
    Background, Border, Color, Element, Event, Length, Padding, Point, Rectangle, Renderer, Size,
    Theme, Vector, keyboard,
};

/// The style name of a tab strip's background.
pub const STRIP: &str = Dock::NAME;
/// The style name of a divider.
pub const DIVIDER: &str = "split-pane";

/// Builds a pane's content.
type PaneFn<'a, Message> = Box<dyn Fn(&PaneId) -> Element<'a, Message> + 'a>;

/// A dock view. Build one with [`dock`].
pub struct DockView<'a, Message> {
    sheet: &'a Sheet,
    model: &'a Dock,
    pane: PaneFn<'a, Message>,
    title: Box<dyn Fn(&PaneId) -> String + 'a>,
    on_intent: Option<Rc<dyn Fn(Intent) -> Message + 'a>>,
    closable: bool,
    tab_height: f32,
}

/// A view of `model`, drawing each pane with `pane`.
///
/// Only the shown pane of each group is built. Its state is the app's,
/// as everything in iced is, so nothing is lost when a pane moves.
///
/// # Examples
///
/// ```
/// use durable_ice_component_dock::{Dock, Intent, Tree};
/// use durable_ice_component_dock_adapter_iced::dock;
/// use durable_ice_iced::Sheet;
/// use iced::widget::text;
/// # #[derive(Clone)] enum Message { Dock(Intent) }
/// let sheet = Sheet::default();
/// let model = Dock::new(Tree::group(["notes", "log"]));
/// let view: iced::Element<'_, Message> = dock(&sheet, &model, |p| text(p.to_string()).into())
///     .title(|p| p.as_str().to_uppercase())
///     .closable(true)
///     .tab_height(28.0)
///     .on_intent(Message::Dock)
///     .into();
/// ```
#[must_use]
pub fn dock<'a, Message>(
    sheet: &'a Sheet,
    model: &'a Dock,
    pane: impl Fn(&PaneId) -> Element<'a, Message> + 'a,
) -> DockView<'a, Message> {
    DockView {
        sheet,
        model,
        pane: Box::new(pane),
        title: Box::new(|p| p.to_string()),
        on_intent: None,
        closable: false,
        tab_height: 32.0,
    }
}

impl<'a, Message: Clone + 'a> DockView<'a, Message> {
    /// Sets each tab's label. The pane's name by default.
    #[must_use]
    pub fn title(mut self, title: impl Fn(&PaneId) -> String + 'a) -> Self {
        self.title = Box::new(title);
        self
    }

    /// Gives each tab a close button sending [`Intent::Close`].
    #[must_use]
    pub fn closable(mut self, closable: bool) -> Self {
        self.closable = closable;
        self
    }

    /// Sets the height of tab strips, in pixels. A height that is not a
    /// finite, non-negative number is ignored.
    #[must_use]
    pub fn tab_height(mut self, height: f32) -> Self {
        if height.is_finite() && height >= 0.0 {
            self.tab_height = height;
        }
        self
    }

    /// Turns what the user did into a message. Without it the dock is
    /// drawn but does not respond.
    #[must_use]
    pub fn on_intent(mut self, f: impl Fn(Intent) -> Message + 'a) -> Self {
        self.on_intent = Some(Rc::new(f));
        self
    }

    fn message(&self, intent: Intent) -> Option<Message> {
        self.on_intent.as_ref().map(|f| f(intent))
    }

    /// The whole dock for an area of `size`.
    fn build(&self, size: Size) -> Element<'a, Message> {
        let area = Rect::new(0.0, 0.0, size.width, size.height);
        let layout = self.model.layout(area);
        let mut layers: Vec<Element<'a, Message>> = Vec::new();

        for (id, r) in &layout.groups {
            layers.push(place(self.group(*id, *r), *r));
        }
        for d in &layout.dividers {
            layers.push(place(self.divider(d.split, d.orientation, d.rect), d.rect));
        }
        for (id, r) in &layout.floating {
            layers.push(place(self.panel(*id, *r), *r));
        }
        if let Some(r) = preview(self.model, &layout) {
            let d = self.sheet.resolve(TARGET, None, &[State::Idle]);
            let shade = container(space())
                .width(r.width)
                .height(r.height)
                .style(move |_| container_style(&d));
            layers.push(place(shade.into(), r));
        }

        let content = stack(layers).width(Length::Fill).height(Length::Fill);
        let tracker = Tracker {
            content: content.into(),
            tracking: self.model.is_tracking(),
            dragging: self.model.drag.is_some(),
            area,
            on_intent: self.on_intent.clone(),
        };
        tracker.into()
    }

    fn group(&self, id: Id, r: Rect) -> Element<'a, Message> {
        let Some(g) = self.model.group(id) else {
            return space().into();
        };
        let strip_style = self.sheet.resolve(STRIP, None, &[State::Idle]);
        let mut tabs = row![].height(self.tab_height);
        for (i, pane) in g.panes.iter().enumerate() {
            tabs = tabs.push(self.tab(pane, i == g.active));
        }
        let floating = self.model.floating.iter().any(|f| f.group.id == id);
        let filler: Element<'a, Message> = match (
            floating,
            self.message(Intent::GrabPanel {
                group: id,
                grip: Grip::Move,
            }),
        ) {
            (true, Some(grab)) => mouse_area(space().width(Length::Fill).height(Length::Fill))
                .on_press(grab)
                .interaction(mouse::Interaction::Grab)
                .into(),
            _ => space().width(Length::Fill).into(),
        };
        let strip = container(tabs.push(filler))
            .width(Length::Fill)
            .height(self.tab_height)
            .style(move |_| container_style(&strip_style));

        let body_style = self.sheet.resolve(GROUP, None, &[State::Idle]);
        let pad = padding(&body_style.padding, Padding::ZERO);
        let content = g
            .active_pane()
            .map_or_else(|| space().into(), |p| (self.pane)(p));
        let body = container(content)
            .width(Length::Fill)
            .height(Length::Fill)
            .padding(pad)
            .style(move |_| container_style(&body_style));

        column![strip, body].width(r.width).height(r.height).into()
    }

    fn tab(&self, pane: &PaneId, shown: bool) -> Element<'a, Message> {
        let sheet = self.sheet;
        let mut label = row![text((self.title)(pane))]
            .spacing(6)
            .align_y(iced::alignment::Vertical::Center);
        if self.closable
            && let Some(close) = self.message(Intent::Close(pane.clone()))
        {
            label = label.push(
                button(text("×"))
                    .padding(0)
                    .style(move |_, status| tab_style(sheet, status, shown, true))
                    .on_press(close),
            );
        }
        let at_rest = sheet.resolve(TAB, None, &[State::Idle]);
        let pad = padding(&at_rest.padding, Padding::from([0.0, 12.0]));
        let inner = container(label)
            .padding(pad)
            .height(Length::Fill)
            .align_y(iced::alignment::Vertical::Center);
        let inner: Element<'a, Message> = match self.message(Intent::PressTab(pane.clone())) {
            Some(press) => mouse_area(inner).on_press(press).into(),
            None => inner.into(),
        };
        // The button draws the tab's states; the mouse area inside it
        // takes the press first, so the model hears of it on the way
        // down, not on release, and can turn it into a drag.
        button(inner)
            .padding(0)
            .height(Length::Fill)
            .style(move |_, status| tab_style(sheet, status, shown, false))
            .on_press_maybe(self.message(Intent::Activate(pane.clone())))
            .into()
    }

    fn panel(&self, id: Id, r: Rect) -> Element<'a, Message> {
        let frame = self.sheet.resolve(FLOAT, None, &[State::Idle]);
        let grip_color = frame.border_color.map(durable_ice_iced::color);
        let mut layers: Vec<Element<'a, Message>> = vec![self.group(id, r)];
        if let Some(grab) = self.message(Intent::GrabPanel {
            group: id,
            grip: Grip::Resize,
        }) {
            const HANDLE: f32 = 14.0;
            let handle = mouse_area(
                container(text("◢").size(10.0).color_maybe(grip_color))
                    .width(HANDLE)
                    .height(HANDLE),
            )
            .on_press(grab)
            .interaction(mouse::Interaction::ResizingDiagonallyDown);
            layers.push(
                pin(handle)
                    .x((r.width - HANDLE).max(0.0))
                    .y((r.height - HANDLE).max(0.0))
                    .into(),
            );
        }
        let framed = container(stack(layers))
            .width(r.width)
            .height(r.height)
            .clip(true)
            .style(move |_| container_style(&frame));
        match self.message(Intent::Raise(id)) {
            Some(raise) => mouse_area(framed).on_press(raise).into(),
            None => framed.into(),
        }
    }

    fn divider(&self, split: Id, orientation: Orientation, r: Rect) -> Element<'a, Message> {
        let dragging =
            self.model.pointer == Some(durable_ice_component_dock::Pointer::Divider(split));
        let states: &[State] = if dragging {
            &[State::Hovered, State::Pressed]
        } else {
            &[State::Idle]
        };
        let d = self.sheet.resolve(DIVIDER, None, states);
        let bar = container(space())
            .width(r.width)
            .height(r.height)
            .style(move |theme: &Theme| divider_style(&d, theme));
        let interaction = match orientation {
            Orientation::Horizontal => mouse::Interaction::ResizingHorizontally,
            Orientation::Vertical => mouse::Interaction::ResizingVertically,
        };
        match self.message(Intent::GrabDivider(split)) {
            Some(grab) => mouse_area(bar)
                .on_press(grab)
                .interaction(interaction)
                .into(),
            None => bar.into(),
        }
    }
}

impl<'a, Message: Clone + 'a> From<DockView<'a, Message>> for Element<'a, Message> {
    fn from(view: DockView<'a, Message>) -> Self {
        responsive(move |size| view.build(size)).into()
    }
}

/// `content` pinned at `r`'s top-left corner.
fn place<'a, Message: 'a>(content: Element<'a, Message>, r: Rect) -> Element<'a, Message> {
    pin(content).x(r.x).y(r.y).into()
}

/// Where the drop preview goes, if a tab is dragged over a target.
fn preview(model: &Dock, layout: &DockLayout) -> Option<Rect> {
    let target = model.drag.as_ref()?.over?;
    model.drop_preview(layout, target)
}

/// The stylesheet states a tab is drawn in, from its button's status.
fn tab_states(status: button::Status, shown: bool) -> Vec<State> {
    let mut states = match status {
        button::Status::Active => vec![],
        button::Status::Hovered => vec![State::Hovered],
        button::Status::Pressed => vec![State::Hovered, State::Pressed],
        button::Status::Disabled => vec![State::Disabled],
    };
    if shown {
        states.push(State::Checked);
    }
    if states.is_empty() {
        states.push(State::Idle);
    }
    states
}

/// A tab's look, or its close button's: the button takes only the text
/// color, so it sits on the tab's own background.
fn tab_style(sheet: &Sheet, status: button::Status, shown: bool, close: bool) -> button::Style {
    let d = sheet.resolve(TAB, None, &tab_states(status, shown));
    let text = text_color(&d, Some(Color::WHITE)).unwrap_or(Color::WHITE);
    if close {
        return button::Style {
            text_color: text,
            ..button::Style::default()
        };
    }
    button::Style {
        background: background(&d, None),
        text_color: text,
        border: border(&d, Border::default()),
        ..button::Style::default()
    }
}

/// A divider's fill: the stylesheet's, or the theme's.
fn divider_style(d: &Declarations, theme: &Theme) -> container::Style {
    let fallback = Background::Color(theme.extended_palette().background.strong.color);
    container::Style {
        background: background(d, Some(fallback)),
        border: border(d, Border::default()),
        ..container::Style::default()
    }
}

/// The intent an event means to the tracker: the pointer's position goes
/// to the model on every press (so a gesture the press starts knows where
/// it began), and on every move and release while a gesture is under
/// way. Escape cancels a gesture.
///
/// `at` is the pointer relative to the dock's top-left corner, if known.
fn pointer_intent(
    event: &Event,
    at: Option<Point>,
    over: bool,
    tracking: bool,
    area: Rect,
) -> Option<Intent> {
    match event {
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) if over => {
            let at = at?;
            Some(Intent::PointerMoved {
                x: at.x,
                y: at.y,
                area,
            })
        }
        Event::Mouse(mouse::Event::CursorMoved { .. }) if tracking => {
            let at = at?;
            Some(Intent::PointerMoved {
                x: at.x,
                y: at.y,
                area,
            })
        }
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) if tracking => {
            let at = at.unwrap_or(Point::new(f32::NAN, f32::NAN));
            Some(Intent::PointerReleased {
                x: at.x,
                y: at.y,
                area,
            })
        }
        Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Escape),
            ..
        }) if tracking => Some(Intent::CancelDrag),
        _ => None,
    }
}

/// Wraps the dock's widgets and reports the pointer to the model.
struct Tracker<'a, Message> {
    content: Element<'a, Message>,
    tracking: bool,
    dragging: bool,
    area: Rect,
    on_intent: Option<Rc<dyn Fn(Intent) -> Message + 'a>>,
}

impl<Message> Widget<Message, Theme, Renderer> for Tracker<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::stateless()
    }

    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.content)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.content));
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let child = self
            .content
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits);
        layout::Node::with_children(child.size(), vec![child])
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        if let Some(child) = layout.children().next() {
            self.content
                .as_widget_mut()
                .operate(&mut tree.children[0], child, renderer, operation);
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
        if let Some(child) = layout.children().next() {
            self.content.as_widget_mut().update(
                &mut tree.children[0],
                event,
                child,
                cursor,
                renderer,
                clipboard,
                shell,
                viewport,
            );
        }
        let Some(on_intent) = &self.on_intent else {
            return;
        };
        let bounds = layout.bounds();
        // `position` keeps reporting outside the widget, so a drag that
        // leaves the dock still ends.
        let at = cursor
            .position()
            .map(|p| p - Vector::new(bounds.x, bounds.y));
        if let Some(intent) =
            pointer_intent(event, at, cursor.is_over(bounds), self.tracking, self.area)
        {
            shell.publish(on_intent(intent));
            if self.tracking {
                shell.request_redraw();
            }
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
        if self.dragging {
            return mouse::Interaction::Grabbing;
        }
        layout
            .children()
            .next()
            .map_or_else(mouse::Interaction::default, |child| {
                self.content.as_widget().mouse_interaction(
                    &tree.children[0],
                    child,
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
        if let Some(child) = layout.children().next() {
            self.content.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                child,
                cursor,
                viewport,
            );
        }
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let child = layout.children().next()?;
        self.content.as_widget_mut().overlay(
            &mut tree.children[0],
            child,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message: 'a> From<Tracker<'a, Message>> for Element<'a, Message> {
    fn from(tracker: Tracker<'a, Message>) -> Self {
        Element::new(tracker)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use durable_ice_component_dock::{Side, Target, Tree as DockTree};
    use durable_ice_style::Stylesheet;

    const AREA: Rect = Rect::new(0.0, 0.0, 800.0, 600.0);

    fn press() -> Event {
        Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
    }

    fn moved() -> Event {
        Event::Mouse(mouse::Event::CursorMoved {
            position: Point::ORIGIN,
        })
    }

    fn release() -> Event {
        Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
    }

    #[test]
    fn presses_always_report_where_they_were() {
        let at = Some(Point::new(10.0, 20.0));
        assert_eq!(
            pointer_intent(&press(), at, true, false, AREA),
            Some(Intent::PointerMoved {
                x: 10.0,
                y: 20.0,
                area: AREA
            })
        );
        assert_eq!(
            pointer_intent(&press(), at, false, false, AREA),
            None,
            "outside the dock"
        );
    }

    #[test]
    fn moves_and_releases_report_only_during_a_gesture() {
        let at = Some(Point::new(-5.0, 900.0));
        assert_eq!(pointer_intent(&moved(), at, false, false, AREA), None);
        assert_eq!(
            pointer_intent(&moved(), at, false, true, AREA),
            Some(Intent::PointerMoved {
                x: -5.0,
                y: 900.0,
                area: AREA
            }),
            "outside the dock, still tracked"
        );
        assert_eq!(pointer_intent(&release(), at, false, false, AREA), None);
        assert!(matches!(
            pointer_intent(&release(), None, false, true, AREA),
            Some(Intent::PointerReleased { x, .. }) if x.is_nan()
        ));
    }

    #[test]
    fn escape_cancels_only_a_gesture() {
        let esc = Event::Keyboard(keyboard::Event::KeyPressed {
            key: keyboard::Key::Named(keyboard::key::Named::Escape),
            modified_key: keyboard::Key::Named(keyboard::key::Named::Escape),
            physical_key: keyboard::key::Physical::Unidentified(
                keyboard::key::NativeCode::Unidentified,
            ),
            location: keyboard::Location::Standard,
            modifiers: keyboard::Modifiers::default(),
            text: None,
            repeat: false,
        });
        assert_eq!(pointer_intent(&esc, None, false, false, AREA), None);
        assert_eq!(
            pointer_intent(&esc, None, false, true, AREA),
            Some(Intent::CancelDrag)
        );
    }

    #[test]
    fn a_press_drag_and_release_through_the_tracker_rules_docks_a_pane() {
        // What the tracker sends for a press on a tab, two moves and a
        // release, applied to the model in order.
        let mut model = Dock::new(DockTree::group(["a", "b"]));
        model.apply(Intent::PressTab("b".into()));
        for (event, x, y) in [
            (press(), 100.0, 10.0),
            (moved(), 120.0, 10.0),
            (moved(), 790.0, 300.0),
        ] {
            let intent = pointer_intent(
                &event,
                Some(Point::new(x, y)),
                true,
                model.is_tracking(),
                AREA,
            )
            .unwrap();
            model.apply(intent);
        }
        assert_eq!(
            model.drag.as_ref().unwrap().over,
            Some(Target::Edge(Side::Right))
        );
        let intent =
            pointer_intent(&release(), Some(Point::new(790.0, 300.0)), true, true, AREA).unwrap();
        model.apply(intent);
        assert_eq!(model.groups().count(), 2);
        assert!(!model.is_tracking());
    }

    #[test]
    fn tabs_are_drawn_selected_when_shown() {
        let sheet = Sheet::new(
            Stylesheet::from_trongo(r#"{:dock-tab {:uno [:bg-stone-900 (hover :bg-stone-800) (selected :bg-amber-400)]}}"#)
                .unwrap(),
        );
        let bg = |status, shown| tab_style(&sheet, status, shown, false).background;
        let named = |n: &str| {
            Some(Background::Color(durable_ice_iced::color(
                durable_ice_style::Color::parse(n).unwrap(),
            )))
        };
        assert_eq!(bg(button::Status::Active, false), named("stone-900"));
        assert_eq!(bg(button::Status::Hovered, false), named("stone-800"));
        assert_eq!(bg(button::Status::Hovered, true), named("amber-400"));
        assert_eq!(
            tab_style(&sheet, button::Status::Active, true, true).background,
            None
        );
    }

    #[test]
    fn the_view_builds_for_every_part() {
        #[derive(Debug, Clone)]
        struct Msg;
        let sheet = Sheet::default();
        let mut model = Dock::new(DockTree::split(
            Orientation::Horizontal,
            0.3,
            DockTree::group(["a"]),
            DockTree::group(["b", "c"]),
        ))
        .with_floating(["d"], Rect::new(10.0, 10.0, 200.0, 100.0));
        model.apply(Intent::BeginDrag("c".into()));
        let b = model.find(&"b".into()).unwrap().group;
        model.apply(Intent::DragOver(Some(Target::Group {
            group: b,
            side: Side::Bottom,
        })));
        let view = dock(&sheet, &model, |p| text(p.to_string()).into())
            .closable(true)
            .on_intent(|_| Msg);
        assert!(preview(&model, &model.layout(AREA)).is_some());
        let _built: Element<'_, Msg> = view.build(Size::new(AREA.width, AREA.height));
    }
}
