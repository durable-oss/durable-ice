//! A headless outliner: a tree of text nodes, edited in place and
//! reorganized from the keyboard or by dragging.
//!
//! The model is a forest of [`Node`]s, each with text, children, a
//! collapsed flag and an optional checkbox. On top of plain text edits it
//! does the operations an outliner is made of:
//!
//! - **indent** a node under its previous sibling, and **outdent** it to
//!   follow its parent;
//! - **move** it up or down among its siblings, or anywhere by dragging;
//! - **split** it at the caret (Enter), and **merge** it into the row
//!   above (Backspace at its start);
//! - **insert**, **delete**, **check** and **collapse**.
//!
//! Every edit that changes the outline's content reports
//! [`Change::Edited`], so an app knows when there is something to save.
//! Collapsing reports [`Change::Collapsed`] instead: whether that is
//! content or a viewing preference is the app's call.
//!
//! # Rows
//!
//! What a toolkit draws is [`Outline::rows`]: the visible nodes in
//! reading order, each with its depth. Focus and keyboard movement work
//! on rows, so a collapsed node's children are skipped.
//!
//! # Carets
//!
//! A caret is a count of Unicode scalar values (Rust `char`s) into a
//! node's text, not bytes or UTF-16 units; an adapter converts from its
//! toolkit's offsets. The model keeps one [`Outline::caret`] beside the
//! focus, so after a split or merge the adapter knows where to put the
//! text cursor.
//!
//! # Keys
//!
//! [`Outline::on_key`] is the tree-view part of the keyboard, for when no
//! text is being edited: the arrows move focus (Left collapses or goes to
//! the parent, Right expands or goes to the first child, as in the
//! WAI-ARIA tree view), Home and End go to the first and last row, Space
//! toggles a checkbox and Escape cancels a drag. Editing keys (Enter to
//! split, Backspace to merge, Tab to indent) arrive while a text field
//! has focus, which only the adapter knows; it sends those intents
//! directly.
//!
//! Styled under `outline` (the whole tree) and [`ROW`] (each row:
//! `focus` when focused, `checked` when its checkbox is checked,
//! `pressed` while dragged).
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_outline::{Change, Edit, Intent, Node, Outline};
//! use durable_ice_core::Component;
//!
//! let mut o = Outline::new([Node::new("n1", "Plan"), Node::new("n2", "Ship it")]);
//!
//! // Tab on "Ship it" makes it a child of "Plan".
//! assert_eq!(
//!     o.apply(Intent::Indent("n2".into())),
//!     Some(Change::Edited(Edit::Indented("n2".into())))
//! );
//! assert_eq!(o.nodes[0].children[0].text, "Ship it");
//!
//! // Enter after "Ship" splits it, and the new node gets a fresh id.
//! o.apply(Intent::Split { id: "n2".into(), at: 4 });
//! let rows: Vec<_> = o.rows().iter().map(|r| (r.text.to_string(), r.depth)).collect();
//! assert_eq!(rows, [("Plan".into(), 0), ("Ship".into(), 1), (" it".into(), 1)]);
//! assert_eq!(o.focus.as_deref(), Some("n3"));
//! ```

#![forbid(unsafe_code)]

use std::collections::HashSet;

use durable_ice_core::{Component, Key};

/// The style name of a row.
pub const ROW: &str = "outline-row";

/// One node of the outline.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Node {
    /// The node's id, unique in the outline.
    pub id: String,
    /// Its text.
    pub text: String,
    /// Whether its children are hidden.
    pub collapsed: bool,
    /// Its checkbox: `None` for a node without one.
    pub checked: Option<bool>,
    /// Whether something other than the user decides `checked`: a node
    /// mirroring a linked task's status, say. Toggling it is refused.
    pub check_locked: bool,
    /// Its children, in order.
    pub children: Vec<Node>,
}

impl Node {
    /// A node with no children and no checkbox.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_outline::Node;
    /// let n = Node::new("n1", "Groceries").child(Node::new("n2", "Milk").checked(Some(false)));
    /// assert_eq!(n.children[0].checked, Some(false));
    /// ```
    pub fn new(id: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            text: text.into(),
            ..Self::default()
        }
    }

    /// Adds a child at the end.
    #[must_use]
    pub fn child(mut self, child: Node) -> Self {
        self.children.push(child);
        self
    }

    /// Sets the checkbox.
    #[must_use]
    pub fn checked(mut self, checked: Option<bool>) -> Self {
        self.checked = checked;
        self
    }

    /// Sets whether the children are hidden.
    #[must_use]
    pub fn collapsed(mut self, collapsed: bool) -> Self {
        self.collapsed = collapsed;
        self
    }

    /// How many levels the subtree under this node goes down: 0 for a
    /// leaf.
    fn height(&self) -> usize {
        self.children
            .iter()
            .map(|c| c.height() + 1)
            .max()
            .unwrap_or(0)
    }

    fn contains(&self, id: &str) -> bool {
        self.id == id || self.children.iter().any(|c| c.contains(id))
    }
}

/// A visible node, as drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row<'a> {
    /// The node.
    pub node: &'a Node,
    /// The node's id.
    pub id: &'a str,
    /// Its text.
    pub text: &'a str,
    /// How deep it is: 0 for a top-level node.
    pub depth: usize,
    /// Its parent's id; `None` at the top level.
    pub parent: Option<&'a str>,
    /// Its index among its parent's children.
    pub index: usize,
}

/// Where over a row the pointer is, for [`Intent::DragOverRow`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Zone {
    /// Its top edge: drop above it, as its sibling.
    Before,
    /// Its middle: drop inside it, as its last child.
    Inside,
    /// Its bottom edge: drop below it. With its children showing, that
    /// is above its first child, so the drop lands where it is drawn.
    After,
}

/// A place in the outline: under `parent` (or at the top level for
/// `None`), at `index` among its children.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub struct Place {
    /// The parent's id; `None` for the top level.
    pub parent: Option<String>,
    /// The index among the parent's children, counted after the moving
    /// node is taken out.
    pub index: usize,
}

impl Place {
    /// Index `index` under `parent`.
    #[must_use]
    pub fn new(parent: Option<&str>, index: usize) -> Self {
        Self {
            parent: parent.map(str::to_owned),
            index,
        }
    }
}

/// A node that is being dragged.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drag {
    /// The node's id.
    pub id: String,
    /// Where it would go if dropped now; `None` over nothing that takes
    /// it.
    pub target: Option<Place>,
}

/// Which way the keyboard moves focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// The row above.
    Up,
    /// The row below.
    Down,
    /// Collapse the focused node, or go to its parent.
    Left,
    /// Expand the focused node, or go to its first child.
    Right,
    /// The first row.
    First,
    /// The last row.
    Last,
}

/// An outline's model.
///
/// The fields are public so an app can read them to draw and set them
/// from code. A `focus` naming no node is tolerated and treated as no
/// focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outline {
    /// The top-level nodes.
    pub nodes: Vec<Node>,
    /// The focused node's id.
    pub focus: Option<String>,
    /// Where the text cursor belongs in the focused node, in `char`s.
    pub caret: Option<usize>,
    /// The node being dragged, if any.
    pub drag: Option<Drag>,
    /// Whether content can change. A read-only outline still focuses,
    /// collapses and expands.
    pub editable: bool,
    /// The deepest a node may be, 0 being the top level. Indents and
    /// moves that would put any node deeper are refused.
    pub max_depth: usize,
    /// What new node ids start with; a number follows.
    pub id_prefix: String,
    /// Whether the outline refuses every intent but cancelling a drag.
    pub disabled: bool,
}

impl Default for Outline {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            focus: None,
            caret: None,
            drag: None,
            editable: true,
            max_depth: 32,
            id_prefix: "n".into(),
            disabled: false,
        }
    }
}

/// A node's position: the indices from the top level down.
type Path = Vec<usize>;

impl Outline {
    /// An editable outline of `nodes`.
    pub fn new(nodes: impl IntoIterator<Item = Node>) -> Self {
        Self {
            nodes: nodes.into_iter().collect(),
            ..Self::default()
        }
    }

    /// Sets whether content can change.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_outline::{Intent, Node, Outline};
    /// use durable_ice_core::Component;
    /// let mut o = Outline::new([Node::new("n1", "a")]).editable(false);
    /// assert_eq!(o.apply(Intent::Delete("n1".into())), None);
    /// ```
    #[must_use]
    pub fn editable(mut self, editable: bool) -> Self {
        self.editable = editable;
        self
    }

    /// Sets the deepest a node may be.
    #[must_use]
    pub fn max_depth(mut self, max_depth: usize) -> Self {
        self.max_depth = max_depth;
        self
    }

    /// The node with id `id`.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Node> {
        self.path_of(id).and_then(|p| self.at(&p))
    }

    /// The visible nodes in reading order: a collapsed node's children
    /// are left out.
    #[must_use]
    pub fn rows(&self) -> Vec<Row<'_>> {
        fn walk<'a>(
            nodes: &'a [Node],
            parent: Option<&'a str>,
            depth: usize,
            out: &mut Vec<Row<'a>>,
        ) {
            for (index, node) in nodes.iter().enumerate() {
                out.push(Row {
                    node,
                    id: &node.id,
                    text: &node.text,
                    depth,
                    parent,
                    index,
                });
                if !node.collapsed {
                    walk(&node.children, Some(&node.id), depth + 1, out);
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.nodes, None, 0, &mut out);
        out
    }

    /// The parent of `id`: `Some(None)` for a top-level node, `None` for
    /// no such node.
    #[must_use]
    pub fn parent_of(&self, id: &str) -> Option<Option<&str>> {
        let path = self.path_of(id)?;
        Some(match path.len() {
            1 => None,
            n => self.at(&path[..n - 1]).map(|p| p.id.as_str()),
        })
    }

    /// Whether `id` can move to `place`: the node exists, the place is
    /// not inside the node itself, and the move keeps every node within
    /// [`Outline::max_depth`].
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_outline::{Node, Outline, Place};
    /// let o = Outline::new([Node::new("a", "A").child(Node::new("b", "B")), Node::new("c", "C")]);
    /// assert!(o.can_move("c", &Place::new(Some("b"), 0)));
    /// assert!(!o.can_move("a", &Place::new(Some("b"), 0)), "into itself");
    /// assert!(!o.can_move("a", &Place::new(Some("zz"), 0)), "no such parent");
    /// ```
    #[must_use]
    pub fn can_move(&self, id: &str, place: &Place) -> bool {
        let Some(node) = self.get(id) else {
            return false;
        };
        let depth = match &place.parent {
            None => 0,
            Some(parent) => {
                if node.contains(parent) {
                    return false;
                }
                match self.path_of(parent) {
                    Some(p) => p.len(),
                    None => return false,
                }
            }
        };
        depth + node.height() <= self.max_depth
    }

    /// Where `moving` would go if dropped in `zone` of the row for
    /// `row`, counting indices after `moving` is taken out. `None` over
    /// `moving` itself, for a missing node, or a place it cannot go (see
    /// [`Outline::can_move`]).
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_outline::{Node, Outline, Place, Zone};
    /// let o = Outline::new([Node::new("a", "A"), Node::new("b", "B"), Node::new("c", "C")]);
    /// // Above "c", with "a" lifted out of the list first, is index 1.
    /// assert_eq!(o.place_at("a", "c", Zone::Before), Some(Place::new(None, 1)));
    /// assert_eq!(o.place_at("a", "b", Zone::Inside), Some(Place::new(Some("b"), 0)));
    /// assert_eq!(o.place_at("a", "a", Zone::After), None);
    /// ```
    #[must_use]
    pub fn place_at(&self, moving: &str, row: &str, zone: Zone) -> Option<Place> {
        if moving == row {
            return None;
        }
        let rows = self.rows();
        let target = rows.iter().find(|r| r.id == row)?;
        let lifted = rows
            .iter()
            .find(|r| r.id == moving)
            .map(|r| (r.parent, r.index))
            .or_else(|| {
                let path = self.path_of(moving)?;
                Some((self.parent_of(moving)?, *path.last()?))
            })?;
        // An index among `parent`'s children, less one if `moving` is one
        // of them sitting before it.
        let after_lift = |parent: Option<&str>, index: usize| {
            if lifted.0 == parent && lifted.1 < index {
                index - 1
            } else {
                index
            }
        };
        let place = match zone {
            Zone::Before => Place::new(target.parent, after_lift(target.parent, target.index)),
            Zone::After if !target.node.collapsed && !target.node.children.is_empty() => {
                Place::new(Some(row), 0)
            }
            Zone::After => Place::new(target.parent, after_lift(target.parent, target.index + 1)),
            Zone::Inside => {
                let len = target.node.children.len();
                Place::new(Some(row), after_lift(Some(row), len))
            }
        };
        self.can_move(moving, &place).then_some(place)
    }

    /// The intent a key press means while no text is being edited. See
    /// the crate docs.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_outline::{Intent, Node, Outline, Step};
    /// use durable_ice_core::Key;
    /// let mut o = Outline::new([Node::new("n1", "a").checked(Some(false))]);
    /// assert_eq!(o.on_key(Key::ArrowDown), Some(Intent::Step(Step::Down)));
    /// o.focus = Some("n1".into());
    /// assert_eq!(o.on_key(Key::Space), Some(Intent::ToggleCheck("n1".into())));
    /// ```
    #[must_use]
    pub fn on_key(&self, key: Key) -> Option<Intent> {
        if self.drag.is_some() {
            return match key {
                Key::Escape => Some(Intent::CancelDrag),
                _ => None,
            };
        }
        if self.disabled {
            return None;
        }
        match key {
            Key::ArrowUp => Some(Intent::Step(Step::Up)),
            Key::ArrowDown => Some(Intent::Step(Step::Down)),
            Key::ArrowLeft => Some(Intent::Step(Step::Left)),
            Key::ArrowRight => Some(Intent::Step(Step::Right)),
            Key::Home => Some(Intent::Step(Step::First)),
            Key::End => Some(Intent::Step(Step::Last)),
            Key::Space if self.editable => {
                let id = self.focus.as_ref()?;
                self.get(id)?.checked?;
                Some(Intent::ToggleCheck(id.clone()))
            }
            _ => None,
        }
    }

    /// An id no node has: [`Outline::id_prefix`] and a number past the
    /// highest one already used with it, so ids read in creation order.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_outline::{Node, Outline};
    /// let o = Outline::new([Node::new("n7", "x"), Node::new("other", "y")]);
    /// assert_eq!(o.fresh_id(), "n8");
    /// ```
    #[must_use]
    pub fn fresh_id(&self) -> String {
        fn collect<'a>(nodes: &'a [Node], out: &mut HashSet<&'a str>) {
            for n in nodes {
                out.insert(&n.id);
                collect(&n.children, out);
            }
        }
        let mut taken = HashSet::new();
        collect(&self.nodes, &mut taken);
        let mut n = taken
            .iter()
            .filter_map(|id| {
                id.strip_prefix(self.id_prefix.as_str())?
                    .parse::<u64>()
                    .ok()
            })
            .max()
            .map_or(1, |m| m.saturating_add(1));
        loop {
            let id = format!("{}{n}", self.id_prefix);
            if !taken.contains(id.as_str()) {
                return id;
            }
            n = n.saturating_add(1);
        }
    }

    fn path_of(&self, id: &str) -> Option<Path> {
        fn find(nodes: &[Node], id: &str, path: &mut Path) -> bool {
            for (i, n) in nodes.iter().enumerate() {
                path.push(i);
                if n.id == id || find(&n.children, id, path) {
                    return true;
                }
                path.pop();
            }
            false
        }
        let mut path = Vec::new();
        find(&self.nodes, id, &mut path).then_some(path)
    }

    fn at(&self, path: &[usize]) -> Option<&Node> {
        let (first, rest) = path.split_first()?;
        rest.iter()
            .try_fold(self.nodes.get(*first)?, |n, &i| n.children.get(i))
    }

    fn at_mut(&mut self, path: &[usize]) -> Option<&mut Node> {
        let (first, rest) = path.split_first()?;
        rest.iter()
            .try_fold(self.nodes.get_mut(*first)?, |n, &i| n.children.get_mut(i))
    }

    /// The list holding the node at `path`.
    fn siblings_mut(&mut self, path: &[usize]) -> Option<&mut Vec<Node>> {
        match path.split_last() {
            Some((_, [])) => Some(&mut self.nodes),
            Some((_, parent)) => self.at_mut(parent).map(|p| &mut p.children),
            None => None,
        }
    }

    fn remove(&mut self, path: &[usize]) -> Option<Node> {
        let last = *path.last()?;
        let siblings = self.siblings_mut(path)?;
        (last < siblings.len()).then(|| siblings.remove(last))
    }

    /// The children list under `parent`, or the top level.
    fn children_mut(&mut self, parent: Option<&str>) -> Option<&mut Vec<Node>> {
        match parent {
            None => Some(&mut self.nodes),
            Some(id) => {
                let path = self.path_of(id)?;
                self.at_mut(&path).map(|n| &mut n.children)
            }
        }
    }

    fn row_index(&self, id: &str) -> Option<usize> {
        self.rows().iter().position(|r| r.id == id)
    }

    fn set_focus(&mut self, id: String, caret: Option<usize>) {
        self.focus = Some(id);
        self.caret = caret;
    }

    fn step(&mut self, step: Step) -> Option<Change> {
        let current = self.focus.clone().filter(|id| self.get(id).is_some());
        let rows = self.rows();
        let Some(id) = current else {
            let first = rows.first()?.id.to_owned();
            self.set_focus(first.clone(), None);
            return Some(Change::Focused(first));
        };
        let i = rows.iter().position(|r| r.id == id)?;
        let node = rows[i].node;
        let has_children = !node.children.is_empty();
        let target = match step {
            Step::Up => rows.get(i.checked_sub(1)?)?.id,
            Step::Down => rows.get(i + 1)?.id,
            Step::First => rows.first()?.id,
            Step::Last => rows.last()?.id,
            Step::Left if has_children && !node.collapsed => {
                return self.apply(Intent::SetCollapsed {
                    id,
                    collapsed: true,
                });
            }
            Step::Left => self.parent_of(&id)??,
            Step::Right if has_children && node.collapsed => {
                return self.apply(Intent::SetCollapsed {
                    id,
                    collapsed: false,
                });
            }
            Step::Right => node.children.first()?.id.as_str(),
        };
        if target == id {
            return None;
        }
        let target = target.to_owned();
        self.set_focus(target.clone(), None);
        Some(Change::Focused(target))
    }

    fn split(&mut self, id: String, at: usize) -> Option<Change> {
        let path = self.path_of(&id)?;
        let new_id = self.fresh_id();
        let node = self.at_mut(&path)?;
        let at = at.min(node.text.chars().count());
        let checkbox = node.checked.map(|_| false);

        // Enter at the start of a non-empty node opens a line above and
        // leaves the text where it is, as every editor does.
        if at == 0 && !node.text.is_empty() {
            let mut fresh = Node::new(new_id.clone(), "");
            fresh.checked = checkbox;
            let index = *path.last()?;
            self.siblings_mut(&path)?.insert(index, fresh);
            self.set_focus(id.clone(), Some(0));
            return Some(Change::Edited(Edit::Split { id, new: new_id }));
        }

        let byte = node
            .text
            .char_indices()
            .nth(at)
            .map_or(node.text.len(), |(b, _)| b);
        let rest = node.text.split_off(byte);
        let mut fresh = Node::new(new_id.clone(), rest);
        fresh.checked = checkbox;

        // With its children showing, the new line is the first of them:
        // it reads as the line right below. Otherwise it follows the node.
        if !node.children.is_empty() && !node.collapsed {
            node.children.insert(0, fresh);
        } else {
            let index = *path.last()? + 1;
            self.siblings_mut(&path)?.insert(index, fresh);
        }
        self.set_focus(new_id.clone(), Some(0));
        Some(Change::Edited(Edit::Split { id, new: new_id }))
    }

    fn merge(&mut self, id: String) -> Option<Change> {
        let i = self.row_index(&id)?;
        let into = self.rows().get(i.checked_sub(1)?)?.id.to_owned();
        let path = self.path_of(&id)?;
        let into_path = self.path_of(&into)?;
        let is_parent = into_path.len() + 1 == path.len() && path.starts_with(&into_path);

        // Removing the node leaves every row above it where it was, so
        // `into_path` stays good.
        let node = self.remove(&path)?;
        let index = *path.last()?;
        let target = self.at_mut(&into_path)?;
        let caret = target.text.chars().count();
        target.text.push_str(&node.text);
        if is_parent {
            target.children.splice(index..index, node.children);
        } else {
            target.children.extend(node.children);
        }
        self.set_focus(into.clone(), Some(caret));
        Some(Change::Edited(Edit::Merged { id, into }))
    }

    fn indent(&mut self, id: String) -> Option<Change> {
        let path = self.path_of(&id)?;
        let prev = path.last()?.checked_sub(1)?;
        let mut prev_path = path.clone();
        *prev_path.last_mut()? = prev;
        // Under the previous sibling, the node is one level deeper than it
        // is now: `path.len()` counted from zero.
        if path.len() + self.at(&path)?.height() > self.max_depth {
            return None;
        }
        let node = self.remove(&path)?;
        let parent = self.at_mut(&prev_path)?;
        parent.collapsed = false;
        parent.children.push(node);
        Some(Change::Edited(Edit::Indented(id)))
    }

    fn outdent(&mut self, id: String) -> Option<Change> {
        let path = self.path_of(&id)?;
        if path.len() < 2 {
            return None;
        }
        let parent_path = path[..path.len() - 1].to_vec();
        let after = *parent_path.last()? + 1;
        let node = self.remove(&path)?;
        self.siblings_mut(&parent_path)?.insert(after, node);
        Some(Change::Edited(Edit::Outdented(id)))
    }

    fn shift(&mut self, id: String, down: bool) -> Option<Change> {
        let path = self.path_of(&id)?;
        let index = *path.last()?;
        let siblings = self.siblings_mut(&path)?;
        let other = if down {
            (index + 1 < siblings.len()).then_some(index + 1)?
        } else {
            index.checked_sub(1)?
        };
        siblings.swap(index, other);
        Some(Change::Edited(Edit::Moved(id)))
    }

    fn move_to(&mut self, id: String, place: Place) -> Option<Change> {
        if !self.can_move(&id, &place) {
            return None;
        }
        let path = self.path_of(&id)?;
        let current = Place {
            parent: self.parent_of(&id)?.map(str::to_owned),
            index: *path.last()?,
        };
        let node = self.remove(&path)?;
        let siblings = self.children_mut(place.parent.as_deref())?;
        let index = place.index.min(siblings.len());
        siblings.insert(index, node);
        if current.parent == place.parent && current.index == index {
            return None;
        }
        if let Some(parent) = &place.parent {
            let parent_path = self.path_of(parent)?;
            self.at_mut(&parent_path)?.collapsed = false;
        }
        Some(Change::Edited(Edit::Moved(id)))
    }

    fn insert_after(&mut self, after: Option<String>) -> Option<Change> {
        let new_id = self.fresh_id();
        let fresh = Node::new(new_id.clone(), "");
        match after {
            None => self.nodes.push(fresh),
            Some(id) => {
                let path = self.path_of(&id)?;
                let index = *path.last()? + 1;
                self.siblings_mut(&path)?.insert(index, fresh);
            }
        }
        self.set_focus(new_id.clone(), Some(0));
        Some(Change::Edited(Edit::Inserted(new_id)))
    }

    fn delete(&mut self, id: String) -> Option<Change> {
        let path = self.path_of(&id)?;
        let row = self.row_index(&id);
        self.remove(&path)?;
        if self.focus.as_ref().is_none_or(|f| self.get(f).is_none()) {
            // Focus the row that was above, or failing that, the one that
            // took the deleted row's place.
            let rows = self.rows();
            let next = row.and_then(|i| {
                i.checked_sub(1)
                    .and_then(|j| rows.get(j))
                    .or_else(|| rows.get(i))
            });
            match next.map(|r| (r.id.to_owned(), r.text.chars().count())) {
                Some((next, len)) => self.set_focus(next, Some(len)),
                None => {
                    self.focus = None;
                    self.caret = None;
                }
            }
        }
        Some(Change::Edited(Edit::Deleted(id)))
    }
}

/// What the user can do to an outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    /// Put focus on a node, with the text cursor at `caret` if given.
    /// Refocusing the focused node just moves the caret, and reports
    /// nothing.
    Focus {
        /// The node.
        id: String,
        /// Where the cursor goes, in `char`s.
        caret: Option<usize>,
    },
    /// Move focus. See [`Step`].
    Step(Step),
    /// Hide or show a node's children. Focus inside a subtree that is
    /// hidden moves to the node hiding it.
    SetCollapsed {
        /// The node.
        id: String,
        /// Whether hidden.
        collapsed: bool,
    },
    /// Flip a node's collapsed flag.
    ToggleCollapsed(String),
    /// Replace a node's text.
    SetText {
        /// The node.
        id: String,
        /// The new text.
        text: String,
    },
    /// Split a node at `at` chars: what follows moves to a new node. See
    /// the crate docs for where the new node goes.
    Split {
        /// The node.
        id: String,
        /// Where, in `char`s; past the end is the end.
        at: usize,
    },
    /// Append a node's text and children to the row above, and remove
    /// it: Backspace at the start of a node.
    Merge(String),
    /// Make a node the last child of its previous sibling.
    Indent(String),
    /// Make a node the next sibling of its parent.
    Outdent(String),
    /// Swap a node with its previous sibling.
    MoveUp(String),
    /// Swap a node with its next sibling.
    MoveDown(String),
    /// Move a node, with its subtree, to `place`.
    MoveTo {
        /// The node.
        id: String,
        /// Where.
        place: Place,
    },
    /// Add an empty node after `Some(id)` among its siblings, or at the
    /// end of the top level for `None`, and focus it.
    InsertAfter(Option<String>),
    /// Remove a node and its subtree.
    Delete(String),
    /// Flip a node's checkbox. Refused for a node with no checkbox or a
    /// locked one.
    ToggleCheck(String),
    /// Start dragging a node.
    BeginDrag(String),
    /// The pointer is over `place`, or over nothing that takes the node.
    /// A place the node cannot move to targets nothing.
    DragOver(Option<Place>),
    /// The pointer is over `zone` of the row for `row`: the toolkit says
    /// what it hit, and the model works out the place (see
    /// [`Outline::place_at`]).
    DragOverRow {
        /// The row's node.
        row: String,
        /// Where over it.
        zone: Zone,
    },
    /// Move the node to its target; with none, or a target where it
    /// already is, cancel.
    Drop,
    /// Stop dragging without moving anything.
    CancelDrag,
}

impl Intent {
    /// Whether the intent can change the outline's content, and so is
    /// refused by a read-only outline.
    fn edits(&self) -> bool {
        !matches!(
            self,
            Intent::Focus { .. }
                | Intent::Step(_)
                | Intent::SetCollapsed { .. }
                | Intent::ToggleCollapsed(_)
                | Intent::CancelDrag
        )
    }
}

/// What an edit did, for [`Change::Edited`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// A node's text changed.
    Text(String),
    /// `id` was split; `new` is the node made.
    Split {
        /// The node split.
        id: String,
        /// The node made.
        new: String,
    },
    /// `id` was merged into `into` and is gone.
    Merged {
        /// The node removed.
        id: String,
        /// The node that took its text.
        into: String,
    },
    /// The node was indented.
    Indented(String),
    /// The node was outdented.
    Outdented(String),
    /// The node moved.
    Moved(String),
    /// The node was added.
    Inserted(String),
    /// The node, and its subtree, was removed.
    Deleted(String),
    /// The node's checkbox flipped to this.
    Checked(String, bool),
}

/// What can happen to an outline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Focus moved to this node.
    Focused(String),
    /// A node's children were hidden (`true`) or shown.
    Collapsed(String, bool),
    /// The outline's content changed.
    Edited(Edit),
    /// A node was picked up.
    Grabbed(String),
    /// The drop target changed.
    Targeted(Option<Place>),
    /// A drag ended with nothing moved.
    Cancelled,
}

impl Component for Outline {
    const NAME: &'static str = "outline";
    type Intent = Intent;
    type Change = Change;

    fn apply(&mut self, intent: Intent) -> Option<Change> {
        if self.disabled && intent != Intent::CancelDrag {
            return None;
        }
        if !self.editable && intent.edits() {
            return None;
        }
        match intent {
            Intent::Focus { id, caret } => {
                self.get(&id)?;
                if self.focus.as_ref() == Some(&id) {
                    self.caret = caret;
                    return None;
                }
                self.set_focus(id.clone(), caret);
                Some(Change::Focused(id))
            }
            Intent::Step(step) => self.step(step),
            Intent::SetCollapsed { id, collapsed } => {
                let path = self.path_of(&id)?;
                let node = self.at_mut(&path)?;
                if node.collapsed == collapsed {
                    return None;
                }
                node.collapsed = collapsed;
                let hidden =
                    |o: &Self, f: &String| *f != id && o.at(&path).is_some_and(|n| n.contains(f));
                if collapsed && self.focus.as_ref().is_some_and(|f| hidden(self, f)) {
                    self.set_focus(id.clone(), None);
                }
                Some(Change::Collapsed(id, collapsed))
            }
            Intent::ToggleCollapsed(id) => {
                let collapsed = !self.get(&id)?.collapsed;
                self.apply(Intent::SetCollapsed { id, collapsed })
            }
            Intent::SetText { id, text } => {
                let path = self.path_of(&id)?;
                let node = self.at_mut(&path)?;
                if node.text == text {
                    return None;
                }
                node.text = text;
                Some(Change::Edited(Edit::Text(id)))
            }
            Intent::Split { id, at } => self.split(id, at),
            Intent::Merge(id) => self.merge(id),
            Intent::Indent(id) => self.indent(id),
            Intent::Outdent(id) => self.outdent(id),
            Intent::MoveUp(id) => self.shift(id, false),
            Intent::MoveDown(id) => self.shift(id, true),
            Intent::MoveTo { id, place } => self.move_to(id, place),
            Intent::InsertAfter(after) => self.insert_after(after),
            Intent::Delete(id) => self.delete(id),
            Intent::ToggleCheck(id) => {
                let path = self.path_of(&id)?;
                let node = self.at_mut(&path)?;
                if node.check_locked {
                    return None;
                }
                let checked = !node.checked?;
                node.checked = Some(checked);
                Some(Change::Edited(Edit::Checked(id, checked)))
            }
            Intent::BeginDrag(id) => {
                if self.drag.is_some() {
                    return None;
                }
                self.get(&id)?;
                self.drag = Some(Drag {
                    id: id.clone(),
                    target: None,
                });
                Some(Change::Grabbed(id))
            }
            Intent::DragOverRow { row, zone } => {
                let drag = self.drag.as_ref()?;
                let place = self.place_at(&drag.id, &row, zone);
                self.apply(Intent::DragOver(place))
            }
            Intent::DragOver(over) => {
                let drag = self.drag.as_ref()?;
                let target = over.filter(|p| self.can_move(&drag.id, p));
                let drag = self.drag.as_mut()?;
                if drag.target == target {
                    return None;
                }
                drag.target = target.clone();
                Some(Change::Targeted(target))
            }
            Intent::Drop => {
                let drag = self.drag.take()?;
                drag.target
                    .and_then(|place| self.move_to(drag.id, place))
                    .or(Some(Change::Cancelled))
            }
            Intent::CancelDrag => {
                self.drag.take()?;
                Some(Change::Cancelled)
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    /// a
    ///   b
    ///     c
    ///   d [ ]
    /// e
    fn sample() -> Outline {
        Outline::new([
            Node::new("a", "Alpha")
                .child(Node::new("b", "Beta").child(Node::new("c", "Gamma")))
                .child(Node::new("d", "Delta").checked(Some(false))),
            Node::new("e", "Epsilon"),
        ])
    }

    fn shape(o: &Outline) -> Vec<(String, usize)> {
        o.rows()
            .iter()
            .map(|r| (r.id.to_owned(), r.depth))
            .collect()
    }

    fn ids(pairs: &[(&str, usize)]) -> Vec<(String, usize)> {
        pairs.iter().map(|(i, d)| ((*i).to_owned(), *d)).collect()
    }

    fn place(parent: Option<&str>, index: usize) -> Place {
        Place::new(parent, index)
    }

    #[test]
    fn rows_skip_collapsed_children() {
        let mut o = sample();
        assert_eq!(
            shape(&o),
            ids(&[("a", 0), ("b", 1), ("c", 2), ("d", 1), ("e", 0)])
        );
        o.apply(Intent::ToggleCollapsed("b".into()));
        assert_eq!(shape(&o), ids(&[("a", 0), ("b", 1), ("d", 1), ("e", 0)]));
    }

    #[test]
    fn indent_and_outdent() {
        let mut o = sample();
        assert_eq!(o.apply(Intent::Indent("a".into())), None, "first sibling");
        assert_eq!(
            o.apply(Intent::Indent("d".into())),
            Some(Change::Edited(Edit::Indented("d".into())))
        );
        assert_eq!(
            shape(&o),
            ids(&[("a", 0), ("b", 1), ("c", 2), ("d", 2), ("e", 0)])
        );
        o.apply(Intent::Outdent("c".into()));
        assert_eq!(
            shape(&o),
            ids(&[("a", 0), ("b", 1), ("d", 2), ("c", 1), ("e", 0)])
        );
        // `d` stayed with `b`: outdenting moves only the node.
        assert_eq!(o.parent_of("d"), Some(Some("b")));
        assert_eq!(o.apply(Intent::Outdent("e".into())), None, "top level");
    }

    #[test]
    fn indent_opens_a_collapsed_new_parent() {
        let mut o = sample();
        o.nodes[0].collapsed = true;
        o.apply(Intent::Indent("e".into()));
        assert!(!o.nodes[0].collapsed);
        assert_eq!(o.parent_of("e"), Some(Some("a")));
    }

    #[test]
    fn depth_is_capped_for_the_whole_subtree() {
        // `d` under `b` lands at depth 2: allowed at a cap of 2.
        let mut o = sample().max_depth(2);
        assert!(o.apply(Intent::Indent("d".into())).is_some());
        // `b` has a child, so under `e`... `b` at 1 and `c` at 2 is fine,
        // but `a`'s subtree (two levels below it) under `e` would reach 3.
        let o = sample().max_depth(2);
        assert!(o.can_move("b", &place(Some("e"), 0)));
        assert!(!o.can_move("a", &place(Some("e"), 0)));
        let mut o = sample().max_depth(1);
        o.nodes[0].children.clear();
        o.nodes[1].children.push(Node::new("f", "F"));
        assert_eq!(o.apply(Intent::Indent("e".into())), None);
    }

    #[test]
    fn move_up_and_down_among_siblings() {
        let mut o = sample();
        assert_eq!(o.apply(Intent::MoveUp("b".into())), None);
        o.apply(Intent::MoveDown("b".into()));
        assert_eq!(
            shape(&o),
            ids(&[("a", 0), ("d", 1), ("b", 1), ("c", 2), ("e", 0)])
        );
        assert_eq!(o.apply(Intent::MoveDown("b".into())), None);
        o.apply(Intent::MoveUp("e".into()));
        assert_eq!(o.nodes[0].id, "e");
    }

    #[test]
    fn move_to_anywhere_but_inside_itself() {
        let mut o = sample();
        let into_own_child = Intent::MoveTo {
            id: "a".into(),
            place: place(Some("c"), 0),
        };
        assert_eq!(o.apply(into_own_child), None);
        o.apply(Intent::MoveTo {
            id: "e".into(),
            place: place(Some("b"), 0),
        });
        assert_eq!(
            shape(&o),
            ids(&[("a", 0), ("b", 1), ("e", 2), ("c", 2), ("d", 1)])
        );
        // An index past the end is the end; where it already is, nothing.
        o.apply(Intent::MoveTo {
            id: "e".into(),
            place: place(None, 99),
        });
        assert_eq!(o.nodes.last().unwrap().id, "e");
        let unchanged = o.clone();
        assert_eq!(
            o.apply(Intent::MoveTo {
                id: "e".into(),
                place: place(None, 1)
            }),
            None
        );
        assert_eq!(o, unchanged);
    }

    #[test]
    fn split_in_the_middle_makes_a_sibling_with_the_rest() {
        let mut o = sample();
        assert_eq!(
            o.apply(Intent::Split {
                id: "e".into(),
                at: 3
            }),
            Some(Change::Edited(Edit::Split {
                id: "e".into(),
                new: "n1".into()
            }))
        );
        assert_eq!(o.nodes[1].text, "Eps");
        assert_eq!(o.nodes[2].text, "ilon");
        assert_eq!((o.focus.as_deref(), o.caret), (Some("n1"), Some(0)));
    }

    #[test]
    fn split_with_children_showing_makes_the_first_child() {
        let mut o = sample();
        o.apply(Intent::Split {
            id: "a".into(),
            at: 99,
        });
        assert_eq!(shape(&o)[..2], ids(&[("a", 0), ("n1", 1)]));
        assert_eq!(o.nodes[0].text, "Alpha");
        // Collapsed, the new node follows instead.
        let mut o = sample();
        o.nodes[0].collapsed = true;
        o.apply(Intent::Split {
            id: "a".into(),
            at: 99,
        });
        assert_eq!(o.nodes[1].id, "n1");
    }

    #[test]
    fn split_at_the_start_opens_a_line_above() {
        let mut o = sample();
        o.apply(Intent::Split {
            id: "d".into(),
            at: 0,
        });
        let a = &o.nodes[0];
        assert_eq!(a.children[1].text, "");
        assert_eq!(
            a.children[1].checked,
            Some(false),
            "a checklist stays a checklist"
        );
        assert_eq!(a.children[2].text, "Delta");
        assert_eq!((o.focus.as_deref(), o.caret), (Some("d"), Some(0)));
    }

    #[test]
    fn split_counts_chars_not_bytes() {
        let mut o = Outline::new([Node::new("x", "héllo wörld")]);
        o.apply(Intent::Split {
            id: "x".into(),
            at: 6,
        });
        assert_eq!(o.nodes[0].text, "héllo ");
        assert_eq!(o.nodes[1].text, "wörld");
    }

    #[test]
    fn merge_into_the_row_above() {
        let mut o = sample();
        // `d`'s row above is `c`, inside `b`.
        assert_eq!(
            o.apply(Intent::Merge("d".into())),
            Some(Change::Edited(Edit::Merged {
                id: "d".into(),
                into: "c".into()
            }))
        );
        assert_eq!(o.get("c").unwrap().text, "GammaDelta");
        assert_eq!((o.focus.as_deref(), o.caret), (Some("c"), Some(5)));
        assert_eq!(o.apply(Intent::Merge("a".into())), None, "first row");
    }

    #[test]
    fn merge_into_a_parent_keeps_children_in_place() {
        let mut o = sample();
        o.apply(Intent::Merge("b".into()));
        let a = &o.nodes[0];
        assert_eq!(a.text, "AlphaBeta");
        let kids: Vec<_> = a.children.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(kids, ["c", "d"]);
    }

    #[test]
    fn insert_delete_and_fresh_ids() {
        let mut o = Outline::new([Node::new("n7", "x")]);
        assert_eq!(
            o.apply(Intent::InsertAfter(Some("n7".into()))),
            Some(Change::Edited(Edit::Inserted("n8".into())))
        );
        o.apply(Intent::InsertAfter(None));
        let top: Vec<_> = o.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(top, ["n7", "n8", "n9"]);
        o.apply(Intent::Focus {
            id: "n8".into(),
            caret: None,
        });
        o.apply(Intent::Delete("n8".into()));
        assert_eq!((o.focus.as_deref(), o.caret), (Some("n7"), Some(1)));
        o.apply(Intent::Delete("n7".into()));
        assert_eq!(o.focus.as_deref(), Some("n9"));
        o.apply(Intent::Delete("n9".into()));
        assert_eq!(o.focus, None);
        assert_eq!(o.apply(Intent::Delete("n9".into())), None);
    }

    #[test]
    fn checks_toggle_unless_absent_or_locked() {
        let mut o = sample();
        assert_eq!(
            o.apply(Intent::ToggleCheck("d".into())),
            Some(Change::Edited(Edit::Checked("d".into(), true)))
        );
        assert_eq!(o.apply(Intent::ToggleCheck("a".into())), None);
        o.nodes[0].children[1].check_locked = true;
        assert_eq!(o.apply(Intent::ToggleCheck("d".into())), None);
    }

    #[test]
    fn set_text_reports_only_real_changes() {
        let mut o = sample();
        let same = Intent::SetText {
            id: "a".into(),
            text: "Alpha".into(),
        };
        assert_eq!(o.apply(same), None);
        assert_eq!(
            o.apply(Intent::SetText {
                id: "a".into(),
                text: "A".into()
            }),
            Some(Change::Edited(Edit::Text("a".into())))
        );
    }

    #[test]
    fn keyboard_focus_follows_the_tree_view_pattern() {
        let mut o = sample();
        assert_eq!(
            o.apply(Intent::Step(Step::Down)),
            Some(Change::Focused("a".into()))
        );
        o.apply(Intent::Step(Step::Right));
        assert_eq!(
            o.focus.as_deref(),
            Some("b"),
            "right on an open node goes in"
        );
        assert_eq!(
            o.apply(Intent::Step(Step::Left)),
            Some(Change::Collapsed("b".into(), true)),
            "left on an open node closes it"
        );
        assert_eq!(
            o.apply(Intent::Step(Step::Down)),
            Some(Change::Focused("d".into()))
        );
        o.apply(Intent::Step(Step::Left));
        assert_eq!(o.focus.as_deref(), Some("a"), "left on a leaf goes up");
        assert_eq!(
            o.apply(Intent::Step(Step::Left)),
            Some(Change::Collapsed("a".into(), true))
        );
        assert_eq!(o.apply(Intent::Step(Step::Left)), None, "nowhere further");
        o.apply(Intent::Step(Step::Last));
        assert_eq!(o.focus.as_deref(), Some("e"));
        assert_eq!(o.apply(Intent::Step(Step::Down)), None);
    }

    #[test]
    fn collapsing_pulls_focus_out_of_the_subtree() {
        let mut o = sample();
        o.apply(Intent::Focus {
            id: "c".into(),
            caret: Some(2),
        });
        o.apply(Intent::SetCollapsed {
            id: "a".into(),
            collapsed: true,
        });
        assert_eq!(o.focus.as_deref(), Some("a"));
    }

    #[test]
    fn a_drag_moves_a_subtree_to_a_legal_place() {
        let mut o = sample();
        assert_eq!(
            o.apply(Intent::BeginDrag("b".into())),
            Some(Change::Grabbed("b".into()))
        );
        assert_eq!(o.apply(Intent::BeginDrag("e".into())), None);
        assert_eq!(o.apply(Intent::DragOver(Some(place(Some("c"), 0)))), None);
        assert_eq!(
            o.apply(Intent::DragOver(Some(place(Some("e"), 0)))),
            Some(Change::Targeted(Some(place(Some("e"), 0))))
        );
        assert_eq!(
            o.apply(Intent::Drop),
            Some(Change::Edited(Edit::Moved("b".into())))
        );
        assert_eq!(
            shape(&o),
            ids(&[("a", 0), ("d", 1), ("e", 0), ("b", 1), ("c", 2)])
        );
        assert_eq!(o.drag, None);
    }

    #[test]
    fn rows_name_their_parent_and_index() {
        let o = sample();
        let d = o.rows().into_iter().find(|r| r.id == "d").unwrap();
        assert_eq!((d.parent, d.index), (Some("a"), 1));
        let e = o.rows().into_iter().find(|r| r.id == "e").unwrap();
        assert_eq!((e.parent, e.index), (None, 1));
    }

    #[test]
    fn row_zones_become_places() {
        let o = sample();
        // Below "a", whose children show, is above its first child.
        assert_eq!(o.place_at("e", "a", Zone::After), Some(place(Some("a"), 0)));
        assert_eq!(o.place_at("e", "d", Zone::After), Some(place(Some("a"), 2)));
        assert_eq!(
            o.place_at("e", "d", Zone::Inside),
            Some(place(Some("d"), 0))
        );
        // "b" is a's first child; below "d" (index 1) is index 1 once "b"
        // is lifted out.
        assert_eq!(o.place_at("b", "d", Zone::After), Some(place(Some("a"), 1)));
        // Into its own subtree: refused.
        assert_eq!(o.place_at("a", "c", Zone::Before), None);
        let mut o = sample();
        o.apply(Intent::BeginDrag("e".into()));
        assert_eq!(
            o.apply(Intent::DragOverRow {
                row: "c".into(),
                zone: Zone::Before
            }),
            Some(Change::Targeted(Some(place(Some("b"), 0))))
        );
        o.apply(Intent::Drop);
        assert_eq!(o.parent_of("e"), Some(Some("b")));
    }

    #[test]
    fn a_drag_over_nothing_or_home_cancels() {
        let mut o = sample();
        o.apply(Intent::BeginDrag("b".into()));
        assert_eq!(o.on_key(Key::Escape), Some(Intent::CancelDrag));
        assert_eq!(o.apply(Intent::Drop), Some(Change::Cancelled));
        o.apply(Intent::BeginDrag("b".into()));
        o.apply(Intent::DragOver(Some(place(Some("a"), 0))));
        assert_eq!(o.apply(Intent::Drop), Some(Change::Cancelled));
        assert_eq!(o.nodes, sample().nodes);
    }

    #[test]
    fn read_only_still_navigates_and_collapses() {
        let mut o = sample().editable(false);
        assert!(o.apply(Intent::Step(Step::Down)).is_some());
        assert!(o.apply(Intent::ToggleCollapsed("a".into())).is_some());
        for intent in [
            Intent::Indent("e".into()),
            Intent::Split {
                id: "a".into(),
                at: 1,
            },
            Intent::ToggleCheck("d".into()),
            Intent::BeginDrag("a".into()),
            Intent::InsertAfter(None),
        ] {
            assert_eq!(o.apply(intent), None);
        }
    }

    #[test]
    fn a_disabled_outline_refuses_all_but_cancel() {
        let mut o = sample();
        o.apply(Intent::BeginDrag("e".into()));
        o.disabled = true;
        assert_eq!(o.apply(Intent::Step(Step::Down)), None);
        assert_eq!(o.apply(Intent::Drop), None);
        assert_eq!(o.apply(Intent::CancelDrag), Some(Change::Cancelled));
        assert_eq!(o.on_key(Key::ArrowDown), None);
    }

    #[test]
    fn space_toggles_only_checkbox_nodes() {
        let mut o = sample();
        o.focus = Some("a".into());
        assert_eq!(o.on_key(Key::Space), None);
        o.focus = Some("d".into());
        assert_eq!(o.on_key(Key::Space), Some(Intent::ToggleCheck("d".into())));
        o.editable = false;
        assert_eq!(o.on_key(Key::Space), None);
    }

    #[test]
    fn focusing_the_same_node_only_moves_the_caret() {
        let mut o = sample();
        let focus = |caret| Intent::Focus {
            id: "a".into(),
            caret: Some(caret),
        };
        assert!(o.apply(focus(1)).is_some());
        assert_eq!(o.apply(focus(3)), None);
        assert_eq!(o.caret, Some(3));
        let missing = Intent::Focus {
            id: "zz".into(),
            caret: None,
        };
        assert_eq!(o.apply(missing), None);
    }
}
