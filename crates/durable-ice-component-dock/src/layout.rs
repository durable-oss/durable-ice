//! Where everything goes: the docked tree, its dividers and the floating
//! panels laid out in an area, and which drop target a point is over.

use durable_ice_component_split_pane::SplitPane;
use durable_ice_core::Orientation;

use crate::geometry::Rect;
use crate::{Dock, Id, Node, Side, Target};

/// How close to the dock's outer edge, in pixels, the pointer must be to
/// dock against the whole area rather than the group under it.
pub const EDGE_ZONE: f32 = 24.0;

/// How much of a floating panel's top, in pixels, must stay inside the
/// area, so a panel dragged off screen can always be dragged back by its
/// tab strip.
pub const GRIP: f32 = 32.0;

/// A divider between the two sides of a split.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Divider {
    /// The split it divides.
    pub split: Id,
    /// The split's orientation: [`Orientation::Horizontal`] means the
    /// sides sit left and right, with an upright divider.
    pub orientation: Orientation,
    /// The divider itself, to draw and to grab.
    pub rect: Rect,
    /// The whole area the split shares between its sides.
    pub span: Rect,
    /// The length the two sides share, divider excluded: what the split's
    /// resize intent calls `extent`.
    pub extent: f32,
}

impl Divider {
    /// The first side's length, in pixels, that puts the divider's middle
    /// at the pointer: what a drag sends as `first`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_dock::{Dock, Rect, Tree};
    /// use durable_ice_core::Orientation;
    /// let dock = Dock::new(Tree::split(Orientation::Horizontal, 0.5, Tree::group(["a"]), Tree::group(["b"])));
    /// let layout = dock.layout(Rect::new(0.0, 0.0, 104.0, 50.0));
    /// let d = layout.dividers[0];
    /// assert_eq!(d.extent, 100.0);
    /// assert_eq!(d.first_at(30.0, 10.0), 28.0);
    /// ```
    #[must_use]
    pub fn first_at(&self, x: f32, y: f32) -> f32 {
        match self.orientation {
            Orientation::Horizontal => x - self.span.x - self.rect.width / 2.0,
            Orientation::Vertical => y - self.span.y - self.rect.height / 2.0,
        }
    }
}

/// The dock laid out in an area.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DockLayout {
    /// The area the layout fills.
    pub area: Rect,
    /// Each docked group and its rectangle.
    pub groups: Vec<(Id, Rect)>,
    /// Each split's divider.
    pub dividers: Vec<Divider>,
    /// Each floating group and its rectangle, bottom first: draw them in
    /// this order. Rectangles are kept within the area by [`GRIP`].
    pub floating: Vec<(Id, Rect)>,
}

impl DockLayout {
    /// The rectangle of a group, docked or floating.
    #[must_use]
    pub fn rect(&self, group: Id) -> Option<Rect> {
        self.groups
            .iter()
            .chain(&self.floating)
            .find(|(id, _)| *id == group)
            .map(|(_, r)| *r)
    }
}

impl Dock {
    /// Lays the dock out in `area`.
    ///
    /// Each split gives its first side [`SplitPane::first_size`] of the
    /// space, which keeps both sides at [`Dock::min_pane`] or more while
    /// there is room. Floating panels keep their own rectangles, moved
    /// just far enough to leave [`GRIP`] pixels of their top inside the
    /// area.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_dock::{Dock, Rect, Tree};
    /// use durable_ice_core::Orientation;
    /// let dock = Dock::new(Tree::split(
    ///     Orientation::Horizontal, 0.25,
    ///     Tree::group(["files"]),
    ///     Tree::group(["editor"]),
    /// )).divider(0.0);
    /// let layout = dock.layout(Rect::new(0.0, 0.0, 800.0, 600.0));
    /// assert_eq!(layout.groups[0].1, Rect::new(0.0, 0.0, 200.0, 600.0));
    /// assert_eq!(layout.groups[1].1, Rect::new(200.0, 0.0, 600.0, 600.0));
    /// ```
    #[must_use]
    pub fn layout(&self, area: Rect) -> DockLayout {
        let mut out = DockLayout {
            area,
            ..DockLayout::default()
        };
        if let Some(root) = &self.root {
            lay(root, area, self.divider, &mut out);
        }
        out.floating = self
            .floating
            .iter()
            .map(|f| (f.group.id, keep_in(f.rect, area)))
            .collect();
        out
    }

    /// The drop target under the pointer during a drag, given the layout
    /// the adapter drew. `None` when there is no drag, or nothing valid is
    /// under the pointer: dropping then floats the pane.
    ///
    /// Floating panels are on top and take only [`Side::Center`]. Within
    /// [`EDGE_ZONE`] of the area's edge is [`Target::Edge`]. Over a docked
    /// group, the middle half is [`Side::Center`], and the rest is the
    /// side whose edge is nearest.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_dock::{Dock, Intent, Rect, Side, Target, Tree};
    /// use durable_ice_core::{Component, Orientation};
    /// let mut dock = Dock::new(Tree::split(
    ///     Orientation::Horizontal, 0.5,
    ///     Tree::group(["a"]),
    ///     Tree::group(["b"]),
    /// ));
    /// let layout = dock.layout(Rect::new(0.0, 0.0, 400.0, 200.0));
    /// dock.apply(Intent::BeginDrag("a".into()));
    /// let b = dock.find(&"b".into()).unwrap().group;
    /// assert_eq!(dock.target_at(&layout, 300.0, 100.0), Some(Target::Group { group: b, side: Side::Center }));
    /// assert_eq!(dock.target_at(&layout, 390.0, 100.0), Some(Target::Edge(Side::Right)));
    /// ```
    #[must_use]
    pub fn target_at(&self, layout: &DockLayout, x: f32, y: f32) -> Option<Target> {
        let pane = &self.drag.as_ref()?.pane;
        let valid = |t: Target| self.can_drop(pane, t).then_some(t);

        // Floating panels cover what is beneath them: over one, it is
        // that panel or nothing.
        if let Some((id, _)) = layout.floating.iter().rev().find(|(_, r)| r.contains(x, y)) {
            return valid(Target::Group {
                group: *id,
                side: Side::Center,
            });
        }

        let a = layout.area;
        if !a.contains(x, y) {
            return None;
        }
        let edge = [
            (x - a.x, Side::Left),
            (a.right() - x, Side::Right),
            (y - a.y, Side::Top),
            (a.bottom() - y, Side::Bottom),
        ]
        .into_iter()
        .filter(|(d, _)| *d < EDGE_ZONE)
        .min_by(|p, q| p.0.total_cmp(&q.0));
        if let Some((_, side)) = edge
            && let Some(t) = valid(Target::Edge(side))
        {
            return Some(t);
        }

        let (id, r) = layout.groups.iter().find(|(_, r)| r.contains(x, y))?;
        let fx = (x - r.x) / r.width.max(1.0);
        let fy = (y - r.y) / r.height.max(1.0);
        let side = if (0.25..0.75).contains(&fx) && (0.25..0.75).contains(&fy) {
            Side::Center
        } else {
            [
                (fx, Side::Left),
                (1.0 - fx, Side::Right),
                (fy, Side::Top),
                (1.0 - fy, Side::Bottom),
            ]
            .into_iter()
            .min_by(|p, q| p.0.total_cmp(&q.0))
            .map_or(Side::Center, |(_, s)| s)
        };
        valid(Target::Group { group: *id, side })
    }

    /// Where a drop on `target` would put the pane, for drawing a preview
    /// while dragging: the half of a group a side drop takes, the whole
    /// group for a center drop, a quarter of the area for an edge.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_dock::{Dock, Rect, Side, Target, Tree};
    /// let dock = Dock::new(Tree::group(["a", "b"]));
    /// let layout = dock.layout(Rect::new(0.0, 0.0, 400.0, 200.0));
    /// let g = dock.find(&"a".into()).unwrap().group;
    /// assert_eq!(
    ///     dock.drop_preview(&layout, Target::Group { group: g, side: Side::Right }),
    ///     Some(Rect::new(200.0, 0.0, 200.0, 200.0)),
    /// );
    /// ```
    #[must_use]
    pub fn drop_preview(&self, layout: &DockLayout, target: Target) -> Option<Rect> {
        match target {
            Target::Group { group, side } => Some(part(layout.rect(group)?, side, 0.5)),
            Target::Edge(_) if self.root.is_none() => Some(layout.area),
            Target::Edge(side) => Some(part(layout.area, side, 0.25)),
        }
    }
}

/// The `share` of `r` on `side`; all of it for [`Side::Center`].
fn part(r: Rect, side: Side, share: f32) -> Rect {
    match side {
        Side::Center => r,
        Side::Left => Rect::new(r.x, r.y, r.width * share, r.height),
        Side::Right => Rect::new(r.right() - r.width * share, r.y, r.width * share, r.height),
        Side::Top => Rect::new(r.x, r.y, r.width, r.height * share),
        Side::Bottom => Rect::new(
            r.x,
            r.bottom() - r.height * share,
            r.width,
            r.height * share,
        ),
    }
}

fn lay(node: &Node, r: Rect, thickness: f32, out: &mut DockLayout) {
    match node {
        Node::Group(g) => out.groups.push((g.id, r)),
        Node::Split(s) => {
            let (first_rect, divider, second_rect, extent) = cut(&s.split, r, thickness);
            out.dividers.push(Divider {
                split: s.id,
                orientation: s.split.orientation,
                rect: divider,
                span: r,
                extent,
            });
            lay(&s.first, first_rect, thickness, out);
            lay(&s.second, second_rect, thickness, out);
        }
    }
}

/// Cuts `r` into the first side, the divider and the second side.
fn cut(split: &SplitPane, r: Rect, thickness: f32) -> (Rect, Rect, Rect, f32) {
    match split.orientation {
        Orientation::Horizontal => {
            let t = thickness.min(r.width).max(0.0);
            let extent = r.width - t;
            let first = split.first_size(extent);
            (
                Rect::new(r.x, r.y, first, r.height),
                Rect::new(r.x + first, r.y, t, r.height),
                Rect::new(r.x + first + t, r.y, extent - first, r.height),
                extent,
            )
        }
        Orientation::Vertical => {
            let t = thickness.min(r.height).max(0.0);
            let extent = r.height - t;
            let first = split.first_size(extent);
            (
                Rect::new(r.x, r.y, r.width, first),
                Rect::new(r.x, r.y + first, r.width, t),
                Rect::new(r.x, r.y + first + t, r.width, extent - first),
                extent,
            )
        }
    }
}

/// Moves `r` the least that leaves [`GRIP`] pixels of its top inside
/// `area`, horizontally and vertically.
fn keep_in(r: Rect, area: Rect) -> Rect {
    let grip_x = GRIP.min(r.width);
    let x =
        r.x.min(area.right() - grip_x)
            .max(area.x + grip_x - r.width);
    let y = r.y.min(area.bottom() - GRIP).max(area.y);
    Rect::new(x, y, r.width, r.height)
}
