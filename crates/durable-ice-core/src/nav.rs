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
    /// leaves left and right to whatever contains it.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_core::{Key, Move, Orientation};
    /// assert_eq!(Move::from_key(Key::ArrowRight, Orientation::Horizontal), Some(Move::Next));
    /// assert_eq!(Move::from_key(Key::ArrowRight, Orientation::Vertical), None);
    /// assert_eq!(Move::from_key(Key::End, Orientation::Vertical), Some(Move::Last));
    /// ```
    pub fn from_key(key: Key, orientation: Orientation) -> Option<Move> {
        match (key, orientation) {
            (Key::ArrowRight, Orientation::Horizontal)
            | (Key::ArrowDown, Orientation::Vertical) => Some(Move::Next),
            (Key::ArrowLeft, Orientation::Horizontal) | (Key::ArrowUp, Orientation::Vertical) => {
                Some(Move::Prev)
            }
            (Key::Home | Key::PageUp, _) => Some(Move::First),
            (Key::End | Key::PageDown, _) => Some(Move::Last),
            _ => None,
        }
    }
}

/// Where the current item goes.
///
/// `current` is `None` when nothing is current yet (a radio group with no
/// choice): `Next` then lands on the first enabled item and `Prev` on the
/// last. With `wrap`, `Next` from the last enabled item goes to the first,
/// and `Prev` the other way; without it, they stay put.
///
/// Returns `None` if no item is enabled, or the move goes nowhere.
///
/// # Examples
///
/// ```
/// use durable_ice_core::nav::{step, Move};
/// let disabled = |i: usize| i == 1;
/// assert_eq!(step(Some(0), 4, Move::Next, true, disabled), Some(2));
/// assert_eq!(step(Some(3), 4, Move::Next, true, disabled), Some(0));
/// assert_eq!(step(Some(3), 4, Move::Next, false, disabled), None);
/// assert_eq!(step(None, 4, Move::Prev, true, disabled), Some(3));
/// ```
pub fn step(
    current: Option<usize>,
    len: usize,
    movement: Move,
    wrap: bool,
    disabled: impl Fn(usize) -> bool,
) -> Option<usize> {
    let enabled = |i: &usize| !disabled(*i);
    let found = match (movement, current) {
        (Move::First, _) | (Move::Next, None) => (0..len).find(enabled),
        (Move::Last, _) | (Move::Prev, None) => (0..len).rev().find(enabled),
        (Move::Next, Some(c)) => {
            let after = (c + 1..len).find(enabled);
            if wrap {
                after.or_else(|| (0..c.min(len)).find(enabled))
            } else {
                after
            }
        }
        (Move::Prev, Some(c)) => {
            let before = (0..c.min(len)).rev().find(enabled);
            if wrap {
                before.or_else(|| (c + 1..len).rev().find(enabled))
            } else {
                before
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
        assert_eq!(step(Some(0), 5, Move::Next, false, disabled), Some(3));
        assert_eq!(step(Some(3), 5, Move::Prev, false, disabled), Some(0));
    }

    #[test]
    fn first_and_last_skip_disabled_items() {
        let disabled = |i: usize| i == 0 || i == 4;
        assert_eq!(step(Some(2), 5, Move::First, false, disabled), Some(1));
        assert_eq!(step(Some(2), 5, Move::Last, false, disabled), Some(3));
    }

    #[test]
    fn wrapping_is_optional() {
        assert_eq!(step(Some(2), 3, Move::Next, true, NONE), Some(0));
        assert_eq!(step(Some(2), 3, Move::Next, false, NONE), None);
        assert_eq!(step(Some(0), 3, Move::Prev, true, NONE), Some(2));
        assert_eq!(step(Some(0), 3, Move::Prev, false, NONE), None);
    }

    #[test]
    fn a_move_that_lands_on_the_current_item_is_no_move() {
        assert_eq!(step(Some(0), 3, Move::First, false, NONE), None);
        // The only enabled item, wrapping round to itself.
        assert_eq!(step(Some(1), 3, Move::Next, true, |i| i != 1), None);
    }

    #[test]
    fn nothing_current_starts_from_an_end() {
        assert_eq!(step(None, 3, Move::Next, false, NONE), Some(0));
        assert_eq!(step(None, 3, Move::Prev, false, NONE), Some(2));
    }

    #[test]
    fn nothing_enabled_or_empty_goes_nowhere() {
        assert_eq!(step(None, 3, Move::Next, true, |_| true), None);
        assert_eq!(step(None, 0, Move::First, true, NONE), None);
    }

    #[test]
    fn a_current_index_past_the_end_is_tolerated() {
        // The item list shrank under the current index.
        assert_eq!(step(Some(9), 3, Move::Prev, false, NONE), Some(2));
        assert_eq!(step(Some(9), 3, Move::Next, true, NONE), Some(0));
    }

    #[test]
    fn keys_follow_orientation() {
        use Orientation::*;
        assert_eq!(Move::from_key(Key::ArrowDown, Vertical), Some(Move::Next));
        assert_eq!(Move::from_key(Key::ArrowUp, Vertical), Some(Move::Prev));
        assert_eq!(Move::from_key(Key::ArrowDown, Horizontal), None);
        assert_eq!(Move::from_key(Key::ArrowLeft, Horizontal), Some(Move::Prev));
        assert_eq!(Move::from_key(Key::Enter, Horizontal), None);
    }
}
