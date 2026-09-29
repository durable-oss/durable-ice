//! Draws a [`durable_ice_component_split_pane::SplitPane`] as an iced
//! widget: two panes and the divider between them.
//!
//! The widget lays the panes out from the model with
//! [`SplitPane::first_size`], so the minimums hold however the window is
//! resized, and reports what the user does to the divider as intents.
//! It never moves the divider itself: until the app applies the intent,
//! the panes stay where they are.
//!
//! # How declarations map onto the divider
//!
//! The `split-pane` rule styles the divider alone. `background` fills it,
//! and `border`, `border-width` and `radius` outline it. The panes are
//! drawn by whatever the app puts in them. Unset, the divider takes its
//! colors from the iced theme.
//!
//! | widget state                  | states              |
//! | ----------------------------- | ------------------- |
//! | at rest                       | idle                |
//! | pointer over the divider      | `hover`             |
//! | divider dragged               | `hover`, `active`   |
//! | divider clicked, keys go to it | `focus`            |
//! | disabled, or no handler       | `disabled`          |
//!
//! A dragged divider is pressed, and so also gets its hover block, as a
//! dragged slider does. It has focus too, but is not drawn `focus` until
//! the drag ends: the `focus` block would cover the `active` one.
//!
//! # Pointer and keyboard
//!
//! Pressing the divider starts a drag and gives the divider focus. While
//! it has focus, the arrow keys along the split move it, Home and End
//! push it to the minimums, and Escape cancels a drag or, with no drag,
//! gives focus up. Pressing anywhere else gives focus up too.
//!
//! The focus is the widget's own: iced's focus chain is for widgets that
//! implement `Focusable` with an `Id`, so Tab does not reach the divider.
//!
//! # Examples
//!
//! ```no_run
//! use durable_ice_component_split_pane::{Intent, SplitPane};
//! use durable_ice_component_split_pane_adapter_iced::split_pane;
//! use durable_ice_iced::Sheet;
//! use iced::widget::text;
//!
//! #[derive(Debug, Clone)]
//! enum Message { Sidebar(Intent) }
//!
//! fn view<'a>(sheet: &'a Sheet, sidebar: &'a SplitPane) -> iced::Element<'a, Message> {
//!     split_pane(sheet, sidebar, text("files"), text("editor"))
//!         .on_intent(Message::Sidebar)
//!         .into()
//! }
//! ```

#![forbid(unsafe_code)]

use durable_ice_component_split_pane::{Intent, SplitPane};
use durable_ice_core::{Component, Key, Orientation};
use durable_ice_iced::{Sheet, background, border};
use durable_ice_style::{Declarations, State};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Clipboard, Shell, Widget, mouse, overlay, renderer};
use iced::keyboard;
use iced::{
    Background, Border, Color, Element, Event, Length, Point, Rectangle, Renderer, Size, Theme,
    Vector,
};

/// The divider's thickness unless [`SplitPaneView::divider`] says
/// otherwise, in pixels.
const DIVIDER: f32 = 6.0;

/// A split pane view, styled by the `split-pane` rule and, optionally,
/// one `split-pane/VARIANT` rule. Build one with [`split_pane`].
pub struct SplitPaneView<'a, Message> {
    sheet: &'a Sheet,
    model: &'a SplitPane,
    panes: [Element<'a, Message>; 2],
    variant: Option<String>,
    width: Length,
    height: Length,
    divider: f32,
    on_intent: Option<Box<dyn Fn(Intent) -> Message + 'a>>,
}

/// A view of `model`, with `first` left of or above the divider and
/// `second` right of or below it.
///
/// # Examples
///
/// ```
/// use durable_ice_component_split_pane::{Intent, SplitPane};
/// use durable_ice_component_split_pane_adapter_iced::split_pane;
/// use durable_ice_iced::Sheet;
/// use iced::widget::text;
/// # #[derive(Clone)] enum Message { Split(Intent) }
/// let sheet = Sheet::default();
/// let split = SplitPane::new().ratio(0.3).min_first(120.0);
/// let view: iced::Element<'_, Message> = split_pane(&sheet, &split, text("a"), text("b"))
///     .variant("sidebar")
///     .divider(4.0)
///     .height(400)
///     .on_intent(Message::Split)
///     .into();
/// ```
#[must_use]
pub fn split_pane<'a, Message>(
    sheet: &'a Sheet,
    model: &'a SplitPane,
    first: impl Into<Element<'a, Message>>,
    second: impl Into<Element<'a, Message>>,
) -> SplitPaneView<'a, Message> {
    SplitPaneView {
        sheet,
        model,
        panes: [first.into(), second.into()],
        variant: None,
        width: Length::Fill,
        height: Length::Fill,
        divider: DIVIDER,
        on_intent: None,
    }
}

impl<'a, Message> SplitPaneView<'a, Message> {
    /// Styles the divider with `split-pane/VARIANT` over `split-pane`.
    #[must_use]
    pub fn variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into());
        self
    }

    /// Sets the width. A split pane fills the width it is given by
    /// default.
    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// Sets the height. A split pane fills the height it is given by
    /// default.
    #[must_use]
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }

    /// Sets the divider's thickness, in pixels; the whole of it can be
    /// grabbed. A thickness that is not a non-negative number is ignored.
    #[must_use]
    pub fn divider(mut self, thickness: f32) -> Self {
        if thickness.is_finite() && thickness >= 0.0 {
            self.divider = thickness;
        }
        self
    }

    /// Turns what the user did into a message. Without it the divider
    /// cannot be moved and is drawn disabled.
    #[must_use]
    pub fn on_intent(mut self, f: impl Fn(Intent) -> Message + 'a) -> Self {
        self.on_intent = Some(Box::new(f));
        self
    }

    /// Whether the divider is drawn inert: disabled, or with nowhere to
    /// send what the user does.
    fn inert(&self) -> bool {
        self.model.disabled || self.on_intent.is_none()
    }

    fn publish(&self, intent: Intent, shell: &mut Shell<'_, Message>) {
        if let Some(on_intent) = &self.on_intent {
            shell.publish(on_intent(intent));
        }
    }
}

/// Where the panes and the divider go, relative to the widget's origin.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Split {
    first: Rectangle,
    divider: Rectangle,
    second: Rectangle,
    /// The length the panes share along the axis.
    extent: f32,
}

/// Splits `size` for `model` with a divider `thickness` thick. A divider
/// thicker than the whole axis takes all of it.
fn split(size: Size, model: &SplitPane, thickness: f32) -> Split {
    let axis = along(model.orientation, size.width, size.height);
    let thickness = thickness.min(axis);
    let extent = (axis - thickness).max(0.0);
    let first = model.first_size(extent);
    let second = extent - first;
    let rect = |at: f32, len: f32| match model.orientation {
        Orientation::Horizontal => Rectangle::new(Point::new(at, 0.0), Size::new(len, size.height)),
        Orientation::Vertical => Rectangle::new(Point::new(0.0, at), Size::new(size.width, len)),
    };
    Split {
        first: rect(0.0, first),
        divider: rect(first, thickness),
        second: rect(first + thickness, second),
        extent,
    }
}

/// `x` or `y`, whichever runs along the split.
fn along(orientation: Orientation, x: f32, y: f32) -> f32 {
    match orientation {
        Orientation::Horizontal => x,
        Orientation::Vertical => y,
    }
}

/// The stylesheet states the divider is drawn in.
///
/// A dragged divider also has focus, but is not drawn `focus`: the
/// `focus` block comes after `active`, and would hide it.
fn states(inert: bool, hovered: bool, dragging: bool, focused: bool) -> Vec<State> {
    if inert {
        return vec![State::Disabled];
    }
    let states: Vec<State> = [
        (hovered || dragging, State::Hovered),
        (dragging, State::Pressed),
        (focused && !dragging, State::Focused),
    ]
    .into_iter()
    .filter_map(|(on, state)| on.then_some(state))
    .collect();
    if states.is_empty() {
        vec![State::Idle]
    } else {
        states
    }
}

/// The divider's color from the theme, for a stylesheet that sets none.
fn fallback(theme: &Theme, states: &[State]) -> Color {
    let palette = theme.extended_palette();
    let has = |s| states.contains(&s);
    if has(State::Disabled) {
        palette.background.weak.color
    } else if has(State::Pressed) {
        palette.primary.strong.color
    } else if has(State::Hovered) {
        palette.primary.base.color
    } else if has(State::Focused) {
        palette.primary.weak.color
    } else {
        palette.background.strong.color
    }
}

/// The divider's fill and outline.
fn style(d: &Declarations, theme: &Theme, states: &[State]) -> (Background, Border) {
    let fill = Background::Color(fallback(theme, states));
    (
        background(d, Some(fill)).unwrap_or(fill),
        border(d, Border::default()),
    )
}

/// What the widget remembers between frames.
#[derive(Debug, Default)]
struct Grip {
    /// Where on the divider it was grabbed, along the axis, while it is
    /// dragged. Kept so the divider does not jump to put its edge under
    /// the pointer.
    grabbed_at: Option<f32>,
    /// Whether keys go to the divider.
    focused: bool,
}

impl<Message> Widget<Message, Theme, Renderer> for SplitPaneView<'_, Message> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Grip>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(Grip::default())
    }

    fn children(&self) -> Vec<Tree> {
        self.panes.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.panes);
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let limits = limits.width(self.width).height(self.height);
        let size = limits.resolve(self.width, self.height, limits.max());
        let parts = split(size, self.model, self.divider);
        let nodes = self
            .panes
            .iter_mut()
            .zip(&mut tree.children)
            .zip([parts.first, parts.second])
            .map(|((pane, state), r)| {
                let exact = r.size();
                pane.as_widget_mut()
                    .layout(state, renderer, &layout::Limits::new(exact, exact))
                    .move_to(r.position())
            })
            .collect();
        layout::Node::with_children(size, nodes)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.container(None, layout.bounds());
        operation.traverse(&mut |operation| {
            self.panes
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
                .for_each(|((pane, state), layout)| {
                    pane.as_widget_mut()
                        .operate(state, layout, renderer, operation);
                });
        });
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
        if self.on_intent.is_some() && self.divider_update(tree, event, layout, cursor, shell) {
            shell.capture_event();
            shell.request_redraw();
            return;
        }
        for ((pane, state), layout) in self
            .panes
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            pane.as_widget_mut().update(
                state, event, layout, cursor, renderer, clipboard, shell, viewport,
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
        let grip = tree.state.downcast_ref::<Grip>();
        let bounds = layout.bounds();
        let divider = split(bounds.size(), self.model, self.divider).divider
            + Vector::new(bounds.x, bounds.y);
        let live = !self.inert() && cursor.is_over(divider);
        if grip.grabbed_at.is_some() || live {
            return match self.model.orientation {
                Orientation::Horizontal => mouse::Interaction::ResizingHorizontally,
                Orientation::Vertical => mouse::Interaction::ResizingVertically,
            };
        }
        self.panes
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((pane, state), layout)| {
                pane.as_widget()
                    .mouse_interaction(state, layout, cursor, viewport, renderer)
            })
            .max()
            .unwrap_or_default()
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
        use iced::advanced::Renderer as _;

        for ((pane, state), layout) in self.panes.iter().zip(&tree.children).zip(layout.children())
        {
            let bounds = layout.bounds();
            let Some(visible) = bounds.intersection(viewport) else {
                continue;
            };
            // A pane whose content will not shrink to fit is cut off at
            // the divider rather than drawn under the other pane.
            renderer.with_layer(visible, |renderer| {
                pane.as_widget()
                    .draw(state, renderer, theme, style, layout, cursor, &visible);
            });
        }

        let grip = tree.state.downcast_ref::<Grip>();
        let bounds = layout.bounds();
        let divider = split(bounds.size(), self.model, self.divider).divider
            + Vector::new(bounds.x, bounds.y);
        let states = states(
            self.inert(),
            cursor.is_over(divider),
            grip.grabbed_at.is_some(),
            grip.focused,
        );
        let d = self
            .sheet
            .resolve(SplitPane::NAME, self.variant.as_deref(), &states);
        let (fill, outline) = self::style(&d, theme, &states);
        renderer.fill_quad(
            renderer::Quad {
                bounds: divider,
                border: outline,
                ..renderer::Quad::default()
            },
            fill,
        );
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        overlay::from_children(
            &mut self.panes,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<Message> SplitPaneView<'_, Message> {
    /// Handles `event` if it is for the divider, returning whether it
    /// was. Everything else goes on to the panes.
    fn divider_update(
        &self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        shell: &mut Shell<'_, Message>,
    ) -> bool {
        let grip = tree.state.downcast_mut::<Grip>();
        let bounds = layout.bounds();
        let parts = split(bounds.size(), self.model, self.divider);
        let divider = parts.divider + Vector::new(bounds.x, bounds.y);
        let orientation = self.model.orientation;
        let disabled = self.model.disabled;

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                match cursor.position_over(divider) {
                    Some(p) if !disabled => {
                        grip.grabbed_at =
                            Some(along(orientation, p.x - divider.x, p.y - divider.y));
                        grip.focused = true;
                        self.publish(Intent::Grab, shell);
                        true
                    }
                    _ => {
                        if grip.focused {
                            grip.focused = false;
                            shell.request_redraw();
                        }
                        false
                    }
                }
            }
            // Read from the whole window, not the widget: a drag keeps
            // following the pointer once it has left the split.
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                let (Some(grabbed_at), Some(p)) = (grip.grabbed_at, cursor.position()) else {
                    return false;
                };
                let first = along(orientation, p.x - bounds.x, p.y - bounds.y) - grabbed_at;
                self.publish(
                    Intent::Resize {
                        first,
                        extent: parts.extent,
                    },
                    shell,
                );
                true
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if grip.grabbed_at.take().is_none() {
                    return false;
                }
                self.publish(Intent::Release, shell);
                true
            }
            Event::Keyboard(keyboard::Event::KeyPressed { key, .. }) => {
                let Some(key) = durable_ice_iced::key(key) else {
                    return false;
                };
                if key == Key::Escape {
                    if grip.grabbed_at.take().is_some() {
                        self.publish(Intent::Cancel, shell);
                        return true;
                    }
                    // Giving focus up is not the Escape's only use, so
                    // the event still goes on.
                    if grip.focused {
                        grip.focused = false;
                        shell.request_redraw();
                    }
                    return false;
                }
                if !grip.focused || disabled {
                    return false;
                }
                let Some(intent) = self.model.on_key(key, parts.extent) else {
                    return false;
                };
                self.publish(intent, shell);
                true
            }
            _ => false,
        }
    }
}

impl<'a, Message: 'a> From<SplitPaneView<'a, Message>> for Element<'a, Message> {
    fn from(view: SplitPaneView<'a, Message>) -> Self {
        Self::new(view)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use durable_ice_style::Stylesheet;
    use iced::widget::text;

    fn sheet(src: &str) -> Sheet {
        Sheet::new(Stylesheet::from_trongo(src).unwrap())
    }

    fn named(name: &str) -> Color {
        durable_ice_iced::color(durable_ice_style::Color::parse(name).unwrap())
    }

    fn fill(sheet: &Sheet, variant: Option<&str>, states: &[State]) -> Background {
        let d = sheet.resolve(SplitPane::NAME, variant, states);
        style(&d, &Theme::Dark, states).0
    }

    #[test]
    fn side_by_side_puts_the_divider_between_columns() {
        let model = SplitPane::new().ratio(0.25);
        let s = split(Size::new(406.0, 100.0), &model, 6.0);
        assert_eq!(s.extent, 400.0);
        assert_eq!(
            s.first,
            Rectangle::new(Point::ORIGIN, Size::new(100.0, 100.0))
        );
        assert_eq!(
            s.divider,
            Rectangle::new(Point::new(100.0, 0.0), Size::new(6.0, 100.0))
        );
        assert_eq!(
            s.second,
            Rectangle::new(Point::new(106.0, 0.0), Size::new(300.0, 100.0))
        );
    }

    #[test]
    fn stacked_puts_the_divider_between_rows() {
        let model = SplitPane::new()
            .orientation(Orientation::Vertical)
            .min_second(150.0);
        let s = split(Size::new(80.0, 204.0), &model, 4.0);
        assert_eq!(s.extent, 200.0);
        assert_eq!(s.first.size(), Size::new(80.0, 50.0));
        assert_eq!(s.divider.y, 50.0);
        assert_eq!(
            s.second,
            Rectangle::new(Point::new(0.0, 54.0), Size::new(80.0, 150.0))
        );
    }

    #[test]
    fn a_divider_thicker_than_the_split_takes_all_of_it() {
        let s = split(Size::new(3.0, 10.0), &SplitPane::new(), 6.0);
        assert_eq!(s.extent, 0.0);
        assert_eq!(s.divider.width, 3.0);
        assert_eq!((s.first.width, s.second.width), (0.0, 0.0));
    }

    #[test]
    fn states_follow_the_widget() {
        assert_eq!(states(false, false, false, false), [State::Idle]);
        assert_eq!(states(false, true, false, false), [State::Hovered]);
        assert_eq!(
            states(false, false, true, true),
            [State::Hovered, State::Pressed]
        );
        assert_eq!(states(false, false, false, true), [State::Focused]);
        assert_eq!(states(true, true, true, true), [State::Disabled]);
    }

    #[test]
    fn declarations_reach_the_divider() {
        let s = sheet(
            r#"{:split-pane {:uno [:bg-black :border-white :border-2 :rounded-lg
                                   (hover :bg-white) (active :bg-red-500)]}}"#,
        );
        assert_eq!(
            fill(&s, None, &[State::Idle]),
            Background::Color(Color::BLACK)
        );
        assert_eq!(
            fill(&s, None, &[State::Hovered]),
            Background::Color(Color::WHITE)
        );
        assert_eq!(
            fill(&s, None, &[State::Hovered, State::Pressed]),
            Background::Color(named("red-500"))
        );
        let d = s.resolve(SplitPane::NAME, None, &[State::Idle]);
        let (_, outline) = style(&d, &Theme::Dark, &[State::Idle]);
        assert_eq!((outline.color, outline.width), (Color::WHITE, 2.0));
        assert_eq!(outline.radius, iced::border::radius(8));
    }

    #[test]
    fn unset_colors_come_from_the_theme() {
        let s = Sheet::default();
        let palette = Theme::Dark.extended_palette();
        assert_eq!(
            fill(&s, None, &[State::Idle]),
            Background::Color(palette.background.strong.color)
        );
        assert_eq!(
            fill(&s, None, &[State::Hovered, State::Pressed]),
            Background::Color(palette.primary.strong.color)
        );
        assert_eq!(
            fill(&s, None, &[State::Disabled]),
            Background::Color(palette.background.weak.color)
        );
    }

    #[test]
    fn opacity_fades_the_divider() {
        let s = sheet(r#"{:split-pane {:uno [:bg-white (disabled :op-50)]}}"#);
        assert_eq!(
            fill(&s, None, &[State::Disabled]),
            Background::Color(Color::WHITE.scale_alpha(0.5))
        );
    }

    #[test]
    fn variants_layer_over_the_component() {
        let s = sheet(r#"{:split-pane {:uno [:bg-black]} :split-pane/thin {:uno [:bg-white]}}"#);
        assert_eq!(
            fill(&s, Some("thin"), &[State::Idle]),
            Background::Color(Color::WHITE)
        );
    }

    #[test]
    fn inert_without_a_handler_or_while_disabled() {
        let s = Sheet::default();
        let model = SplitPane::new();
        assert!(split_pane::<()>(&s, &model, text("a"), text("b")).inert());
        assert!(
            !split_pane(&s, &model, text("a"), text("b"))
                .on_intent(|_| ())
                .inert()
        );
        let off = SplitPane::new().disabled(true);
        assert!(
            split_pane(&s, &off, text("a"), text("b"))
                .on_intent(|_| ())
                .inert()
        );
    }

    #[test]
    fn divider_ignores_thicknesses_that_make_no_sense() {
        let s = Sheet::default();
        let model = SplitPane::new();
        let v = split_pane::<()>(&s, &model, text("a"), text("b")).divider(-1.0);
        assert_eq!(v.divider, DIVIDER);
        let v = v.divider(f32::NAN).divider(0.0);
        assert_eq!(v.divider, 0.0);
    }

    #[test]
    fn views_build_with_and_without_a_handler() {
        let s = Sheet::default();
        let model = SplitPane::new();
        let _: Element<'_, Intent> = split_pane(&s, &model, text("a"), text("b"))
            .on_intent(|i| i)
            .into();
        let _: Element<'_, Intent> = split_pane(&s, &model, text("a"), text("b")).into();
    }
}
