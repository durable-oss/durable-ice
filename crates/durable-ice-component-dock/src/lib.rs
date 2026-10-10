//! A headless docking workspace: panes in tab groups, tab groups in a
//! tree of splits, and tab groups floating over it, rearranged by
//! dragging tabs.
//!
//! The model is the whole workspace. A **pane** is the app's, named by a
//! [`PaneId`]; the dock only knows where it is. A **group** holds panes as
//! tabs, one of them active. **Docked** groups fill the area as the
//! leaves of a binary tree of splits; each split is a
//! [`SplitPane`], so its
//! divider drags, keeps its minimums and cancels exactly as a split pane
//! does. **Floating** groups sit over the docked area as panels, in
//! z-order.
//!
//! Every rearrangement is an [`Intent`]: dock a pane beside, above or
//! into a group or against an edge of the whole area, float it, move or
//! raise a floating panel, close a pane. The model keeps the tree tidy
//! (an emptied group disappears, a split left with one side collapses
//! into it) and refuses moves that would change nothing, such as docking
//! a group's only pane beside itself.
//!
//! Dragging is in the model too, so both toolkits draw the same drop
//! targets: [`Intent::BeginDrag`] picks a tab up, [`Dock::target_at`]
//! says what is under the pointer, [`Intent::DragOver`] records it,
//! [`Dock::drop_preview`] says where to draw the preview, and
//! [`Intent::Drop`] docks the pane there, or floats it where it was let
//! go if there is no target.
//!
//! Adapters whose toolkit hands them raw pointer events can leave the
//! gesture to the model as well: [`Intent::PressTab`],
//! [`Intent::GrabPanel`] and [`Intent::GrabDivider`] start one, and
//! [`Intent::PointerMoved`] and [`Intent::PointerReleased`], which carry
//! the area the dock is drawn in, carry it on. The model then tells a
//! click from a drag ([`SLOP`]), keeps a grabbed panel's offset from the
//! pointer, and turns pointer positions into drop targets and divider
//! positions itself.
//!
//! Styled under `dock` (the docked area), `dock-group` (a group's body),
//! `dock-tab` (each tab: `selected` when active, `hover`, `focus`),
//! `dock-float` (a floating panel's frame), `dock-target` (the drop
//! preview) and `split-pane` (the dividers).
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_dock::{Change, Dock, Intent, Side, Target, Tree};
//! use durable_ice_core::{Component, Orientation};
//!
//! let mut dock = Dock::new(Tree::split(
//!     Orientation::Horizontal,
//!     0.25,
//!     Tree::group(["files"]),
//!     Tree::group(["editor", "preview"]),
//! ));
//!
//! // Drag "preview" to the right of its own group.
//! let editor = dock.find(&"editor".into()).unwrap().group;
//! let change = dock.apply(Intent::Dock {
//!     pane: "preview".into(),
//!     target: Target::Group { group: editor, side: Side::Right },
//! });
//! assert!(matches!(change, Some(Change::Docked { .. })));
//! assert_eq!(dock.groups().count(), 3);
//! ```

#![forbid(unsafe_code)]

mod geometry;
mod layout;

use std::fmt;

use durable_ice_component_split_pane::{self as split_pane, SplitPane};
use durable_ice_core::nav::{self, Ends, Move, Orientation};
use durable_ice_core::{Component, Key};

pub use crate::geometry::Rect;
pub use crate::layout::{Divider, DockLayout, EDGE_ZONE, GRIP};

/// How far, in pixels, a pressed tab must move before it is dragged
/// rather than clicked.
pub const SLOP: f32 = 4.0;

/// The style name of a group's body.
pub const GROUP: &str = "dock-group";
/// The style name of a tab.
pub const TAB: &str = "dock-tab";
/// The style name of a floating panel's frame.
pub const FLOAT: &str = "dock-float";
/// The style name of the drop preview.
pub const TARGET: &str = "dock-target";

/// Identifies a group or a split. Ids are assigned by the dock and never
/// reused within one dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Id(pub u64);

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}

/// Names one of the app's panes. A pane is in the dock at most once.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PaneId(pub String);

impl PaneId {
    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for PaneId {
    fn from(s: &str) -> Self {
        PaneId(s.to_owned())
    }
}

impl From<String> for PaneId {
    fn from(s: String) -> Self {
        PaneId(s)
    }
}

impl fmt::Display for PaneId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Panes shown as tabs, one at a time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    /// The group's id.
    pub id: Id,
    /// The panes, in tab order. Never empty while the group is in a dock.
    pub panes: Vec<PaneId>,
    /// The index of the pane shown.
    pub active: usize,
}

impl Group {
    /// The pane shown.
    #[must_use]
    pub fn active_pane(&self) -> Option<&PaneId> {
        self.panes.get(self.active)
    }
}

/// Two parts of the docked area and the divider between them.
#[derive(Debug, Clone, PartialEq)]
pub struct Split {
    /// The split's id.
    pub id: Id,
    /// The divider's model: orientation, ratio, minimums, drag.
    pub split: SplitPane,
    /// The left or top side.
    pub first: Box<Node>,
    /// The right or bottom side.
    pub second: Box<Node>,
}

/// A part of the docked area.
#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    /// A group filling the part.
    Group(Group),
    /// The part split in two.
    Split(Split),
}

/// A group floating over the docked area.
#[derive(Debug, Clone, PartialEq)]
pub struct Floating {
    /// The group.
    pub group: Group,
    /// Where it floats, in the dock's coordinates. Kept as set; the
    /// layout moves it on screen if the area has shrunk past it.
    pub rect: Rect,
}

/// The shape of a docked area, for building a dock: groups of panes in
/// splits, without ids.
#[derive(Debug, Clone, PartialEq)]
pub enum Tree {
    /// A group of panes, the first active.
    Group(Vec<PaneId>),
    /// Two parts.
    Split {
        /// Side by side ([`Orientation::Horizontal`]) or stacked.
        orientation: Orientation,
        /// The first part's share, `0.0..=1.0`.
        ratio: f32,
        /// The left or top part.
        first: Box<Tree>,
        /// The right or bottom part.
        second: Box<Tree>,
    },
}

impl Tree {
    /// A group of panes.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_dock::Tree;
    /// assert_eq!(Tree::group(["a"]), Tree::Group(vec!["a".into()]));
    /// ```
    pub fn group<P: Into<PaneId>>(panes: impl IntoIterator<Item = P>) -> Tree {
        Tree::Group(panes.into_iter().map(Into::into).collect())
    }

    /// Two parts, the first taking `ratio` of the space.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_dock::Tree;
    /// use durable_ice_core::Orientation;
    /// let t = Tree::split(Orientation::Vertical, 0.7, Tree::group(["a"]), Tree::group(["b"]));
    /// assert!(matches!(t, Tree::Split { ratio, .. } if ratio == 0.7));
    /// ```
    #[must_use]
    pub fn split(orientation: Orientation, ratio: f32, first: Tree, second: Tree) -> Tree {
        Tree::Split {
            orientation,
            ratio,
            first: Box::new(first),
            second: Box::new(second),
        }
    }
}

/// A side of a group or of the whole area, or its middle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    /// Into the group, as another tab.
    Center,
    /// To the left.
    Left,
    /// To the right.
    Right,
    /// Above.
    Top,
    /// Below.
    Bottom,
}

impl Side {
    /// The orientation of the split a drop on this side makes, and
    /// whether the dropped pane is its first part.
    fn split(self) -> Option<(Orientation, bool)> {
        match self {
            Side::Center => None,
            Side::Left => Some((Orientation::Horizontal, true)),
            Side::Right => Some((Orientation::Horizontal, false)),
            Side::Top => Some((Orientation::Vertical, true)),
            Side::Bottom => Some((Orientation::Vertical, false)),
        }
    }
}

/// Where a pane can be docked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Target {
    /// Into a group, or beside it. Floating groups take only
    /// [`Side::Center`].
    Group {
        /// The group.
        group: Id,
        /// Where, relative to it.
        side: Side,
    },
    /// Against an edge of the whole docked area, as a sidebar or a
    /// bottom panel: a quarter of the area. Into an empty dock, any side.
    Edge(Side),
}

/// Where a pane is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Location {
    /// The group holding it.
    pub group: Id,
    /// Its tab index in the group.
    pub index: usize,
    /// Whether the group is floating.
    pub floating: bool,
}

/// A tab being dragged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drag {
    /// The pane.
    pub pane: PaneId,
    /// The valid target under the pointer, if any.
    pub over: Option<Target>,
}

/// What a grabbed floating panel follows the pointer with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Grip {
    /// The whole panel moves: grabbed by its tab strip.
    Move,
    /// The bottom-right corner moves: grabbed by its resize handle.
    Resize,
}

/// A pointer gesture under way, other than a tab drag (see [`Drag`]).
#[derive(Debug, Clone, PartialEq)]
pub enum Pointer {
    /// A tab is pressed but has not moved [`SLOP`] pixels yet: it may
    /// still be a click.
    Pressed {
        /// The tab's pane.
        pane: PaneId,
        /// Where the pointer was first seen, once it has been.
        origin: Option<(f32, f32)>,
    },
    /// A floating panel is grabbed.
    Panel {
        /// The panel's group.
        group: Id,
        /// What part of it.
        grip: Grip,
        /// The panel's rectangle when grabbed, to put back on cancel.
        start: Rect,
        /// Where the pointer was first seen, once it has been.
        origin: Option<(f32, f32)>,
    },
    /// A divider is grabbed.
    Divider(Id),
}

/// A docking workspace's model.
#[derive(Debug, Clone, PartialEq)]
pub struct Dock {
    /// The docked area, or `None` if nothing is docked.
    pub root: Option<Node>,
    /// The floating groups, bottom first.
    pub floating: Vec<Floating>,
    /// The tab being dragged.
    pub drag: Option<Drag>,
    /// Any other pointer gesture under way.
    pub pointer: Option<Pointer>,
    /// The size a docked pane floats at when a drag drops it over
    /// nothing, in pixels.
    pub float_size: (f32, f32),
    /// The smallest a side of a new split may be made, in pixels.
    pub min_pane: f32,
    /// How thick dividers are, in pixels.
    pub divider: f32,
    next_id: u64,
}

impl Default for Dock {
    /// An empty dock.
    fn default() -> Self {
        Self {
            root: None,
            floating: Vec::new(),
            drag: None,
            pointer: None,
            float_size: (360.0, 260.0),
            min_pane: 64.0,
            divider: 4.0,
            next_id: 1,
        }
    }
}

impl Dock {
    /// A dock laid out as `tree`. Panes named twice keep their first
    /// place; groups left empty are dropped, and splits left with one
    /// side become that side.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_dock::{Dock, Tree};
    /// let dock = Dock::new(Tree::group(["a", "b", "a"]));
    /// assert_eq!(dock.panes().count(), 2);
    /// ```
    #[must_use]
    pub fn new(tree: Tree) -> Self {
        let mut dock = Dock::default();
        let mut seen = Vec::new();
        dock.root = dock.build(tree, &mut seen);
        dock
    }

    /// Sets the smallest a side of a split may be made, in pixels, for
    /// splits made from now on. A size that is not a finite,
    /// non-negative number is ignored.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_dock::{Dock, Tree};
    /// assert_eq!(Dock::new(Tree::group(["a"])).min_pane(100.0).min_pane, 100.0);
    /// ```
    #[must_use]
    pub fn min_pane(mut self, min: f32) -> Self {
        if min.is_finite() && min >= 0.0 {
            self.min_pane = min;
            self.for_each_split(&mut |s| {
                s.split.min_first = min;
                s.split.min_second = min;
            });
        }
        self
    }

    /// Sets how thick dividers are, in pixels. A thickness that is not a
    /// finite, non-negative number is ignored.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_dock::{Dock, Tree};
    /// assert_eq!(Dock::new(Tree::group(["a"])).divider(1.0).divider, 1.0);
    /// ```
    #[must_use]
    pub fn divider(mut self, thickness: f32) -> Self {
        if thickness.is_finite() && thickness >= 0.0 {
            self.divider = thickness;
        }
        self
    }

    /// Adds a floating group of `panes` at `rect`, on top. Panes already
    /// in the dock are skipped.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_dock::{Dock, Rect, Tree};
    /// let dock = Dock::new(Tree::group(["a"])).with_floating(["b"], Rect::new(10.0, 10.0, 200.0, 150.0));
    /// assert!(dock.find(&"b".into()).unwrap().floating);
    /// ```
    #[must_use]
    pub fn with_floating<P: Into<PaneId>>(
        mut self,
        panes: impl IntoIterator<Item = P>,
        rect: Rect,
    ) -> Self {
        let panes: Vec<PaneId> = panes
            .into_iter()
            .map(Into::into)
            .filter(|p| self.find(p).is_none())
            .fold(Vec::new(), |mut v, p| {
                if !v.contains(&p) {
                    v.push(p);
                }
                v
            });
        if !panes.is_empty() {
            let group = self.group_of(panes);
            let rect = self.sane_rect(rect).unwrap_or_default();
            self.floating.push(Floating { group, rect });
        }
        self
    }

    /// Where a pane is, if it is in the dock.
    #[must_use]
    pub fn find(&self, pane: &PaneId) -> Option<Location> {
        self.groups().find_map(|(g, floating)| {
            g.panes
                .iter()
                .position(|p| p == pane)
                .map(|index| Location {
                    group: g.id,
                    index,
                    floating,
                })
        })
    }

    /// Every group, docked ones first in tree order (left or top side
    /// before right or bottom), then floating ones bottom first, each
    /// with whether it floats.
    pub fn groups(&self) -> impl Iterator<Item = (&Group, bool)> {
        let mut docked = Vec::new();
        if let Some(root) = &self.root {
            collect(root, &mut docked);
        }
        docked
            .into_iter()
            .map(|g| (g, false))
            .chain(self.floating.iter().map(|f| (&f.group, true)))
    }

    /// A group by id, docked or floating.
    #[must_use]
    pub fn group(&self, id: Id) -> Option<&Group> {
        self.groups().find(|(g, _)| g.id == id).map(|(g, _)| g)
    }

    /// Every pane, in [`Dock::groups`] order.
    pub fn panes(&self) -> impl Iterator<Item = &PaneId> {
        self.groups().flat_map(|(g, _)| g.panes.iter())
    }

    /// Whether the tab being dragged is `pane`.
    #[must_use]
    pub fn is_dragging(&self, pane: &PaneId) -> bool {
        self.drag.as_ref().is_some_and(|d| &d.pane == pane)
    }

    /// Whether a pointer gesture is under way: a tab pressed or dragged,
    /// a panel or a divider grabbed. While it is, an adapter sends
    /// [`Intent::PointerMoved`] and [`Intent::PointerReleased`] wherever
    /// the pointer goes, not only over the dock.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_dock::{Dock, Intent, Tree};
    /// use durable_ice_core::Component;
    /// let mut dock = Dock::new(Tree::group(["a"]));
    /// assert!(!dock.is_tracking());
    /// dock.apply(Intent::PressTab("a".into()));
    /// assert!(dock.is_tracking());
    /// ```
    #[must_use]
    pub fn is_tracking(&self) -> bool {
        self.drag.is_some() || self.pointer.is_some()
    }

    /// Whether docking `pane` at `target` would change anything.
    ///
    /// It would not if the pane is not in the dock, the target group does
    /// not exist, the target is a side of a floating group, or the pane
    /// is its group's only one and the target is that group or a side of
    /// it. Docking a pane into the group it is in already changes nothing
    /// either; reorder tabs with [`Intent::Reorder`].
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_dock::{Dock, Side, Target, Tree};
    /// let dock = Dock::new(Tree::group(["a", "b"]));
    /// let g = dock.find(&"a".into()).unwrap().group;
    /// assert!(dock.can_drop(&"a".into(), Target::Group { group: g, side: Side::Left }));
    /// assert!(!dock.can_drop(&"a".into(), Target::Group { group: g, side: Side::Center }));
    /// ```
    #[must_use]
    pub fn can_drop(&self, pane: &PaneId, target: Target) -> bool {
        let Some(from) = self.find(pane) else {
            return false;
        };
        let alone = self.group(from.group).is_some_and(|g| g.panes.len() == 1);
        match target {
            Target::Group { group, side } => {
                let Some((_, floating)) = self.groups().find(|(g, _)| g.id == group) else {
                    return false;
                };
                if floating && side != Side::Center {
                    return false;
                }
                group != from.group || (side != Side::Center && !alone)
            }
            Target::Edge(side) => match &self.root {
                None => true,
                Some(_) if side == Side::Center => false,
                // The pane alone at the root: it would end up where it is.
                Some(Node::Group(g)) => !(g.id == from.group && alone),
                Some(Node::Split(_)) => true,
            },
        }
    }

    /// The intent a key means for a focused tab strip of `group`.
    ///
    /// Left and Right move to the neighbouring tab, wrapping; Home and
    /// End to the first and last. Escape cancels a drag.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_dock::{Dock, Intent, Tree};
    /// use durable_ice_core::{Key, Move};
    /// let dock = Dock::new(Tree::group(["a", "b"]));
    /// let g = dock.find(&"a".into()).unwrap().group;
    /// assert_eq!(dock.on_key(g, Key::ArrowRight), Some(Intent::Cycle { group: g, to: Move::Next }));
    /// assert_eq!(dock.on_key(g, Key::Escape), None);
    /// ```
    #[must_use]
    pub fn on_key(&self, group: Id, key: Key) -> Option<Intent> {
        if key == Key::Escape {
            return self.is_tracking().then_some(Intent::CancelDrag);
        }
        Move::from_key(key, Orientation::Horizontal).map(|to| Intent::Cycle { group, to })
    }

    fn fresh(&mut self) -> Id {
        let id = Id(self.next_id);
        self.next_id += 1;
        id
    }

    fn group_of(&mut self, panes: Vec<PaneId>) -> Group {
        Group {
            id: self.fresh(),
            panes,
            active: 0,
        }
    }

    fn new_split(
        &mut self,
        orientation: Orientation,
        ratio: f32,
        first: Node,
        second: Node,
    ) -> Node {
        Node::Split(Split {
            id: self.fresh(),
            split: SplitPane::new()
                .orientation(orientation)
                .ratio(ratio)
                .min_first(self.min_pane)
                .min_second(self.min_pane),
            first: Box::new(first),
            second: Box::new(second),
        })
    }

    fn build(&mut self, tree: Tree, seen: &mut Vec<PaneId>) -> Option<Node> {
        match tree {
            Tree::Group(panes) => {
                let panes: Vec<PaneId> = panes
                    .into_iter()
                    .filter(|p| {
                        let new = !seen.contains(p);
                        if new {
                            seen.push(p.clone());
                        }
                        new
                    })
                    .collect();
                (!panes.is_empty()).then(|| Node::Group(self.group_of(panes)))
            }
            Tree::Split {
                orientation,
                ratio,
                first,
                second,
            } => match (self.build(*first, seen), self.build(*second, seen)) {
                (Some(a), Some(b)) => Some(self.new_split(orientation, ratio, a, b)),
                (one, other) => one.or(other),
            },
        }
    }

    fn for_each_split(&mut self, f: &mut impl FnMut(&mut Split)) {
        fn walk(node: &mut Node, f: &mut impl FnMut(&mut Split)) {
            if let Node::Split(s) = node {
                f(s);
                walk(&mut s.first, f);
                walk(&mut s.second, f);
            }
        }
        if let Some(root) = &mut self.root {
            walk(root, f);
        }
    }

    fn split_mut(&mut self, id: Id) -> Option<&mut Split> {
        fn walk(node: &mut Node, id: Id) -> Option<&mut Split> {
            let Node::Split(s) = node else {
                return None;
            };
            if s.id == id {
                return Some(s);
            }
            let Split { first, second, .. } = s;
            walk(first, id).or_else(|| walk(second, id))
        }
        walk(self.root.as_mut()?, id)
    }

    fn group_mut(&mut self, id: Id) -> Option<&mut Group> {
        fn walk(node: &mut Node, id: Id) -> Option<&mut Group> {
            match node {
                Node::Group(g) => (g.id == id).then_some(g),
                Node::Split(s) => match walk(&mut s.first, id) {
                    Some(found) => Some(found),
                    None => walk(&mut s.second, id),
                },
            }
        }
        if let Some(f) = self.floating.iter_mut().find(|f| f.group.id == id) {
            return Some(&mut f.group);
        }
        walk(self.root.as_mut()?, id)
    }

    /// A rectangle a floating panel may have: finite, and at least
    /// `min_pane` each way.
    fn sane_rect(&self, r: Rect) -> Option<Rect> {
        r.is_finite().then(|| {
            Rect::new(
                r.x,
                r.y,
                r.width.max(self.min_pane),
                r.height.max(self.min_pane),
            )
        })
    }

    /// Takes `pane` out of wherever it is, then drops emptied groups and
    /// collapses splits left with one side.
    fn take(&mut self, pane: &PaneId) -> Option<Location> {
        let at = self.find(pane)?;
        let group = self.group_mut(at.group)?;
        group.panes.remove(at.index);
        if group.active > at.index || group.active >= group.panes.len() {
            group.active = group.active.saturating_sub(1);
        }
        self.root = self.root.take().and_then(prune);
        self.floating.retain(|f| !f.group.panes.is_empty());
        Some(at)
    }

    /// Puts `pane`, already taken out, at `target`. Returns the group it
    /// went into.
    fn put(&mut self, pane: PaneId, target: Target) -> Option<Id> {
        match target {
            Target::Group {
                group,
                side: Side::Center,
            } => {
                let g = self.group_mut(group)?;
                g.panes.push(pane);
                g.active = g.panes.len() - 1;
                Some(group)
            }
            Target::Group { group, side } => {
                let (orientation, pane_first) = side.split()?;
                let new = self.group_of(vec![pane]);
                let id = new.id;
                let root = self.root.take()?;
                let mut placed = None;
                let root = self.replace_group(root, group, &mut |dock, old| {
                    let (a, b) = if pane_first {
                        (Node::Group(new.clone()), old)
                    } else {
                        (old, Node::Group(new.clone()))
                    };
                    placed = Some(id);
                    dock.new_split(orientation, 0.5, a, b)
                });
                self.root = Some(root);
                placed
            }
            Target::Edge(side) => {
                let new = Node::Group(self.group_of(vec![pane]));
                let id = match &new {
                    Node::Group(g) => g.id,
                    Node::Split(_) => return None,
                };
                self.root = Some(match (self.root.take(), side.split()) {
                    (None, _) => new,
                    (Some(old), Some((orientation, true))) => {
                        self.new_split(orientation, 0.25, new, old)
                    }
                    (Some(old), Some((orientation, false))) => {
                        self.new_split(orientation, 0.75, old, new)
                    }
                    (Some(old), None) => {
                        self.root = Some(old);
                        return None;
                    }
                });
                Some(id)
            }
        }
    }

    /// Replaces the docked group `id` with what `f` makes of it.
    fn replace_group(
        &mut self,
        node: Node,
        id: Id,
        f: &mut impl FnMut(&mut Dock, Node) -> Node,
    ) -> Node {
        match node {
            Node::Group(g) if g.id == id => f(self, Node::Group(g)),
            Node::Group(g) => Node::Group(g),
            Node::Split(mut s) => {
                s.first = Box::new(self.replace_group(*s.first, id, f));
                s.second = Box::new(self.replace_group(*s.second, id, f));
                Node::Split(s)
            }
        }
    }

    fn raise(&mut self, group: Id) -> bool {
        match self.floating.iter().position(|f| f.group.id == group) {
            Some(i) if i + 1 < self.floating.len() => {
                let f = self.floating.remove(i);
                self.floating.push(f);
                true
            }
            _ => false,
        }
    }

    fn dock_pane(&mut self, pane: PaneId, target: Target) -> Option<Change> {
        if !self.can_drop(&pane, target) {
            return None;
        }
        self.take(&pane)?;
        let group = self.put(pane.clone(), target)?;
        self.raise(group);
        Some(Change::Docked { pane, group })
    }

    fn float_pane(&mut self, pane: PaneId, rect: Rect) -> Option<Change> {
        let rect = self.sane_rect(rect)?;
        let at = self.find(&pane)?;
        // A floating group's only pane: floating it again moves the panel.
        if at.floating && self.group(at.group).is_some_and(|g| g.panes.len() == 1) {
            return self.apply(Intent::MoveFloating {
                group: at.group,
                rect,
            });
        }
        self.take(&pane)?;
        let group = self.group_of(vec![pane.clone()]);
        let id = group.id;
        self.floating.push(Floating { group, rect });
        Some(Change::Floated { pane, group: id })
    }
}

impl Dock {
    fn pointer_moved(&mut self, x: f32, y: f32, area: Rect) -> Option<Change> {
        if !(x.is_finite() && y.is_finite()) {
            return None;
        }
        if self.drag.is_some() {
            let layout = self.layout(area);
            let target = self.target_at(&layout, x, y);
            return self.apply(Intent::DragOver(target));
        }
        match self.pointer.as_mut()? {
            Pointer::Pressed { pane, origin } => {
                let (ox, oy) = *origin.get_or_insert((x, y));
                if (x - ox).hypot(y - oy) < SLOP {
                    return None;
                }
                let pane = pane.clone();
                self.pointer = None;
                self.apply(Intent::BeginDrag(pane));
                let layout = self.layout(area);
                let target = self.target_at(&layout, x, y);
                self.apply(Intent::DragOver(target));
                self.drag.clone().map(Change::Dragging)
            }
            Pointer::Panel {
                group,
                grip,
                start,
                origin,
            } => {
                let (ox, oy) = *origin.get_or_insert((x, y));
                let (dx, dy) = (x - ox, y - oy);
                let rect = match grip {
                    Grip::Move => Rect::new(start.x + dx, start.y + dy, start.width, start.height),
                    Grip::Resize => {
                        Rect::new(start.x, start.y, start.width + dx, start.height + dy)
                    }
                };
                let group = *group;
                self.apply(Intent::MoveFloating { group, rect })
            }
            Pointer::Divider(split) => {
                let split = *split;
                let layout = self.layout(area);
                let d = layout.dividers.iter().find(|d| d.split == split)?;
                let intent = split_pane::Intent::Resize {
                    first: d.first_at(x, y),
                    extent: d.extent,
                };
                self.apply(Intent::Divider { split, intent })
            }
        }
    }

    fn pointer_released(&mut self, x: f32, y: f32, area: Rect) -> Option<Change> {
        if let Some(drag) = &self.drag {
            // Where the pointer let go, a tab's height up and a little
            // left, so the panel's tab ends up under it.
            let size = match self.find(&drag.pane) {
                Some(at) if at.floating => self
                    .floating
                    .iter()
                    .find(|f| f.group.id == at.group)
                    .map(|f| (f.rect.width, f.rect.height)),
                _ => None,
            }
            .unwrap_or(self.float_size);
            let (x, y) = if x.is_finite() && y.is_finite() {
                (x, y)
            } else {
                (area.x, area.y)
            };
            self.pointer = None;
            return self.apply(Intent::Drop {
                float_at: Rect::new(x - 24.0, y - 16.0, size.0, size.1),
            });
        }
        match self.pointer.take()? {
            Pointer::Pressed { .. } | Pointer::Panel { .. } => Some(Change::DragEnded),
            Pointer::Divider(split) => {
                let change = self
                    .split_mut(split)?
                    .split
                    .apply(split_pane::Intent::Release)?;
                Some(Change::Divider { split, change })
            }
        }
    }
}

/// Drops empty groups and collapses splits with one side left.
fn prune(node: Node) -> Option<Node> {
    match node {
        Node::Group(g) if g.panes.is_empty() => None,
        Node::Group(g) => Some(Node::Group(g)),
        Node::Split(mut s) => match (prune(*s.first), prune(*s.second)) {
            (Some(a), Some(b)) => {
                s.first = Box::new(a);
                s.second = Box::new(b);
                Some(Node::Split(s))
            }
            (one, other) => one.or(other),
        },
    }
}

fn collect<'a>(node: &'a Node, out: &mut Vec<&'a Group>) {
    match node {
        Node::Group(g) => out.push(g),
        Node::Split(s) => {
            collect(&s.first, out);
            collect(&s.second, out);
        }
    }
}

/// What the user can do to a dock.
#[derive(Debug, Clone, PartialEq)]
pub enum Intent {
    /// Add a pane at `target`, or into the first docked group (or as the
    /// docked area, if it is empty). A pane already in the dock is
    /// activated instead.
    Open {
        /// The pane.
        pane: PaneId,
        /// Where; `None` for the first docked group.
        target: Option<Target>,
    },
    /// Show a pane's tab, raising its panel if it floats.
    Activate(PaneId),
    /// Take a pane out of the dock.
    Close(PaneId),
    /// Move a pane to `target`. See [`Dock::can_drop`] for what is
    /// refused.
    Dock {
        /// The pane.
        pane: PaneId,
        /// Where.
        target: Target,
    },
    /// Move a pane into a new floating panel at `rect`, on top. For the
    /// only pane of a floating panel, moves the panel.
    Float {
        /// The pane.
        pane: PaneId,
        /// Where it floats.
        rect: Rect,
    },
    /// Move or resize a floating panel. Each side is kept at least
    /// [`Dock::min_pane`].
    MoveFloating {
        /// The floating group.
        group: Id,
        /// Its new rectangle.
        rect: Rect,
    },
    /// Bring a floating panel to the top.
    Raise(Id),
    /// Move a pane's tab to `index` within its group.
    Reorder {
        /// The pane.
        pane: PaneId,
        /// Its new index, clamped to the group.
        index: usize,
    },
    /// Move the active tab of a group.
    Cycle {
        /// The group.
        group: Id,
        /// Where to.
        to: Move,
    },
    /// Something done to a split's divider: grab, resize, release,
    /// cancel. The split pane's own rules apply.
    Divider {
        /// The split.
        split: Id,
        /// What was done.
        intent: split_pane::Intent,
    },
    /// Pick a tab up to drag it.
    BeginDrag(PaneId),
    /// The pointer is over `target` during a drag, or over nothing that
    /// takes a drop. Invalid targets are recorded as nothing.
    DragOver(Option<Target>),
    /// Let go: docks the dragged pane at the target it is over, or floats
    /// it at `float_at` if none.
    Drop {
        /// Where the pane floats if it is not over a target.
        float_at: Rect,
    },
    /// Stop any drag without moving anything: a tab drag ends, a
    /// grabbed panel goes back where it was, a grabbed divider too.
    CancelDrag,
    /// The pointer went down on a tab: shows it, and starts what becomes
    /// a drag if the pointer moves [`SLOP`] pixels before it is released.
    PressTab(PaneId),
    /// The pointer went down on a floating panel's tab strip
    /// ([`Grip::Move`]) or its resize handle ([`Grip::Resize`]).
    GrabPanel {
        /// The panel's group.
        group: Id,
        /// What part of it.
        grip: Grip,
    },
    /// The pointer went down on a divider.
    GrabDivider(Id),
    /// The pointer is at `(x, y)`, in the coordinates of `area`, the
    /// rectangle the dock is drawn in. Carries on whatever gesture is
    /// under way.
    PointerMoved {
        /// Pointer x.
        x: f32,
        /// Pointer y.
        y: f32,
        /// Where the dock is drawn.
        area: Rect,
    },
    /// The pointer was released at `(x, y)`. Finishes the gesture: a
    /// press that never moved was a click; a tab drag drops.
    PointerReleased {
        /// Pointer x.
        x: f32,
        /// Pointer y.
        y: f32,
        /// Where the dock is drawn.
        area: Rect,
    },
}

/// What can happen to a dock.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// A pane was added.
    Opened {
        /// The pane.
        pane: PaneId,
        /// The group it is in.
        group: Id,
    },
    /// A pane's tab is now shown.
    Activated(PaneId),
    /// A pane was taken out.
    Closed(PaneId),
    /// A pane moved into, or beside, a docked or floating group.
    Docked {
        /// The pane.
        pane: PaneId,
        /// The group it is now in.
        group: Id,
    },
    /// A pane moved into a new floating panel.
    Floated {
        /// The pane.
        pane: PaneId,
        /// The panel's group.
        group: Id,
    },
    /// A floating panel moved, was resized, or was raised.
    FloatingMoved(Id),
    /// A tab moved within its group.
    Reordered(PaneId),
    /// Something happened to a divider.
    Divider {
        /// The split.
        split: Id,
        /// What the split pane reported.
        change: split_pane::Change,
    },
    /// A drag started, or the target under it changed.
    Dragging(Drag),
    /// A drag or other pointer gesture ended without moving anything,
    /// or a panel drag ended where the panel already is.
    DragEnded,
}

impl Component for Dock {
    const NAME: &'static str = "dock";
    type Intent = Intent;
    type Change = Change;

    fn apply(&mut self, intent: Intent) -> Option<Change> {
        match intent {
            Intent::Open { pane, target } => {
                if self.find(&pane).is_some() {
                    return self.apply(Intent::Activate(pane));
                }
                let target = match target {
                    Some(t) => t,
                    None => match self.groups().next() {
                        Some((g, false)) => Target::Group {
                            group: g.id,
                            side: Side::Center,
                        },
                        _ => Target::Edge(Side::Center),
                    },
                };
                // A target is checked as though the pane were already
                // somewhere else.
                let valid = match target {
                    Target::Group { group, side } => self
                        .groups()
                        .find(|(g, _)| g.id == group)
                        .is_some_and(|(_, floating)| !floating || side == Side::Center),
                    Target::Edge(side) => self.root.is_none() || side != Side::Center,
                };
                if !valid {
                    return None;
                }
                let group = self.put(pane.clone(), target)?;
                self.raise(group);
                Some(Change::Opened { pane, group })
            }
            Intent::Activate(pane) => {
                let at = self.find(&pane)?;
                let raised = self.raise(at.group);
                let g = self.group_mut(at.group)?;
                if g.active == at.index && !raised {
                    return None;
                }
                g.active = at.index;
                Some(Change::Activated(pane))
            }
            Intent::Close(pane) => {
                self.take(&pane)?;
                if self.is_dragging(&pane) {
                    self.drag = None;
                }
                if matches!(&self.pointer, Some(Pointer::Pressed { pane: p, .. }) if *p == pane) {
                    self.pointer = None;
                }
                Some(Change::Closed(pane))
            }
            Intent::Dock { pane, target } => self.dock_pane(pane, target),
            Intent::Float { pane, rect } => self.float_pane(pane, rect),
            Intent::MoveFloating { group, rect } => {
                let rect = self.sane_rect(rect)?;
                let raised = self.raise(group);
                let f = self.floating.iter_mut().find(|f| f.group.id == group)?;
                if f.rect == rect && !raised {
                    return None;
                }
                f.rect = rect;
                Some(Change::FloatingMoved(group))
            }
            Intent::Raise(group) => self.raise(group).then_some(Change::FloatingMoved(group)),
            Intent::Reorder { pane, index } => {
                let at = self.find(&pane)?;
                let g = self.group_mut(at.group)?;
                let index = index.min(g.panes.len() - 1);
                if index == at.index {
                    return None;
                }
                let active = g.panes.get(g.active).cloned();
                let p = g.panes.remove(at.index);
                g.panes.insert(index, p);
                if let Some(active) = active {
                    g.active = g.panes.iter().position(|p| *p == active).unwrap_or(0);
                }
                Some(Change::Reordered(pane))
            }
            Intent::Cycle { group, to } => {
                let g = self.group_mut(group)?;
                let next = nav::step(Some(g.active), g.panes.len(), to, Ends::Wrap, |_| false)?;
                g.active = next;
                let pane = g.panes.get(next)?.clone();
                Some(Change::Activated(pane))
            }
            Intent::Divider { split, intent } => {
                let s = self.split_mut(split)?;
                let change = s.split.apply(intent)?;
                Some(Change::Divider { split, change })
            }
            Intent::BeginDrag(pane) => {
                if self.find(&pane).is_none() || self.is_dragging(&pane) {
                    return None;
                }
                let drag = Drag { pane, over: None };
                self.drag = Some(drag.clone());
                Some(Change::Dragging(drag))
            }
            Intent::DragOver(target) => {
                let drag = self.drag.as_ref()?;
                let over = target.filter(|t| self.can_drop(&drag.pane, *t));
                if over == drag.over {
                    return None;
                }
                let drag = Drag {
                    pane: drag.pane.clone(),
                    over,
                };
                self.drag = Some(drag.clone());
                Some(Change::Dragging(drag))
            }
            Intent::Drop { float_at } => {
                let drag = self.drag.take()?;
                let moved = match drag.over {
                    Some(target) => self.dock_pane(drag.pane, target),
                    None => self.float_pane(drag.pane, float_at),
                };
                moved.or(Some(Change::DragEnded))
            }
            Intent::CancelDrag => {
                let dragged = self.drag.take().is_some();
                let put_back = match self.pointer.take() {
                    Some(Pointer::Panel { group, start, .. }) => {
                        if let Some(f) = self.floating.iter_mut().find(|f| f.group.id == group) {
                            f.rect = start;
                        }
                        true
                    }
                    Some(Pointer::Divider(split)) => {
                        if let Some(s) = self.split_mut(split) {
                            s.split.apply(split_pane::Intent::Cancel);
                        }
                        true
                    }
                    Some(Pointer::Pressed { .. }) => true,
                    None => false,
                };
                (dragged || put_back).then_some(Change::DragEnded)
            }
            Intent::PressTab(pane) => {
                self.find(&pane)?;
                self.drag = None;
                self.pointer = Some(Pointer::Pressed {
                    pane: pane.clone(),
                    origin: None,
                });
                self.apply(Intent::Activate(pane.clone()))
                    .or(Some(Change::Activated(pane)))
            }
            Intent::GrabPanel { group, grip } => {
                self.raise(group);
                let start = self.floating.iter().find(|f| f.group.id == group)?.rect;
                self.pointer = Some(Pointer::Panel {
                    group,
                    grip,
                    start,
                    origin: None,
                });
                Some(Change::FloatingMoved(group))
            }
            Intent::GrabDivider(split) => {
                let change = self
                    .split_mut(split)?
                    .split
                    .apply(split_pane::Intent::Grab)?;
                self.pointer = Some(Pointer::Divider(split));
                Some(Change::Divider { split, change })
            }
            Intent::PointerMoved { x, y, area } => self.pointer_moved(x, y, area),
            Intent::PointerReleased { x, y, area } => self.pointer_released(x, y, area),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn p(s: &str) -> PaneId {
        s.into()
    }

    fn workspace() -> Dock {
        Dock::new(Tree::split(
            Orientation::Horizontal,
            0.25,
            Tree::group(["files"]),
            Tree::group(["editor", "preview"]),
        ))
    }

    fn gid(dock: &Dock, pane: &str) -> Id {
        dock.find(&p(pane)).unwrap().group
    }

    fn shape(dock: &Dock) -> String {
        fn node(n: &Node) -> String {
            match n {
                Node::Group(g) => format!(
                    "[{}]",
                    g.panes
                        .iter()
                        .map(PaneId::as_str)
                        .collect::<Vec<_>>()
                        .join(",")
                ),
                Node::Split(s) => {
                    let o = match s.split.orientation {
                        Orientation::Horizontal => "H",
                        Orientation::Vertical => "V",
                    };
                    format!("{o}({} {})", node(&s.first), node(&s.second))
                }
            }
        }
        let mut out = dock.root.as_ref().map_or("-".to_owned(), node);
        for f in &dock.floating {
            out.push_str(&format!(" ~{}", node(&Node::Group(f.group.clone()))));
        }
        out
    }

    #[test]
    fn building_drops_duplicates_and_empty_parts() {
        let dock = Dock::new(Tree::split(
            Orientation::Vertical,
            0.5,
            Tree::group(["a"]),
            Tree::split(
                Orientation::Horizontal,
                0.5,
                Tree::group(["a"]),
                Tree::group(["b"]),
            ),
        ));
        assert_eq!(shape(&dock), "V([a] [b])");
    }

    #[test]
    fn docking_beside_a_group_splits_it() {
        let mut dock = workspace();
        let editor = gid(&dock, "editor");
        dock.apply(Intent::Dock {
            pane: p("preview"),
            target: Target::Group {
                group: editor,
                side: Side::Bottom,
            },
        })
        .unwrap();
        assert_eq!(shape(&dock), "H([files] V([editor] [preview]))");
    }

    #[test]
    fn moving_a_groups_last_pane_collapses_its_split() {
        let mut dock = workspace();
        let editor = gid(&dock, "editor");
        let change = dock.apply(Intent::Dock {
            pane: p("files"),
            target: Target::Group {
                group: editor,
                side: Side::Center,
            },
        });
        assert_eq!(
            change,
            Some(Change::Docked {
                pane: p("files"),
                group: editor
            })
        );
        assert_eq!(shape(&dock), "[editor,preview,files]");
        assert_eq!(dock.group(editor).unwrap().active_pane(), Some(&p("files")));
    }

    #[test]
    fn moves_that_change_nothing_are_refused() {
        let mut dock = workspace();
        let files = gid(&dock, "files");
        let editor = gid(&dock, "editor");
        let refused = [
            // A group's only pane, beside or into its own group.
            (
                p("files"),
                Target::Group {
                    group: files,
                    side: Side::Left,
                },
            ),
            (
                p("files"),
                Target::Group {
                    group: files,
                    side: Side::Center,
                },
            ),
            // Into the group it is already in.
            (
                p("editor"),
                Target::Group {
                    group: editor,
                    side: Side::Center,
                },
            ),
            // Nothing to move, or nowhere to put it.
            (p("nope"), Target::Edge(Side::Left)),
            (
                p("files"),
                Target::Group {
                    group: Id(999),
                    side: Side::Center,
                },
            ),
        ];
        for (pane, target) in refused {
            assert_eq!(
                dock.apply(Intent::Dock { pane, target }),
                None,
                "{target:?}"
            );
        }
        assert_eq!(shape(&dock), "H([files] [editor,preview])");
    }

    #[test]
    fn edges_make_sidebars_of_a_quarter() {
        let mut dock = workspace();
        dock.apply(Intent::Dock {
            pane: p("preview"),
            target: Target::Edge(Side::Bottom),
        })
        .unwrap();
        assert_eq!(shape(&dock), "V(H([files] [editor]) [preview])");
        match &dock.root {
            Some(Node::Split(s)) => assert_eq!(s.split.ratio, 0.75),
            other => panic!("{other:?}"),
        }
        assert!(!dock.can_drop(&p("files"), Target::Edge(Side::Center)));
    }

    #[test]
    fn floating_and_docking_back() {
        let mut dock = workspace();
        let rect = Rect::new(100.0, 100.0, 300.0, 200.0);
        let change = dock
            .apply(Intent::Float {
                pane: p("preview"),
                rect,
            })
            .unwrap();
        let Change::Floated { group, .. } = change else {
            panic!("{change:?}")
        };
        assert_eq!(shape(&dock), "H([files] [editor]) ~[preview]");
        assert_eq!(dock.floating[0].rect, rect);

        // Floating the only pane of a panel again just moves the panel.
        let moved = Rect::new(0.0, 0.0, 300.0, 200.0);
        assert_eq!(
            dock.apply(Intent::Float {
                pane: p("preview"),
                rect: moved
            }),
            Some(Change::FloatingMoved(group))
        );
        assert_eq!(dock.floating.len(), 1);

        // Into a floating panel only as a tab.
        assert!(!dock.can_drop(
            &p("files"),
            Target::Group {
                group,
                side: Side::Left
            }
        ));
        dock.apply(Intent::Dock {
            pane: p("files"),
            target: Target::Group {
                group,
                side: Side::Center,
            },
        })
        .unwrap();
        assert_eq!(shape(&dock), "[editor] ~[preview,files]");

        let editor = gid(&dock, "editor");
        dock.apply(Intent::Dock {
            pane: p("preview"),
            target: Target::Group {
                group: editor,
                side: Side::Left,
            },
        })
        .unwrap();
        dock.apply(Intent::Dock {
            pane: p("files"),
            target: Target::Edge(Side::Left),
        })
        .unwrap();
        assert_eq!(shape(&dock), "H([files] H([preview] [editor]))");
        assert!(dock.floating.is_empty());
    }

    #[test]
    fn floating_panels_keep_a_minimum_size_and_refuse_nonsense() {
        let mut dock = workspace().min_pane(50.0);
        dock.apply(Intent::Float {
            pane: p("files"),
            rect: Rect::new(0.0, 0.0, 10.0, 10.0),
        })
        .unwrap();
        assert_eq!(dock.floating[0].rect, Rect::new(0.0, 0.0, 50.0, 50.0));
        assert_eq!(
            dock.apply(Intent::Float {
                pane: p("editor"),
                rect: Rect::new(f32::NAN, 0.0, 10.0, 10.0)
            }),
            None
        );
    }

    #[test]
    fn activating_a_floating_pane_raises_its_panel() {
        let mut dock = workspace()
            .with_floating(["a"], Rect::new(0.0, 0.0, 100.0, 100.0))
            .with_floating(["b"], Rect::new(0.0, 0.0, 100.0, 100.0));
        assert_eq!(
            dock.apply(Intent::Activate(p("a"))),
            Some(Change::Activated(p("a")))
        );
        assert_eq!(dock.floating.last().unwrap().group.panes, vec![p("a")]);
        assert_eq!(dock.apply(Intent::Activate(p("a"))), None);
    }

    #[test]
    fn closing_keeps_the_active_tab_where_it_can() {
        let mut dock = Dock::new(Tree::group(["a", "b", "c"]));
        let g = gid(&dock, "a");
        dock.apply(Intent::Activate(p("c"))).unwrap();
        dock.apply(Intent::Close(p("a"))).unwrap();
        assert_eq!(dock.group(g).unwrap().active_pane(), Some(&p("c")));
        dock.apply(Intent::Close(p("c"))).unwrap();
        assert_eq!(dock.group(g).unwrap().active_pane(), Some(&p("b")));
        dock.apply(Intent::Close(p("b"))).unwrap();
        assert_eq!(dock.root, None);
        assert_eq!(dock.apply(Intent::Close(p("b"))), None);
    }

    #[test]
    fn opening_goes_to_the_first_group_or_an_empty_dock() {
        let mut dock = Dock::default();
        let Some(Change::Opened { group, .. }) = dock.apply(Intent::Open {
            pane: p("a"),
            target: None,
        }) else {
            panic!()
        };
        dock.apply(Intent::Open {
            pane: p("b"),
            target: None,
        })
        .unwrap();
        assert_eq!(shape(&dock), "[a,b]");
        assert_eq!(gid(&dock, "b"), group);
        // Opening what is open shows it.
        assert_eq!(
            dock.apply(Intent::Open {
                pane: p("a"),
                target: None
            }),
            Some(Change::Activated(p("a")))
        );
        assert_eq!(
            dock.apply(Intent::Open {
                pane: p("c"),
                target: Some(Target::Edge(Side::Right))
            }),
            Some(Change::Opened {
                pane: p("c"),
                group: gid(&dock, "c")
            })
        );
        assert_eq!(shape(&dock), "H([a,b] [c])");
    }

    #[test]
    fn reorder_keeps_the_active_pane_active() {
        let mut dock = Dock::new(Tree::group(["a", "b", "c"]));
        let g = gid(&dock, "a");
        dock.apply(Intent::Reorder {
            pane: p("a"),
            index: 9,
        })
        .unwrap();
        assert_eq!(dock.group(g).unwrap().panes, vec![p("b"), p("c"), p("a")]);
        assert_eq!(dock.group(g).unwrap().active_pane(), Some(&p("a")));
        assert_eq!(
            dock.apply(Intent::Reorder {
                pane: p("a"),
                index: 2
            }),
            None
        );
    }

    #[test]
    fn cycling_wraps() {
        let mut dock = Dock::new(Tree::group(["a", "b"]));
        let g = gid(&dock, "a");
        assert_eq!(
            dock.apply(Intent::Cycle {
                group: g,
                to: Move::Prev
            }),
            Some(Change::Activated(p("b")))
        );
        assert_eq!(
            dock.apply(Intent::Cycle {
                group: g,
                to: Move::Next
            }),
            Some(Change::Activated(p("a")))
        );
    }

    #[test]
    fn dividers_follow_split_pane_rules() {
        let mut dock = workspace().min_pane(100.0);
        let Some(Node::Split(s)) = &dock.root else {
            panic!()
        };
        let split = s.id;
        dock.apply(Intent::Divider {
            split,
            intent: split_pane::Intent::Grab,
        })
        .unwrap();
        let change = dock
            .apply(Intent::Divider {
                split,
                intent: split_pane::Intent::Resize {
                    first: 10.0,
                    extent: 1000.0,
                },
            })
            .unwrap();
        assert_eq!(
            change,
            Change::Divider {
                split,
                change: split_pane::Change::Resized(0.1)
            }
        );
        assert_eq!(
            dock.apply(Intent::Divider {
                split,
                intent: split_pane::Intent::Cancel
            }),
            Some(Change::Divider {
                split,
                change: split_pane::Change::Resized(0.25)
            })
        );
    }

    #[test]
    fn a_drag_records_only_valid_targets_and_drops_there() {
        let mut dock = workspace();
        let files = gid(&dock, "files");
        let editor = gid(&dock, "editor");
        dock.apply(Intent::BeginDrag(p("files"))).unwrap();
        assert_eq!(
            dock.apply(Intent::DragOver(Some(Target::Group {
                group: files,
                side: Side::Left
            }))),
            None,
            "own lone group: recorded as nothing, which it already was"
        );
        let over = Target::Group {
            group: editor,
            side: Side::Top,
        };
        assert!(matches!(
            dock.apply(Intent::DragOver(Some(over))),
            Some(Change::Dragging(_))
        ));
        dock.apply(Intent::Drop {
            float_at: Rect::default(),
        })
        .unwrap();
        assert_eq!(shape(&dock), "V([files] [editor,preview])");
        assert_eq!(dock.drag, None);
    }

    #[test]
    fn a_drop_over_nothing_floats_and_escape_cancels() {
        let mut dock = workspace();
        dock.apply(Intent::BeginDrag(p("preview"))).unwrap();
        let g = gid(&dock, "editor");
        assert_eq!(dock.on_key(g, Key::Escape), Some(Intent::CancelDrag));
        assert_eq!(dock.apply(Intent::CancelDrag), Some(Change::DragEnded));
        assert_eq!(shape(&dock), "H([files] [editor,preview])");

        dock.apply(Intent::BeginDrag(p("preview"))).unwrap();
        let change = dock.apply(Intent::Drop {
            float_at: Rect::new(5.0, 5.0, 200.0, 100.0),
        });
        assert!(matches!(change, Some(Change::Floated { .. })));
        assert_eq!(shape(&dock), "H([files] [editor]) ~[preview]");
    }

    #[test]
    fn closing_the_dragged_pane_ends_the_drag() {
        let mut dock = workspace();
        dock.apply(Intent::BeginDrag(p("files"))).unwrap();
        dock.apply(Intent::Close(p("files"))).unwrap();
        assert_eq!(dock.drag, None);
    }

    #[test]
    fn ids_are_never_reused() {
        let mut dock = Dock::new(Tree::group(["a", "b"]));
        let first = gid(&dock, "a");
        dock.apply(Intent::Float {
            pane: p("b"),
            rect: Rect::new(0.0, 0.0, 100.0, 100.0),
        })
        .unwrap();
        dock.apply(Intent::Close(p("a"))).unwrap();
        dock.apply(Intent::Open {
            pane: p("c"),
            target: None,
        })
        .unwrap();
        assert_ne!(gid(&dock, "c"), first);
    }

    const AREA: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);

    fn moved(x: f32, y: f32) -> Intent {
        Intent::PointerMoved { x, y, area: AREA }
    }

    fn released(x: f32, y: f32) -> Intent {
        Intent::PointerReleased { x, y, area: AREA }
    }

    #[test]
    fn a_press_that_does_not_move_is_a_click() {
        let mut dock = workspace();
        assert_eq!(
            dock.apply(Intent::PressTab(p("preview"))),
            Some(Change::Activated(p("preview")))
        );
        assert_eq!(dock.apply(moved(500.0, 20.0)), None);
        assert_eq!(dock.apply(moved(502.0, 21.0)), None, "inside the slop");
        assert_eq!(dock.apply(released(502.0, 21.0)), Some(Change::DragEnded));
        assert!(!dock.is_tracking());
        assert_eq!(shape(&dock), "H([files] [editor,preview])");
    }

    #[test]
    fn a_press_that_moves_becomes_a_drag_and_drops_on_a_target() {
        let mut dock = workspace();
        dock.apply(Intent::PressTab(p("preview")));
        dock.apply(moved(500.0, 20.0));
        let change = dock.apply(moved(5.0, 300.0)).unwrap();
        assert_eq!(
            change,
            Change::Dragging(Drag {
                pane: p("preview"),
                over: Some(Target::Edge(Side::Left))
            })
        );
        assert!(matches!(
            dock.apply(released(5.0, 300.0)),
            Some(Change::Docked { .. })
        ));
        assert_eq!(shape(&dock), "H([preview] H([files] [editor]))");
        assert!(!dock.is_tracking());
    }

    #[test]
    fn a_drag_released_over_nothing_floats_under_the_pointer() {
        let mut dock = workspace();
        let files = gid(&dock, "files");
        dock.apply(Intent::PressTab(p("files")));
        dock.apply(moved(10.0, 10.0));
        dock.apply(moved(100.0, 300.0)); // over its own lone group
        assert_eq!(dock.drag.as_ref().unwrap().over, None);
        dock.apply(released(100.0, 300.0)).unwrap();
        let f = &dock.floating[0];
        assert_ne!(f.group.id, files);
        assert_eq!(f.rect, Rect::new(76.0, 284.0, 360.0, 260.0));
    }

    #[test]
    fn a_grabbed_panel_follows_the_pointer_and_cancel_puts_it_back() {
        let start = Rect::new(100.0, 100.0, 300.0, 200.0);
        let mut dock = workspace().with_floating(["tool"], start);
        let tool = gid(&dock, "tool");
        dock.apply(Intent::GrabPanel {
            group: tool,
            grip: Grip::Move,
        });
        dock.apply(moved(150.0, 110.0));
        dock.apply(moved(200.0, 150.0));
        assert_eq!(dock.floating[0].rect, Rect::new(150.0, 140.0, 300.0, 200.0));
        assert_eq!(dock.on_key(tool, Key::Escape), Some(Intent::CancelDrag));
        assert_eq!(dock.apply(Intent::CancelDrag), Some(Change::DragEnded));
        assert_eq!(dock.floating[0].rect, start);

        dock.apply(Intent::GrabPanel {
            group: tool,
            grip: Grip::Resize,
        });
        dock.apply(moved(400.0, 300.0));
        dock.apply(moved(380.0, 250.0));
        dock.apply(released(380.0, 250.0));
        assert_eq!(dock.floating[0].rect, Rect::new(100.0, 100.0, 280.0, 150.0));
        assert!(!dock.is_tracking());
    }

    #[test]
    fn a_grabbed_divider_follows_the_pointer() {
        let mut dock = workspace().divider(0.0);
        let Some(Node::Split(s)) = &dock.root else {
            panic!()
        };
        let split = s.id;
        assert!(matches!(
            dock.apply(Intent::GrabDivider(split)),
            Some(Change::Divider { .. })
        ));
        assert_eq!(
            dock.apply(moved(500.0, 10.0)),
            Some(Change::Divider {
                split,
                change: split_pane::Change::Resized(0.5)
            })
        );
        assert_eq!(
            dock.apply(released(500.0, 10.0)),
            Some(Change::Divider {
                split,
                change: split_pane::Change::Released(0.5)
            })
        );
        assert!(!dock.is_tracking());
    }

    #[test]
    fn pointer_events_with_no_gesture_change_nothing() {
        let mut dock = workspace();
        assert_eq!(dock.apply(moved(1.0, 1.0)), None);
        assert_eq!(dock.apply(released(1.0, 1.0)), None);
        assert_eq!(dock.apply(Intent::CancelDrag), None);
        assert_eq!(dock.apply(Intent::PressTab(p("nope"))), None);
    }
}
