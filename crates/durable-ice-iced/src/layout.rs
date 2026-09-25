//! An iced widget that places its children with a
//! [`durable_ice_layout::Layout`].
//!
//! [`Arranged`] is the bridge between the headless layouts and iced's
//! layout pass. It does no arithmetic of its own: it measures, asks the
//! layout, and places.
//!
//! 1. Each child is laid out against the available space with no minimum,
//!    which gives its preferred size.
//! 2. The layout's [`natural_size`](durable_ice_layout::Layout::natural_size)
//!    for those sizes becomes the widget's intrinsic size, and iced's own
//!    `Limits::resolve` settles the real size from it and the widget's
//!    `width`/`height` (fill the parent, shrink to fit, or fixed).
//! 3. [`arrange`](durable_ice_layout::Layout::arrange) gives a rectangle
//!    per child, and each child is laid out again with that rectangle as
//!    both its minimum and maximum, so a child set to shrink still takes
//!    the space it was given.
//!
//! Padding is taken off before the layout sees the space and added back
//! around it, so layouts only ever work in the content box.

use durable_ice_layout::{Child, Layout as LayoutAlgorithm, Params, Rect};
use iced::advanced::layout::{self, Layout};
use iced::advanced::widget::{Operation, Tree, Widget};
use iced::advanced::{Clipboard, Shell, mouse, overlay, renderer};
use iced::{Element, Event, Length, Padding, Point, Rectangle, Size, Vector};

/// Children placed by a layout algorithm. Build one with [`Arranged::new`].
pub struct Arranged<'a, Message, Theme = iced::Theme, Renderer = iced::Renderer> {
    algorithm: Box<dyn LayoutAlgorithm>,
    children: Vec<Element<'a, Message, Theme, Renderer>>,
    params: Vec<Params>,
    gap: f32,
    padding: Padding,
    width: Length,
    height: Length,
}

impl<'a, Message, Theme, Renderer> Arranged<'a, Message, Theme, Renderer> {
    /// Children to be placed by `algorithm`, each with its layout
    /// parameters (a flex item's `grow`, say).
    ///
    /// # Examples
    ///
    /// ```no_run
    /// use durable_ice_iced::Arranged;
    /// use durable_ice_layout::Params;
    ///
    /// let algorithm = durable_ice_layout::build("split-x", &Params::new())?;
    /// let row: iced::Element<'_, ()> = Arranged::new(
    ///     algorithm,
    ///     vec![
    ///         (iced::widget::text("left").into(), Params::new()),
    ///         (iced::widget::text("right").into(), Params::new()),
    ///     ],
    /// )
    /// .gap(8.0)
    /// .into();
    /// # Ok::<(), durable_ice_layout::LayoutError>(())
    /// ```
    pub fn new(
        algorithm: Box<dyn LayoutAlgorithm>,
        children: Vec<(Element<'a, Message, Theme, Renderer>, Params)>,
    ) -> Self {
        let (children, params) = children.into_iter().unzip();
        Self {
            algorithm,
            children,
            params,
            gap: 0.0,
            padding: Padding::ZERO,
            width: Length::Shrink,
            height: Length::Shrink,
        }
    }

    /// Space between children.
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    /// Space around the children, inside the widget's bounds.
    pub fn padding(mut self, padding: impl Into<Padding>) -> Self {
        self.padding = padding.into();
        self
    }

    /// The widget's width.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// The widget's height.
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }
}

fn to_layout_size(s: Size) -> durable_ice_layout::Size {
    durable_ice_layout::Size::new(s.width, s.height)
}

/// Where children go, in content-box coordinates. Split out of
/// [`Widget::layout`] so it can be tested without a renderer.
fn place(
    algorithm: &dyn LayoutAlgorithm,
    limits: &layout::Limits,
    width: Length,
    height: Length,
    gap: f32,
    children: &[Child],
) -> (Size, Vec<Rect>) {
    let natural = algorithm.natural_size(children, gap);
    let size = limits.resolve(width, height, Size::new(natural.width, natural.height));
    let rects = algorithm.arrange(to_layout_size(size), children, gap);
    (size, rects)
}

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer>
    for Arranged<'_, Message, Theme, Renderer>
where
    Renderer: iced::advanced::Renderer,
{
    fn children(&self) -> Vec<Tree> {
        self.children.iter().map(Tree::new).collect()
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(&self.children);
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
        let limits = limits
            .width(self.width)
            .height(self.height)
            .shrink(self.padding);
        let loose = limits.loose();

        let measured: Vec<Child> = self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(&self.params)
            .map(|((child, state), params)| {
                let node = child.as_widget_mut().layout(state, renderer, &loose);
                Child::new(to_layout_size(node.size())).with_params(params.clone())
            })
            .collect();

        let (content, rects) = place(
            self.algorithm.as_ref(),
            &limits,
            self.width,
            self.height,
            self.gap,
            &measured,
        );

        let nodes = self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(rects)
            .map(|((child, state), r)| {
                let exact = Size::new(r.width, r.height);
                child
                    .as_widget_mut()
                    .layout(state, renderer, &layout::Limits::new(exact, exact))
                    .move_to(Point::new(r.x + self.padding.left, r.y + self.padding.top))
            })
            .collect();

        layout::Node::with_children(content.expand(self.padding), nodes)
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
            self.children
                .iter_mut()
                .zip(&mut tree.children)
                .zip(layout.children())
                .for_each(|((child, state), layout)| {
                    child
                        .as_widget_mut()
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
        for ((child, state), layout) in self
            .children
            .iter_mut()
            .zip(&mut tree.children)
            .zip(layout.children())
        {
            child.as_widget_mut().update(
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
        self.children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .map(|((child, state), layout)| {
                child
                    .as_widget()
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
        for ((child, state), layout) in self
            .children
            .iter()
            .zip(&tree.children)
            .zip(layout.children())
            .filter(|(_, layout)| layout.bounds().intersects(viewport))
        {
            child
                .as_widget()
                .draw(state, renderer, theme, style, layout, cursor, viewport);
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
        overlay::from_children(
            &mut self.children,
            tree,
            layout,
            renderer,
            viewport,
            translation,
        )
    }
}

impl<'a, Message, Theme, Renderer> From<Arranged<'a, Message, Theme, Renderer>>
    for Element<'a, Message, Theme, Renderer>
where
    Message: 'a,
    Theme: 'a,
    Renderer: iced::advanced::Renderer + 'a,
{
    fn from(arranged: Arranged<'a, Message, Theme, Renderer>) -> Self {
        Self::new(arranged)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    /// Two children side by side at their preferred sizes.
    #[derive(Debug)]
    struct Pair;

    impl LayoutAlgorithm for Pair {
        fn natural_size(&self, children: &[Child], gap: f32) -> durable_ice_layout::Size {
            let w: f32 = children.iter().map(|c| c.preferred.width).sum();
            durable_ice_layout::Size::new(w + gap, 10.0)
        }
        fn arrange(
            &self,
            size: durable_ice_layout::Size,
            children: &[Child],
            gap: f32,
        ) -> Vec<Rect> {
            let mut x = 0.0;
            children
                .iter()
                .map(|c| {
                    let r = Rect::new(x, 0.0, c.preferred.width, size.height);
                    x += c.preferred.width + gap;
                    r
                })
                .collect()
        }
    }

    fn kids() -> [Child; 2] {
        [
            Child::new(durable_ice_layout::Size::new(20.0, 5.0)),
            Child::new(durable_ice_layout::Size::new(30.0, 5.0)),
        ]
    }

    #[test]
    fn shrink_takes_the_natural_size() {
        let limits = layout::Limits::new(Size::ZERO, Size::new(500.0, 500.0));
        let (size, rects) = place(&Pair, &limits, Length::Shrink, Length::Shrink, 5.0, &kids());
        assert_eq!(size, Size::new(55.0, 10.0));
        assert_eq!(rects[1].x, 25.0);
    }

    #[test]
    fn fill_takes_the_whole_limit_and_the_layout_sees_it() {
        let limits = layout::Limits::new(Size::ZERO, Size::new(500.0, 80.0));
        let (size, rects) = place(&Pair, &limits, Length::Fill, Length::Fill, 5.0, &kids());
        assert_eq!(size, Size::new(500.0, 80.0));
        assert_eq!(rects[0].height, 80.0);
    }

    #[test]
    fn fixed_sizes_are_honored() {
        let limits = layout::Limits::new(Size::ZERO, Size::new(500.0, 500.0));
        let (size, _) = place(
            &Pair,
            &limits,
            Length::Fixed(120.0),
            Length::Shrink,
            0.0,
            &kids(),
        );
        assert_eq!(size.width, 120.0);
    }
}
