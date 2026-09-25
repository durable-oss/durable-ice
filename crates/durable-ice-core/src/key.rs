//! A toolkit-neutral key.

/// The keys headless components react to.
///
/// Only keys that mean something to a component are here; each adapter
/// maps its toolkit's key events onto this and drops the rest. Named for
/// what the key is, not what it does: `ArrowRight` moves to the next tab
/// in a horizontal tab list and does nothing in a vertical one, and that
/// decision belongs to the component (see [`crate::Move::from_key`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// Up arrow.
    ArrowUp,
    /// Down arrow.
    ArrowDown,
    /// Left arrow.
    ArrowLeft,
    /// Right arrow.
    ArrowRight,
    /// Home.
    Home,
    /// End.
    End,
    /// Page up.
    PageUp,
    /// Page down.
    PageDown,
    /// Enter or Return.
    Enter,
    /// Space bar.
    Space,
    /// Escape.
    Escape,
}
