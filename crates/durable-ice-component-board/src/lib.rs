//! A headless board: columns of items, moved between and within columns
//! by dragging or from the keyboard. A kanban board is the obvious use;
//! anything that sorts keyed items into named buckets is the same shape.
//!
//! The model knows items only by key. What an item *is* (a task, a card,
//! a ticket) and how it draws belong to the app, which reads the model's
//! order back to draw it. What the model owns is where things are, which
//! moves are legal, and the drag in progress.
//!
//! # Moving items
//!
//! A column may name the columns its items can move to
//! ([`Column::moves_to`], a workflow's legal transitions, say); other
//! columns refuse the drop up front, while the drag is still in the
//! air. Moves within a column are allowed only when [`Board::reorder`]
//! is on. A column that is [`Column::disabled`] accepts nothing.
//!
//! The pointer and the keyboard drive the same drag:
//!
//! - **Pointer**: [`Intent::BeginDrag`] picks an item up,
//!   [`Intent::DragOver`] says which slot the pointer is over (or none),
//!   or [`Intent::DragOverGap`] which gap between the items as drawn,
//!   [`Intent::Drop`] puts it there and [`Intent::CancelDrag`] puts it
//!   back.
//! - **Keyboard** ([`Board::on_key`]): the arrows move focus between
//!   items; Space picks the focused item up; while it is up the arrows
//!   move it, Space or Enter drops it and Escape puts it back. Enter on
//!   an item that is not up activates it ([`Change::Activated`]), which
//!   is where an app opens the item.
//!
//! A drop moves the item in the model straight away and reports
//! [`Change::Moved`]. The app persists the move and, if the move is then
//! refused (a server validating the write, say), puts the columns back
//! with [`Board::set_columns`].
//!
//! # Slots
//!
//! A drop target is a [`Pos`]: a column, and the index the item will
//! have in it *after* the move. In another column that is `0..=len`;
//! within its own column, where the item is taken out first, it is
//! `0..len`, and its current index means no move at all.
//!
//! Styled under `board` (the whole board), [`COLUMN`] (each column,
//! `hover` while it is the drop target and `disabled` while a drag is up
//! that it would refuse) and [`ITEM`] (each item: `focus` when focused,
//! `pressed` while picked up, `disabled` when it cannot be picked up).
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_board::{Board, Change, Column, Intent, Pos};
//! use durable_ice_core::Component;
//!
//! let mut board = Board::new([
//!     Column::new("todo", "To do").items(["a", "b"]).moves_to(["doing"]),
//!     Column::new("doing", "Doing"),
//!     Column::new("done", "Done"),
//! ]);
//!
//! board.apply(Intent::BeginDrag(Pos::new(0, 1)));
//! // "done" is not a legal move from "todo", so hovering it targets nothing.
//! assert_eq!(
//!     board.apply(Intent::DragOver(Some(Pos::new(2, 0)))),
//!     Some(Change::Targeted(None))
//! );
//! board.apply(Intent::DragOver(Some(Pos::new(1, 0))));
//! assert_eq!(
//!     board.apply(Intent::Drop),
//!     Some(Change::Moved { item: "b".into(), from: Pos::new(0, 1), to: Pos::new(1, 0) })
//! );
//! assert_eq!(board.columns[1].items[0].key, "b");
//! ```

#![forbid(unsafe_code)]

use durable_ice_core::{Component, Key};

/// The style name of a column.
pub const COLUMN: &str = "board-column";
/// The style name of an item.
pub const ITEM: &str = "board-item";

/// A place on the board: a column, and an index in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Pos {
    /// The column's index.
    pub column: usize,
    /// The index within the column.
    pub index: usize,
}

impl Pos {
    /// Index `index` of column `column`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_board::Pos;
    /// assert_eq!(Pos::new(1, 2).index, 2);
    /// ```
    #[must_use]
    pub const fn new(column: usize, index: usize) -> Self {
        Self { column, index }
    }
}

/// One item: the app's key for it, and whether it can be picked up.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BoardItem {
    /// The app's key: a document id, a ticket number. Unique on the
    /// board.
    pub key: String,
    /// Whether the item stays where it is. It can still be focused and
    /// activated.
    pub disabled: bool,
}

impl BoardItem {
    /// A movable item keyed `key`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_board::BoardItem;
    /// assert!(BoardItem::new("t1").disabled(true).disabled);
    /// ```
    pub fn new(key: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            disabled: false,
        }
    }

    /// Sets whether the item is locked in place.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl From<&str> for BoardItem {
    fn from(key: &str) -> Self {
        Self::new(key)
    }
}

impl From<String> for BoardItem {
    fn from(key: String) -> Self {
        Self::new(key)
    }
}

/// One column.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Column {
    /// The app's key for the column: the value a moved item takes, for
    /// a board grouped by a field.
    pub key: String,
    /// The column's heading.
    pub label: String,
    /// The items, top to bottom.
    pub items: Vec<BoardItem>,
    /// The keys of the columns this column's items may move to. `None`
    /// means any column.
    pub moves_to: Option<Vec<String>>,
    /// Whether the column refuses every drop.
    pub disabled: bool,
}

impl Column {
    /// An empty column keyed `key` and headed `label`, accepting drops.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_board::Column;
    /// let c = Column::new("todo", "To do").items(["a"]);
    /// assert_eq!(c.items.len(), 1);
    /// assert_eq!(c.moves_to, None);
    /// ```
    pub fn new(key: impl Into<String>, label: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            label: label.into(),
            ..Self::default()
        }
    }

    /// Sets the items.
    #[must_use]
    pub fn items<I: Into<BoardItem>>(mut self, items: impl IntoIterator<Item = I>) -> Self {
        self.items = items.into_iter().map(Into::into).collect();
        self
    }

    /// Limits where this column's items may move.
    #[must_use]
    pub fn moves_to<S: Into<String>>(mut self, keys: impl IntoIterator<Item = S>) -> Self {
        self.moves_to = Some(keys.into_iter().map(Into::into).collect());
        self
    }

    /// Sets whether the column refuses every drop.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

/// An item that is picked up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drag {
    /// The item's key.
    pub item: String,
    /// Where it was picked up from.
    pub from: Pos,
    /// Where it would go if dropped now; `None` while over nothing that
    /// takes it.
    pub target: Option<Pos>,
}

/// Which way a keyboard step goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Toward the top of the column.
    Up,
    /// Toward the bottom of the column.
    Down,
    /// To the column on the left.
    Left,
    /// To the column on the right.
    Right,
    /// To the top of the column.
    First,
    /// To the bottom of the column.
    Last,
}

/// A board's model.
///
/// The fields are public so an app can read them to draw and set them
/// from code. Positions past the end of a column are tolerated and
/// treated as nothing; prefer [`Board::set_columns`] for replacing the
/// columns, which keeps focus and a drag on the same items.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Board {
    /// The columns, left to right.
    pub columns: Vec<Column>,
    /// Whether items may move within their own column.
    pub reorder: bool,
    /// The item the keyboard is on.
    pub focus: Option<Pos>,
    /// The item that is picked up, if any.
    pub drag: Option<Drag>,
    /// Whether the board refuses every intent but cancelling a drag.
    pub disabled: bool,
}

impl Board {
    /// A board of `columns` that does not reorder within a column.
    pub fn new(columns: impl IntoIterator<Item = Column>) -> Self {
        Self {
            columns: columns.into_iter().collect(),
            ..Self::default()
        }
    }

    /// Sets whether items may move within their own column.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_board::{Board, Column};
    /// assert!(Board::new([Column::new("a", "A")]).reorder(true).reorder);
    /// ```
    #[must_use]
    pub fn reorder(mut self, reorder: bool) -> Self {
        self.reorder = reorder;
        self
    }

    /// Sets whether the board is disabled.
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The item at `pos`, if there is one.
    #[must_use]
    pub fn item(&self, pos: Pos) -> Option<&BoardItem> {
        self.columns.get(pos.column)?.items.get(pos.index)
    }

    /// Where the item keyed `key` is.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_board::{Board, Column, Pos};
    /// let b = Board::new([Column::new("a", "A"), Column::new("b", "B").items(["x", "y"])]);
    /// assert_eq!(b.find("y"), Some(Pos::new(1, 1)));
    /// assert_eq!(b.find("z"), None);
    /// ```
    #[must_use]
    pub fn find(&self, key: &str) -> Option<Pos> {
        self.columns.iter().enumerate().find_map(|(c, col)| {
            col.items
                .iter()
                .position(|i| i.key == key)
                .map(|i| Pos::new(c, i))
        })
    }

    /// Whether the item at `pos` can be picked up.
    #[must_use]
    pub fn can_grab(&self, pos: Pos) -> bool {
        !self.disabled && self.item(pos).is_some_and(|i| !i.disabled)
    }

    /// Whether an item from column `from` may be dropped in column `to`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_board::{Board, Column};
    /// let b = Board::new([
    ///     Column::new("todo", "To do").moves_to(["doing"]),
    ///     Column::new("doing", "Doing"),
    ///     Column::new("done", "Done"),
    /// ]);
    /// assert!(b.can_drop(0, 1));
    /// assert!(!b.can_drop(0, 2));
    /// assert!(b.can_drop(1, 2));
    /// assert!(!b.can_drop(1, 1), "no reordering");
    /// ```
    #[must_use]
    pub fn can_drop(&self, from: usize, to: usize) -> bool {
        let (Some(source), Some(target)) = (self.columns.get(from), self.columns.get(to)) else {
            return false;
        };
        if target.disabled {
            return false;
        }
        if from == to {
            return self.reorder;
        }
        source
            .moves_to
            .as_ref()
            .is_none_or(|keys| keys.contains(&target.key))
    }

    /// The highest slot index in column `to` for an item from `from`:
    /// `len` in another column, `len - 1` in its own.
    /// Whether column `column` would take the item being dragged, or
    /// is where it came from. `false` with no drag. For drawing which
    /// columns are live drop targets.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_board::{Board, Column, Intent, Pos};
    /// use durable_ice_core::Component;
    /// let mut b = Board::new([
    ///     Column::new("todo", "To do").items(["a"]).moves_to(["doing"]),
    ///     Column::new("doing", "Doing"),
    ///     Column::new("done", "Done"),
    /// ]);
    /// assert!(!b.accepts_drag(1));
    /// b.apply(Intent::BeginDrag(Pos::new(0, 0)));
    /// assert_eq!((b.accepts_drag(0), b.accepts_drag(1), b.accepts_drag(2)), (true, true, false));
    /// ```
    #[must_use]
    pub fn accepts_drag(&self, column: usize) -> bool {
        self.drag
            .as_ref()
            .is_some_and(|d| d.from.column == column || self.can_drop(d.from.column, column))
    }

    /// The slot a gap between drawn items means for an item from `from`.
    fn slot_for_gap(&self, from: Pos, gap: Pos) -> Pos {
        let index = if gap.column == from.column && gap.index > from.index {
            gap.index - 1
        } else {
            gap.index
        };
        Pos::new(gap.column, index)
    }

    fn last_slot(&self, from: usize, to: usize) -> usize {
        let len = self.columns.get(to).map_or(0, |c| c.items.len());
        if from == to {
            len.saturating_sub(1)
        } else {
            len
        }
    }

    /// The intent a key press means.
    ///
    /// With an item up, the arrows, Home and End move it, Space and Enter
    /// drop it, and Escape puts it back. Otherwise the arrows, Home and
    /// End move focus, Space picks the focused item up and Enter
    /// activates it. A disabled board means nothing by any key except
    /// Escape during a drag.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_board::{Board, Column, Intent, Pos, Step};
    /// use durable_ice_core::Key;
    /// let mut b = Board::new([Column::new("a", "A").items(["x"])]);
    /// assert_eq!(b.on_key(Key::ArrowDown), Some(Intent::Step(Step::Down)));
    /// b.focus = Some(Pos::new(0, 0));
    /// assert_eq!(b.on_key(Key::Space), Some(Intent::BeginDrag(Pos::new(0, 0))));
    /// assert_eq!(b.on_key(Key::Enter), Some(Intent::Activate(Pos::new(0, 0))));
    /// ```
    #[must_use]
    pub fn on_key(&self, key: Key) -> Option<Intent> {
        if self.drag.is_some() {
            return match key {
                Key::Escape => Some(Intent::CancelDrag),
                _ if self.disabled => None,
                Key::Space | Key::Enter => Some(Intent::Drop),
                _ => step_for(key).map(Intent::Step),
            };
        }
        if self.disabled {
            return None;
        }
        match key {
            Key::Space => self.focus.map(Intent::BeginDrag),
            Key::Enter => self.focus.map(Intent::Activate),
            _ => step_for(key).map(Intent::Step),
        }
    }

    /// Replaces the columns, keeping focus on the item it was on and a
    /// drag on the item it holds. A drag whose item is gone is dropped,
    /// and a focus whose item is gone moves to the nearest item in its
    /// column.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_board::{Board, Column, Pos};
    /// let mut b = Board::new([Column::new("a", "A").items(["x", "y"])]);
    /// b.focus = Some(Pos::new(0, 1));
    /// b.set_columns(vec![Column::new("a", "A").items(["new", "x", "y"])]);
    /// assert_eq!(b.focus, Some(Pos::new(0, 2)));
    /// ```
    pub fn set_columns(&mut self, columns: Vec<Column>) {
        let focused = self.focus.and_then(|p| self.item(p)).map(|i| i.key.clone());
        let old_focus = self.focus;
        self.columns = columns;

        self.focus = match focused.and_then(|k| self.find(&k)) {
            Some(p) => Some(p),
            None => old_focus.and_then(|p| {
                let len = self.columns.get(p.column)?.items.len();
                (len > 0).then(|| Pos::new(p.column, p.index.min(len - 1)))
            }),
        };

        if let Some(drag) = self.drag.take()
            && let Some(from) = self.find(&drag.item)
        {
            let target = drag.target.filter(|t| {
                self.can_drop(from.column, t.column)
                    && t.index <= self.last_slot(from.column, t.column)
            });
            self.drag = Some(Drag {
                item: drag.item,
                from,
                target,
            });
        }
    }

    fn step_focus(&self, step: Step) -> Option<Pos> {
        let Some(at) = self.focus.filter(|p| self.item(*p).is_some()) else {
            // Nothing focused yet: start at the first item on the board.
            return self
                .columns
                .iter()
                .position(|c| !c.items.is_empty())
                .map(|c| Pos::new(c, 0));
        };
        let len = self.columns[at.column].items.len();
        let to = match step {
            Step::Up => Pos::new(at.column, at.index.checked_sub(1)?),
            Step::Down if at.index + 1 < len => Pos::new(at.column, at.index + 1),
            Step::Down => return None,
            Step::First => Pos::new(at.column, 0),
            Step::Last => Pos::new(at.column, len - 1),
            Step::Left | Step::Right => {
                let column =
                    self.next_column(at.column, step, |c| !self.columns[c].items.is_empty())?;
                let last = self.columns[column].items.len() - 1;
                Pos::new(column, at.index.min(last))
            }
        };
        (to != at).then_some(to)
    }

    fn step_target(&self, drag: &Drag, step: Step) -> Option<Pos> {
        let from = drag.from.column;
        // A drag over nothing steps from where it started.
        let at = drag.target.unwrap_or(drag.from);
        let to = match step {
            Step::Up => Pos::new(at.column, at.index.checked_sub(1)?),
            Step::Down if at.index < self.last_slot(from, at.column) => {
                Pos::new(at.column, at.index + 1)
            }
            Step::Down => return None,
            Step::First => Pos::new(at.column, 0),
            Step::Last => Pos::new(at.column, self.last_slot(from, at.column)),
            Step::Left | Step::Right => {
                // Home is always reachable: putting it back is no move.
                let column =
                    self.next_column(at.column, step, |c| c == from || self.can_drop(from, c))?;
                if column == from && !self.can_drop(from, from) {
                    drag.from
                } else {
                    Pos::new(column, at.index.min(self.last_slot(from, column)))
                }
            }
        };
        let legal = self.can_drop(from, to.column) || to == drag.from;
        (legal && Some(to) != drag.target).then_some(to)
    }

    /// The nearest column left or right of `column` that `ok` accepts.
    fn next_column(&self, column: usize, step: Step, ok: impl Fn(usize) -> bool) -> Option<usize> {
        match step {
            Step::Left => (0..column).rev().find(|&c| ok(c)),
            _ => (column + 1..self.columns.len()).find(|&c| ok(c)),
        }
    }

    fn finish_move(&mut self, drag: Drag, to: Pos) -> Change {
        let item = self.columns[drag.from.column].items.remove(drag.from.index);
        let column = &mut self.columns[to.column].items;
        let index = to.index.min(column.len());
        column.insert(index, item);
        let to = Pos::new(to.column, index);
        self.focus = Some(to);
        Change::Moved {
            item: drag.item,
            from: drag.from,
            to,
        }
    }
}

fn step_for(key: Key) -> Option<Step> {
    match key {
        Key::ArrowUp => Some(Step::Up),
        Key::ArrowDown => Some(Step::Down),
        Key::ArrowLeft => Some(Step::Left),
        Key::ArrowRight => Some(Step::Right),
        Key::Home => Some(Step::First),
        Key::End => Some(Step::Last),
        _ => None,
    }
}

/// What the user can do to a board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// Put the keyboard on the item at `pos`, as a click does.
    Focus(Pos),
    /// Move focus, or with an item up, move the item.
    Step(Step),
    /// Open the item at `pos`: a double click, or Enter.
    Activate(Pos),
    /// Pick up the item at `pos`. Its target starts where it is.
    BeginDrag(Pos),
    /// The pointer is over slot `pos`, or over nothing that takes drops.
    /// A slot index past the end of the column is clamped to it; a
    /// column that refuses the drop targets nothing.
    DragOver(Option<Pos>),
    /// The pointer is over a gap between items as they are drawn, with
    /// the picked-up item still in its old place: gap `n` is above the
    /// `n`th item, and `len` is below the last. The model turns it into
    /// a slot, so a toolkit needs only its item rectangles.
    DragOverGap(Pos),
    /// Put the item down at its target. With no target, or a target
    /// where it already is, this cancels.
    Drop,
    /// Put the item back where it was.
    CancelDrag,
}

/// What can happen to a board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// The keyboard moved to this item.
    Focused(Pos),
    /// The item was activated.
    Activated {
        /// Its key.
        item: String,
        /// Where it is.
        at: Pos,
    },
    /// An item was picked up.
    Grabbed {
        /// Its key.
        item: String,
        /// Where it was.
        from: Pos,
    },
    /// The drop target changed.
    Targeted(Option<Pos>),
    /// An item moved. The model already shows it in its new place.
    Moved {
        /// Its key.
        item: String,
        /// Where it was.
        from: Pos,
        /// Where it is now.
        to: Pos,
    },
    /// A drag ended with nothing moved.
    Cancelled,
}

impl Component for Board {
    const NAME: &'static str = "board";
    type Intent = Intent;
    type Change = Change;

    fn apply(&mut self, intent: Intent) -> Option<Change> {
        if self.disabled && intent != Intent::CancelDrag {
            return None;
        }
        match intent {
            Intent::Focus(pos) => {
                if self.item(pos).is_none() || self.focus == Some(pos) {
                    return None;
                }
                self.focus = Some(pos);
                Some(Change::Focused(pos))
            }
            Intent::Step(step) => match self.drag.clone() {
                Some(drag) => {
                    let to = self.step_target(&drag, step)?;
                    self.drag = Some(Drag {
                        target: Some(to),
                        ..drag
                    });
                    Some(Change::Targeted(Some(to)))
                }
                None => {
                    let to = self.step_focus(step)?;
                    self.focus = Some(to);
                    Some(Change::Focused(to))
                }
            },
            Intent::Activate(at) => {
                let item = self.item(at)?.key.clone();
                self.focus = Some(at);
                Some(Change::Activated { item, at })
            }
            Intent::BeginDrag(from) => {
                if self.drag.is_some() || !self.can_grab(from) {
                    return None;
                }
                let item = self.item(from)?.key.clone();
                self.focus = Some(from);
                self.drag = Some(Drag {
                    item: item.clone(),
                    from,
                    target: Some(from),
                });
                Some(Change::Grabbed { item, from })
            }
            Intent::DragOverGap(gap) => {
                let slot = self.drag.as_ref().map(|d| self.slot_for_gap(d.from, gap))?;
                self.apply(Intent::DragOver(Some(slot)))
            }
            Intent::DragOver(over) => {
                let drag = self.drag.as_ref()?;
                let from = drag.from;
                let target = over.and_then(|p| {
                    self.columns.get(p.column)?;
                    let p = Pos::new(p.column, p.index.min(self.last_slot(from.column, p.column)));
                    // Hovering where it came from is always fine: dropping
                    // there is a no-op, not a refused move.
                    (p == from || self.can_drop(from.column, p.column)).then_some(p)
                });
                let drag = self.drag.as_mut()?;
                if drag.target == target {
                    return None;
                }
                drag.target = target;
                Some(Change::Targeted(target))
            }
            Intent::Drop => {
                let drag = self.drag.take()?;
                match drag.target {
                    Some(to) if to != drag.from && self.item(drag.from).is_some() => {
                        Some(self.finish_move(drag, to))
                    }
                    _ => Some(Change::Cancelled),
                }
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

    /// todo -> doing -> done, with done refusing drops when `locked`.
    fn workflow() -> Board {
        Board::new([
            Column::new("todo", "To do")
                .items(["a", "b", "c"])
                .moves_to(["doing"]),
            Column::new("doing", "Doing").items(["d"]),
            Column::new("done", "Done"),
        ])
    }

    fn grabbed(mut b: Board, at: Pos) -> Board {
        assert!(matches!(
            b.apply(Intent::BeginDrag(at)),
            Some(Change::Grabbed { .. })
        ));
        b
    }

    #[test]
    fn a_pointer_drag_moves_between_allowed_columns() {
        let mut b = grabbed(workflow(), Pos::new(0, 0));
        assert_eq!(
            b.apply(Intent::DragOver(Some(Pos::new(1, 1)))),
            Some(Change::Targeted(Some(Pos::new(1, 1))))
        );
        assert_eq!(
            b.apply(Intent::Drop),
            Some(Change::Moved {
                item: "a".into(),
                from: Pos::new(0, 0),
                to: Pos::new(1, 1)
            })
        );
        let keys = |c: usize| {
            b.columns[c]
                .items
                .iter()
                .map(|i| i.key.as_str())
                .collect::<Vec<_>>()
        };
        assert_eq!(keys(0), ["b", "c"]);
        assert_eq!(keys(1), ["d", "a"]);
        assert_eq!(b.focus, Some(Pos::new(1, 1)));
        assert_eq!(b.drag, None);
    }

    #[test]
    fn a_refused_column_targets_nothing_and_dropping_cancels() {
        let mut b = grabbed(workflow(), Pos::new(0, 0));
        assert_eq!(
            b.apply(Intent::DragOver(Some(Pos::new(2, 0)))),
            Some(Change::Targeted(None))
        );
        assert_eq!(b.apply(Intent::Drop), Some(Change::Cancelled));
        assert_eq!(
            b,
            Board {
                focus: Some(Pos::new(0, 0)),
                ..workflow()
            }
        );
    }

    #[test]
    fn dropping_where_it_started_moves_nothing() {
        let mut b = grabbed(workflow(), Pos::new(0, 1));
        assert_eq!(b.apply(Intent::Drop), Some(Change::Cancelled));
        assert_eq!(b.columns, workflow().columns);
    }

    #[test]
    fn reordering_within_a_column_needs_reorder() {
        let mut b = grabbed(workflow(), Pos::new(0, 0));
        assert_eq!(
            b.apply(Intent::DragOver(Some(Pos::new(0, 2)))),
            Some(Change::Targeted(None))
        );

        let mut b = grabbed(workflow().reorder(true), Pos::new(0, 0));
        // Past the end clamps to the last slot, which in its own column is
        // len - 1.
        b.apply(Intent::DragOver(Some(Pos::new(0, 9))));
        assert_eq!(b.drag.as_ref().unwrap().target, Some(Pos::new(0, 2)));
        b.apply(Intent::Drop);
        let keys: Vec<_> = b.columns[0].items.iter().map(|i| i.key.as_str()).collect();
        assert_eq!(keys, ["b", "c", "a"]);
    }

    #[test]
    fn a_disabled_item_or_column_refuses() {
        let mut b = workflow();
        b.columns[0].items[1].disabled = true;
        assert_eq!(b.apply(Intent::BeginDrag(Pos::new(0, 1))), None);
        b.columns[1].disabled = true;
        let mut b = grabbed(b, Pos::new(0, 0));
        assert_eq!(
            b.apply(Intent::DragOver(Some(Pos::new(1, 0)))),
            Some(Change::Targeted(None))
        );
    }

    #[test]
    fn gaps_as_drawn_become_slots() {
        let mut b = grabbed(workflow().reorder(true), Pos::new(0, 0));
        // Below "b" (the gap after item 1) is slot 1 once "a" is lifted out.
        b.apply(Intent::DragOverGap(Pos::new(0, 2)));
        assert_eq!(b.drag.as_ref().unwrap().target, Some(Pos::new(0, 1)));
        // Gaps around the lifted item itself are where it already is.
        b.apply(Intent::DragOverGap(Pos::new(0, 1)));
        assert_eq!(b.drag.as_ref().unwrap().target, Some(Pos::new(0, 0)));
        // Other columns take the gap as is.
        b.apply(Intent::DragOverGap(Pos::new(1, 1)));
        assert_eq!(b.drag.as_ref().unwrap().target, Some(Pos::new(1, 1)));
        b.apply(Intent::Drop);
        assert_eq!(b.columns[1].items[1].key, "a");
        assert_eq!(
            b.apply(Intent::DragOverGap(Pos::new(1, 0))),
            None,
            "no drag"
        );
    }

    #[test]
    fn hovering_over_nothing_then_back() {
        let mut b = grabbed(workflow(), Pos::new(1, 0));
        assert_eq!(
            b.apply(Intent::DragOver(None)),
            Some(Change::Targeted(None))
        );
        assert_eq!(b.apply(Intent::DragOver(None)), None);
        assert_eq!(
            b.apply(Intent::DragOver(Some(Pos::new(2, 0)))),
            Some(Change::Targeted(Some(Pos::new(2, 0))))
        );
    }

    #[test]
    fn keyboard_focus_moves_through_items() {
        let mut b = workflow();
        assert_eq!(
            b.apply(Intent::Step(Step::Down)),
            Some(Change::Focused(Pos::new(0, 0)))
        );
        b.apply(Intent::Step(Step::Down));
        b.apply(Intent::Step(Step::Down));
        assert_eq!(
            b.apply(Intent::Step(Step::Down)),
            None,
            "stops at the bottom"
        );
        assert_eq!(b.focus, Some(Pos::new(0, 2)));
        // Across to a shorter column clamps the index; the empty column
        // is skipped.
        assert_eq!(
            b.apply(Intent::Step(Step::Right)),
            Some(Change::Focused(Pos::new(1, 0)))
        );
        assert_eq!(b.apply(Intent::Step(Step::Right)), None);
        b.apply(Intent::Step(Step::Left));
        assert_eq!(
            b.apply(Intent::Step(Step::Last)),
            Some(Change::Focused(Pos::new(0, 2)))
        );
        assert_eq!(
            b.apply(Intent::Step(Step::First)),
            Some(Change::Focused(Pos::new(0, 0)))
        );
    }

    #[test]
    fn a_keyboard_drag_steps_only_to_legal_columns() {
        let mut b = workflow();
        b.focus = Some(Pos::new(0, 1));
        let space = b.on_key(Key::Space).unwrap();
        assert_eq!(
            b.apply(space),
            Some(Change::Grabbed {
                item: "b".into(),
                from: Pos::new(0, 1)
            })
        );
        // Right lands in "doing", the one legal column, at the same height
        // clamped to its slots (0..=1).
        assert_eq!(
            b.apply(Intent::Step(Step::Right)),
            Some(Change::Targeted(Some(Pos::new(1, 1))))
        );
        // "done" is not reachable from "todo".
        assert_eq!(b.apply(Intent::Step(Step::Right)), None);
        // Back left reaches the starting point, which is allowed.
        assert_eq!(
            b.apply(Intent::Step(Step::Left)),
            Some(Change::Targeted(Some(Pos::new(0, 1))))
        );
        b.apply(Intent::Step(Step::Right));
        b.apply(Intent::Step(Step::Up));
        let enter = b.on_key(Key::Enter).unwrap();
        assert_eq!(
            b.apply(enter),
            Some(Change::Moved {
                item: "b".into(),
                from: Pos::new(0, 1),
                to: Pos::new(1, 0)
            })
        );
    }

    #[test]
    fn escape_cancels_a_keyboard_drag() {
        let mut b = grabbed(workflow(), Pos::new(0, 0));
        b.apply(Intent::Step(Step::Right));
        assert_eq!(b.on_key(Key::Escape), Some(Intent::CancelDrag));
        assert_eq!(b.apply(Intent::CancelDrag), Some(Change::Cancelled));
        assert_eq!(b.columns, workflow().columns);
        assert_eq!(b.apply(Intent::CancelDrag), None);
    }

    #[test]
    fn activate_reports_the_item() {
        let mut b = workflow();
        assert_eq!(
            b.apply(Intent::Activate(Pos::new(1, 0))),
            Some(Change::Activated {
                item: "d".into(),
                at: Pos::new(1, 0)
            })
        );
        assert_eq!(b.apply(Intent::Activate(Pos::new(2, 0))), None);
    }

    #[test]
    fn a_disabled_board_refuses_all_but_cancel() {
        let mut b = grabbed(workflow(), Pos::new(0, 0));
        b.disabled = true;
        assert_eq!(b.apply(Intent::Step(Step::Right)), None);
        assert_eq!(b.apply(Intent::Drop), None);
        assert_eq!(b.on_key(Key::Space), None);
        assert_eq!(b.on_key(Key::Escape), Some(Intent::CancelDrag));
        assert_eq!(b.apply(Intent::CancelDrag), Some(Change::Cancelled));
        assert_eq!(b.on_key(Key::ArrowDown), None);
    }

    #[test]
    fn only_one_drag_at_a_time() {
        let mut b = grabbed(workflow(), Pos::new(0, 0));
        assert_eq!(b.apply(Intent::BeginDrag(Pos::new(1, 0))), None);
    }

    #[test]
    fn set_columns_follows_items_by_key() {
        let mut b = grabbed(workflow(), Pos::new(0, 1));
        b.apply(Intent::Step(Step::Right));
        b.set_columns(vec![
            Column::new("todo", "To do")
                .items(["z", "a", "b"])
                .moves_to(["doing"]),
            Column::new("doing", "Doing").items(["d"]),
        ]);
        assert_eq!(b.focus, Some(Pos::new(0, 2)));
        let drag = b.drag.clone().unwrap();
        assert_eq!(drag.from, Pos::new(0, 2));
        assert_eq!(drag.target, Some(Pos::new(1, 1)));

        // The dragged item vanishing ends the drag; focus falls back to
        // the nearest item in its column.
        b.set_columns(vec![Column::new("todo", "To do").items(["z"])]);
        assert_eq!(b.drag, None);
        assert_eq!(b.focus, Some(Pos::new(0, 0)));
        b.set_columns(vec![Column::new("todo", "To do")]);
        assert_eq!(b.focus, None);
    }

    #[test]
    fn stale_positions_are_tolerated() {
        let mut b = workflow();
        b.focus = Some(Pos::new(7, 7));
        assert_eq!(
            b.apply(Intent::Step(Step::Down)),
            Some(Change::Focused(Pos::new(0, 0)))
        );
        assert_eq!(b.apply(Intent::Focus(Pos::new(0, 9))), None);
        assert_eq!(b.apply(Intent::BeginDrag(Pos::new(9, 0))), None);
        assert!(!b.can_drop(0, 9));
    }
}
