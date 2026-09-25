//! Roving-index keyboard navigation.
//!
//! Tabs, radio groups and select menus all keep one current item among
//! several and move it with the arrow keys, skipping items that are
//! disabled. The WAI-ARIA authoring practices describe the same behavior
//! for all three; this module is that behavior once.

use crate::Key;

/// Which arrow keys move between items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Orientation {
    /// Left and right arrows: a tab bar, a row of radios.
    #[default]
    Horizontal,
    /// Up and down arrows: a vertical tab list, a menu.
    Vertical,
}

/// What a move does at the ends of the items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ends {
    /// Past the last enabled item is the first, and back: a tab bar, a
    /// radio group.
    #[default]
    Wrap,
    /// The ends are walls: a move past them goes nowhere, as in a native
    /// select list.
    Stop,
}

/// A movement of the current item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Move {
    /// To the next enabled item.
    Next,
    /// To the previous enabled item.
    Prev,
    /// To the first enabled item.
    First,
    /// To the last enabled item.
    Last,
}

impl Move {
    /// The movement a key means for items laid out in `orientation`.
    ///
    /// Arrows across the orientation mean nothing, so a vertical list
    /// leaves left and right to whatever contains it. Page Up and Page
    /// Down mean nothing here either: what a page is depends on the
    /// component, so each maps them itself if it wants them.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_core::{Key, Move, Orientation};
    /// assert_eq!(Move::from_key(Key::ArrowRight, Orientation::Horizontal), Some(Move::Next));
    /// assert_eq!(Move::from_key(Key::ArrowRight, Orientation::Vertical), None);
    /// assert_eq!(Move::from_key(Key::End, Orientation::Vertical), Some(Move::Last));
    /// ```
    #[must_use]
    pub fn from_key(key: Key, orientation: Orientation) -> Option<Move> {
        match (key, orientation) {
            (Key::ArrowRight, Orientation::Horizontal)
            | (Key::ArrowDown, Orientation::Vertical) => Some(Move::Next),
            (Key::ArrowLeft, Orientation::Horizontal) | (Key::ArrowUp, Orientation::Vertical) => {
                Some(Move::Prev)
            }
            (Key::Home, _) => Some(Move::First),
            (Key::End, _) => Some(Move::Last),
            _ => None,
        }
    }
}

/// Where the current item goes.
///
/// `current` is `None` when nothing is current yet (a radio group with no
/// choice): `Next` then lands on the first enabled item and `Prev` on the
/// last. With [`Ends::Wrap`], `Next` from the last enabled item goes to
/// the first, and `Prev` the other way; with [`Ends::Stop`], they stay
/// put.
///
/// Returns `None` if no item is enabled, or the move goes nowhere.
///
/// # Examples
///
/// ```
/// use durable_ice_core::nav::{step, Ends, Move};
/// let disabled = |i: usize| i == 1;
/// assert_eq!(step(Some(0), 4, Move::Next, Ends::Wrap, disabled), Some(2));
/// assert_eq!(step(Some(3), 4, Move::Next, Ends::Wrap, disabled), Some(0));
/// assert_eq!(step(Some(3), 4, Move::Next, Ends::Stop, disabled), None);
/// assert_eq!(step(None, 4, Move::Prev, Ends::Wrap, disabled), Some(3));
/// ```
pub fn step(
    current: Option<usize>,
    len: usize,
    movement: Move,
    ends: Ends,
    disabled: impl Fn(usize) -> bool,
) -> Option<usize> {
    let enabled = |i: &usize| !disabled(*i);
    let found = match (movement, current) {
        (Move::First, _) | (Move::Next, None) => (0..len).find(enabled),
        (Move::Last, _) | (Move::Prev, None) => (0..len).rev().find(enabled),
        (Move::Next, Some(c)) => {
            let after = (c.saturating_add(1)..len).find(enabled);
            match ends {
                Ends::Wrap => after.or_else(|| (0..c.min(len)).find(enabled)),
                Ends::Stop => after,
            }
        }
        (Move::Prev, Some(c)) => {
            let before = (0..c.min(len)).rev().find(enabled);
            match ends {
                Ends::Wrap => before.or_else(|| (c.saturating_add(1)..len).rev().find(enabled)),
                Ends::Stop => before,
            }
        }
    };
    found.filter(|&i| Some(i) != current)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: fn(usize) -> bool = |_| false;

    #[test]
    fn next_and_prev_skip_disabled_items() {
        let disabled = |i: usize| i == 1 || i == 2;
        assert_eq!(step(Some(0), 5, Move::Next, Ends::Stop, disabled), Some(3));
        assert_eq!(step(Some(3), 5, Move::Prev, Ends::Stop, disabled), Some(0));
    }

    #[test]
    fn first_and_last_skip_disabled_items() {
        let disabled = |i: usize| i == 0 || i == 4;
        assert_eq!(step(Some(2), 5, Move::First, Ends::Stop, disabled), Some(1));
        assert_eq!(step(Some(2), 5, Move::Last, Ends::Stop, disabled), Some(3));
    }

    #[test]
    fn wrapping_is_optional() {
        assert_eq!(step(Some(2), 3, Move::Next, Ends::Wrap, NONE), Some(0));
        assert_eq!(step(Some(2), 3, Move::Next, Ends::Stop, NONE), None);
        assert_eq!(step(Some(0), 3, Move::Prev, Ends::Wrap, NONE), Some(2));
        assert_eq!(step(Some(0), 3, Move::Prev, Ends::Stop, NONE), None);
    }

    #[test]
    fn a_move_that_lands_on_the_current_item_is_no_move() {
        assert_eq!(step(Some(0), 3, Move::First, Ends::Stop, NONE), None);
        // The only enabled item, wrapping round to itself.
        assert_eq!(step(Some(1), 3, Move::Next, Ends::Wrap, |i| i != 1), None);
    }

    #[test]
    fn nothing_current_starts_from_an_end() {
        assert_eq!(step(None, 3, Move::Next, Ends::Stop, NONE), Some(0));
        assert_eq!(step(None, 3, Move::Prev, Ends::Stop, NONE), Some(2));
    }

    #[test]
    fn nothing_enabled_or_empty_goes_nowhere() {
        assert_eq!(step(None, 3, Move::Next, Ends::Wrap, |_| true), None);
        assert_eq!(step(None, 0, Move::First, Ends::Wrap, NONE), None);
    }

    #[test]
    fn a_current_index_past_the_end_is_tolerated() {
        // The item list shrank under the current index.
        assert_eq!(step(Some(9), 3, Move::Prev, Ends::Stop, NONE), Some(2));
        assert_eq!(step(Some(9), 3, Move::Next, Ends::Wrap, NONE), Some(0));
    }

    #[test]
    fn keys_follow_orientation() {
        use Orientation::*;
        assert_eq!(Move::from_key(Key::ArrowDown, Vertical), Some(Move::Next));
        assert_eq!(Move::from_key(Key::ArrowUp, Vertical), Some(Move::Prev));
        assert_eq!(Move::from_key(Key::ArrowDown, Horizontal), None);
        assert_eq!(Move::from_key(Key::ArrowLeft, Horizontal), Some(Move::Prev));
        assert_eq!(Move::from_key(Key::Enter, Horizontal), None);
        assert_eq!(Move::from_key(Key::PageDown, Vertical), None);
        assert_eq!(Move::from_key(Key::PageUp, Horizontal), None);
    }

    #[test]
    fn the_largest_index_does_not_overflow() {
        assert_eq!(
            step(Some(usize::MAX), 3, Move::Next, Ends::Wrap, NONE),
            Some(0)
        );
        assert_eq!(
            step(Some(usize::MAX), 3, Move::Next, Ends::Stop, NONE),
            None
        );
        assert_eq!(
            step(Some(usize::MAX), 3, Move::Prev, Ends::Wrap, NONE),
            Some(2)
        );
    }
}
