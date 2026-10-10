//! A headless menu button: a trigger that opens a list of commands.
//!
//! The model follows the WAI-ARIA "menu button" pattern. The trigger
//! opens a list of items; one of them may be *highlighted* (the item
//! Enter would activate), and activating an item closes the list and
//! reports which one. Unlike a select, a menu keeps no value: choosing
//! an item is a command, and what it does is up to the app.
//!
//! Opening with the pointer highlights nothing, so no item looks chosen
//! before the pointer reaches it. Opening with the keyboard highlights
//! the first item (Enter, Space, Down) or the last (Up), as WAI-ARIA
//! asks. Moving the highlight wraps round the ends, skipping disabled
//! items.
//!
//! Styled under four names:
//!
//! - `menu` ([`Component::NAME`]), the trigger. Drawn in the `hover`,
//!   `active` and `disabled` states, and `focus` while the list is open.
//! - `menu-list` ([`LIST`]), the panel the items sit on.
//! - `menu-item` ([`ITEM`]), each item. The highlighted item is drawn in
//!   the `hover` state, whether the pointer or the keyboard put it there;
//!   a disabled item in `disabled`.
//! - `menu-separator` ([`SEPARATOR`]), the rule drawn above an item made
//!   with [`MenuItem::separated`]. Its background is the rule's color.
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_menu::{Change, Intent, Menu, MenuItem};
//! use durable_ice_core::{Component, Move};
//!
//! let mut file = Menu::new("File", ["Open", "Save"]).item(MenuItem::new("Quit").separated(true));
//! assert_eq!(file.apply(Intent::Open), Some(Change::Opened));
//! assert_eq!(file.highlighted, None);
//!
//! file.apply(Intent::Move(Move::Prev));
//! assert_eq!(file.highlighted, Some(2), "up from nothing wraps to the last item");
//! assert_eq!(file.apply(Intent::ActivateHighlighted), Some(Change::Activated(2)));
//! assert!(!file.open);
//! ```

#![forbid(unsafe_code)]

use durable_ice_core::nav::{self, Ends, Move, Orientation};
use durable_ice_core::{Component, Key};

/// The name the open list's panel is styled under.
pub const LIST: &str = "menu-list";

/// The name each item is styled under. The highlighted item is drawn in
/// the `hover` state.
pub const ITEM: &str = "menu-item";

/// The name the rule above a separated item is styled under.
pub const SEPARATOR: &str = "menu-separator";

/// One command in a menu.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MenuItem {
    /// The text shown for the item.
    pub label: String,
    /// Whether the item can be highlighted or activated. A disabled item
    /// is still listed, so users can see the command exists.
    pub disabled: bool,
    /// Whether a rule is drawn above the item, starting a new group.
    /// Ignored on the first item.
    pub separated: bool,
}

impl MenuItem {
    /// An enabled item labelled `label`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_menu::MenuItem;
    /// let item = MenuItem::new("Quit");
    /// assert_eq!(item.label, "Quit");
    /// assert!(!item.disabled && !item.separated);
    /// ```
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            ..Self::default()
        }
    }

    /// Sets whether the item is disabled.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_menu::MenuItem;
    /// assert!(MenuItem::new("Paste").disabled(true).disabled);
    /// ```
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Sets whether a rule is drawn above the item.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_menu::MenuItem;
    /// assert!(MenuItem::new("Quit").separated(true).separated);
    /// ```
    #[must_use]
    pub fn separated(mut self, separated: bool) -> Self {
        self.separated = separated;
        self
    }
}

impl From<&str> for MenuItem {
    fn from(label: &str) -> Self {
        Self::new(label)
    }
}

impl From<String> for MenuItem {
    fn from(label: String) -> Self {
        Self::new(label)
    }
}

/// A menu button's model.
///
/// The fields are public so an app can read and set them directly: set
/// `items[i].disabled` as commands become available, and read `open` and
/// `highlighted` to draw a list of its own. Indices past the end of
/// `items` are tolerated and treated as nothing, so shrinking the list
/// never needs fixing up first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Menu {
    /// What the trigger shows: a name ("File") or a glyph ("☰").
    pub label: String,
    /// The items, in list order.
    pub items: Vec<MenuItem>,
    /// Whether the list is showing.
    pub open: bool,
    /// The item Enter would activate while the list is open. `None`
    /// while closed, and after opening with the pointer.
    pub highlighted: Option<usize>,
    /// Whether the menu refuses every intent.
    pub disabled: bool,
}

impl Menu {
    /// A closed, enabled menu with trigger `label`, over `items`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_menu::{Menu, MenuItem};
    /// let m = Menu::new("Edit", ["Cut".into(), MenuItem::new("Paste").disabled(true)]);
    /// assert_eq!(m.label, "Edit");
    /// assert_eq!(m.items.len(), 2);
    /// assert!(!m.open);
    /// ```
    pub fn new<I: Into<MenuItem>>(
        label: impl Into<String>,
        items: impl IntoIterator<Item = I>,
    ) -> Self {
        Self {
            label: label.into(),
            items: items.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    /// Adds `item` to the end of the list.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_menu::{Menu, MenuItem};
    /// let m = Menu::new("File", ["Open"]).item(MenuItem::new("Quit").separated(true));
    /// assert_eq!(m.items[1].label, "Quit");
    /// ```
    #[must_use]
    pub fn item(mut self, item: impl Into<MenuItem>) -> Self {
        self.items.push(item.into());
        self
    }

    /// Sets whether the menu is disabled.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_menu::{Intent, Menu};
    /// use durable_ice_core::Component;
    /// let mut m = Menu::new("File", ["Open"]).disabled(true);
    /// assert_eq!(m.apply(Intent::Open), None);
    /// ```
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether item `index` exists and can be highlighted or activated.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_menu::{Menu, MenuItem};
    /// let m = Menu::new("Edit", ["Cut".into(), MenuItem::new("Paste").disabled(true)]);
    /// assert!(m.is_available(0));
    /// assert!(!m.is_available(1));
    /// assert!(!m.is_available(2));
    /// ```
    #[must_use]
    pub fn is_available(&self, index: usize) -> bool {
        self.items.get(index).is_some_and(|i| !i.disabled)
    }

    /// The intent a key press means, given whether the list is open.
    ///
    /// Follows the WAI-ARIA menu button pattern. While closed, Enter,
    /// Space and Down open the list at the first item, and Up at the
    /// last. While open, Up and Down move the highlight, wrapping round
    /// the ends, Home and End jump to the first or last item, Enter and
    /// Space activate the highlighted item, and Escape closes the list.
    ///
    /// A disabled menu means nothing by any key, except Escape while its
    /// list is open: a list left open when the menu was disabled can
    /// still be closed.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_menu::{Intent, Menu};
    /// use durable_ice_core::{Key, Move};
    /// let mut m = Menu::new("File", ["Open", "Save"]);
    /// assert_eq!(m.on_key(Key::Enter), Some(Intent::Move(Move::First)));
    /// m.open = true;
    /// assert_eq!(m.on_key(Key::ArrowDown), Some(Intent::Move(Move::Next)));
    /// assert_eq!(m.on_key(Key::Enter), Some(Intent::ActivateHighlighted));
    /// assert_eq!(m.on_key(Key::Escape), Some(Intent::Close));
    /// ```
    pub fn on_key(&self, key: Key) -> Option<Intent> {
        if self.open {
            match key {
                Key::Escape => Some(Intent::Close),
                _ if self.disabled => None,
                Key::Enter | Key::Space => Some(Intent::ActivateHighlighted),
                _ => Move::from_key(key, Orientation::Vertical).map(Intent::Move),
            }
        } else if self.disabled {
            None
        } else {
            match key {
                Key::Enter | Key::Space | Key::ArrowDown => Some(Intent::Move(Move::First)),
                Key::ArrowUp => Some(Intent::Move(Move::Last)),
                _ => None,
            }
        }
    }

    /// Where the highlight goes by `movement`, from `from`, wrapping.
    fn step(&self, from: Option<usize>, movement: Move) -> Option<usize> {
        nav::step(from, self.items.len(), movement, Ends::Wrap, |i| {
            !self.is_available(i)
        })
    }

    fn close(&mut self) {
        self.open = false;
        self.highlighted = None;
    }
}

/// What the user can do to a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// Show the list with nothing highlighted: the trigger was clicked.
    Open,
    /// Hide the list without activating anything. The one intent a
    /// disabled menu accepts, so a list open when the menu is disabled
    /// can close.
    Close,
    /// [`Intent::Open`] if closed, [`Intent::Close`] if open.
    Toggle,
    /// Highlight an item: the pointer is over it. Refused while closed
    /// and for disabled or missing items.
    Highlight(usize),
    /// Move the highlight, skipping disabled items and wrapping round the
    /// ends.
    ///
    /// While closed this opens the list, as the keyboard does in the
    /// WAI-ARIA menu button: [`Move::Next`] and [`Move::First`] open at
    /// the first enabled item, [`Move::Prev`] and [`Move::Last`] at the
    /// last.
    Move(Move),
    /// Activate an item: close the list and report it. Works while closed
    /// too, for an app that binds a shortcut to a menu's command.
    Activate(usize),
    /// Activate the highlighted item: Enter while open. With nothing
    /// highlighted, does nothing.
    ActivateHighlighted,
}

/// What can happen to a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The list opened.
    Opened,
    /// The list closed without activating anything.
    Closed,
    /// The highlight moved to this item.
    Highlighted(usize),
    /// This item was activated. The list is closed too; that close is not
    /// reported separately.
    Activated(usize),
}

impl Component for Menu {
    const NAME: &'static str = "menu";
    type Intent = Intent;
    type Change = Change;

    fn apply(&mut self, intent: Intent) -> Option<Change> {
        if self.disabled && intent != Intent::Close {
            return None;
        }
        match intent {
            Intent::Open if self.open => None,
            Intent::Open => {
                self.open = true;
                self.highlighted = None;
                Some(Change::Opened)
            }
            Intent::Close if !self.open => None,
            Intent::Close => {
                self.close();
                Some(Change::Closed)
            }
            Intent::Toggle if self.open => self.apply(Intent::Close),
            Intent::Toggle => self.apply(Intent::Open),
            Intent::Highlight(i) => {
                if self.open && self.is_available(i) && self.highlighted != Some(i) {
                    self.highlighted = Some(i);
                    Some(Change::Highlighted(i))
                } else {
                    None
                }
            }
            Intent::Move(movement) if !self.open => {
                self.open = true;
                self.highlighted = match movement {
                    Move::Next | Move::First => self.step(None, Move::First),
                    Move::Prev | Move::Last => self.step(None, Move::Last),
                };
                Some(Change::Opened)
            }
            Intent::Move(movement) => {
                let i = self.step(self.highlighted, movement)?;
                if self.highlighted == Some(i) {
                    return None;
                }
                self.highlighted = Some(i);
                Some(Change::Highlighted(i))
            }
            Intent::Activate(i) if !self.is_available(i) => None,
            Intent::Activate(i) => {
                self.close();
                Some(Change::Activated(i))
            }
            Intent::ActivateHighlighted if !self.open => None,
            Intent::ActivateHighlighted => match self.highlighted {
                Some(i) => self.apply(Intent::Activate(i)),
                None => None,
            },
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    /// Five items with the second and fourth disabled.
    fn gappy() -> Menu {
        Menu::new(
            "Menu",
            [
                MenuItem::new("a"),
                MenuItem::new("b").disabled(true),
                MenuItem::new("c"),
                MenuItem::new("d").disabled(true),
                MenuItem::new("e").separated(true),
            ],
        )
    }

    fn opened(mut m: Menu) -> Menu {
        assert_eq!(m.apply(Intent::Open), Some(Change::Opened));
        m
    }

    #[test]
    fn builders_set_fields() {
        let m = Menu::new("File", ["x"]).item("y").disabled(true);
        assert_eq!(m.label, "File");
        assert_eq!(m.items, [MenuItem::new("x"), MenuItem::new("y")]);
        assert!(m.disabled);
        assert!(!m.open);
        assert_eq!(m.highlighted, None);
        let i: MenuItem = String::from("z").into();
        assert_eq!(i, MenuItem::new("z"));
    }

    #[test]
    fn open_close_and_toggle() {
        let mut m = gappy();
        assert_eq!(m.apply(Intent::Close), None);
        assert_eq!(m.apply(Intent::Open), Some(Change::Opened));
        assert!(m.open);
        assert_eq!(
            m.highlighted, None,
            "the pointer opens with nothing highlighted"
        );
        assert_eq!(m.apply(Intent::Open), None);
        assert_eq!(m.apply(Intent::Close), Some(Change::Closed));
        assert!(!m.open);
        assert_eq!(m.apply(Intent::Toggle), Some(Change::Opened));
        assert_eq!(m.apply(Intent::Toggle), Some(Change::Closed));
    }

    #[test]
    fn closing_forgets_the_highlight() {
        let mut m = opened(gappy());
        m.apply(Intent::Highlight(2));
        m.apply(Intent::Close);
        assert_eq!(m.highlighted, None);
        m.apply(Intent::Open);
        assert_eq!(m.highlighted, None);
    }

    #[test]
    fn moving_while_closed_opens_at_an_end() {
        for (movement, expected) in [
            (Move::Next, 0),
            (Move::First, 0),
            (Move::Prev, 4),
            (Move::Last, 4),
        ] {
            let mut m = gappy();
            assert_eq!(m.apply(Intent::Move(movement)), Some(Change::Opened));
            assert_eq!(m.highlighted, Some(expected), "{movement:?}");
        }
        let mut first_disabled = gappy();
        first_disabled.items[0].disabled = true;
        first_disabled.apply(Intent::Move(Move::First));
        assert_eq!(first_disabled.highlighted, Some(2));
    }

    #[test]
    fn moves_skip_disabled_items_and_wrap() {
        let mut m = opened(gappy());
        assert_eq!(
            m.apply(Intent::Move(Move::Next)),
            Some(Change::Highlighted(0)),
            "down from nothing is the first item"
        );
        m.apply(Intent::Move(Move::Next));
        assert_eq!(m.highlighted, Some(2));
        m.apply(Intent::Move(Move::Next));
        assert_eq!(m.highlighted, Some(4));
        m.apply(Intent::Move(Move::Next));
        assert_eq!(m.highlighted, Some(0), "wraps past the end");
        m.apply(Intent::Move(Move::Prev));
        assert_eq!(m.highlighted, Some(4), "wraps past the start");
        m.apply(Intent::Move(Move::First));
        assert_eq!(m.highlighted, Some(0));
        m.apply(Intent::Move(Move::Last));
        assert_eq!(m.highlighted, Some(4));
    }

    #[test]
    fn a_move_that_lands_where_it_started_changes_nothing() {
        let mut m = opened(Menu::new("Menu", ["only"]));
        assert_eq!(
            m.apply(Intent::Move(Move::Next)),
            Some(Change::Highlighted(0))
        );
        assert_eq!(m.apply(Intent::Move(Move::Next)), None);
        assert_eq!(m.apply(Intent::Move(Move::Last)), None);
    }

    #[test]
    fn highlight_refuses_disabled_missing_and_closed() {
        let mut m = gappy();
        assert_eq!(m.apply(Intent::Highlight(2)), None, "closed");
        let mut m = opened(m);
        assert_eq!(m.apply(Intent::Highlight(1)), None, "disabled");
        assert_eq!(m.apply(Intent::Highlight(9)), None, "missing");
        assert_eq!(m.apply(Intent::Highlight(2)), Some(Change::Highlighted(2)));
        assert_eq!(m.apply(Intent::Highlight(2)), None, "already there");
        assert_eq!(
            m.apply(Intent::Move(Move::Next)),
            Some(Change::Highlighted(4)),
            "the keyboard carries on from the pointer"
        );
    }

    #[test]
    fn activating_closes_and_reports() {
        let mut m = opened(gappy());
        assert_eq!(m.apply(Intent::Activate(2)), Some(Change::Activated(2)));
        assert!(!m.open);
        assert_eq!(m.highlighted, None);
    }

    #[test]
    fn activating_works_while_closed() {
        let mut m = gappy();
        assert_eq!(m.apply(Intent::Activate(4)), Some(Change::Activated(4)));
        assert!(!m.open);
    }

    #[test]
    fn activating_the_same_item_twice_reports_twice() {
        let mut m = gappy();
        assert_eq!(m.apply(Intent::Activate(0)), Some(Change::Activated(0)));
        assert_eq!(m.apply(Intent::Activate(0)), Some(Change::Activated(0)));
    }

    #[test]
    fn activating_a_disabled_or_missing_item_changes_nothing() {
        let mut m = opened(gappy());
        assert_eq!(m.apply(Intent::Activate(1)), None);
        assert_eq!(m.apply(Intent::Activate(9)), None);
        assert!(m.open, "a refused activation leaves the list open");
    }

    #[test]
    fn activate_highlighted() {
        let mut m = gappy();
        assert_eq!(m.apply(Intent::ActivateHighlighted), None, "closed");
        let mut m = opened(m);
        assert_eq!(
            m.apply(Intent::ActivateHighlighted),
            None,
            "nothing highlighted"
        );
        assert!(m.open);
        m.apply(Intent::Move(Move::Last));
        assert_eq!(
            m.apply(Intent::ActivateHighlighted),
            Some(Change::Activated(4))
        );
        assert!(!m.open);
    }

    #[test]
    fn a_stale_highlight_is_not_activated() {
        let mut m = opened(gappy());
        m.highlighted = Some(9);
        assert_eq!(m.apply(Intent::ActivateHighlighted), None);
        m.highlighted = Some(1);
        assert_eq!(m.apply(Intent::ActivateHighlighted), None);
    }

    #[test]
    fn a_disabled_menu_refuses_everything() {
        let mut m = gappy().disabled(true);
        for intent in [
            Intent::Open,
            Intent::Toggle,
            Intent::Move(Move::Next),
            Intent::Activate(0),
        ] {
            assert_eq!(m.apply(intent), None);
        }
        assert_eq!(m.apply(Intent::Close), None, "already closed");
        assert_eq!(m.on_key(Key::Enter), None);
        assert_eq!(m.on_key(Key::Escape), None);
    }

    #[test]
    fn a_menu_disabled_while_open_can_still_close() {
        let mut m = opened(gappy());
        m.apply(Intent::Highlight(0));
        m.disabled = true;
        for intent in [
            Intent::Highlight(2),
            Intent::Move(Move::Next),
            Intent::ActivateHighlighted,
        ] {
            assert_eq!(m.apply(intent), None);
        }
        assert_eq!(m.on_key(Key::Enter), None);
        assert_eq!(m.on_key(Key::Escape), Some(Intent::Close));
        assert_eq!(m.apply(Intent::Close), Some(Change::Closed));
        assert!(!m.open);
    }

    #[test]
    fn an_empty_menu_opens_with_nothing_to_highlight() {
        let mut m = Menu::new("Menu", Vec::<MenuItem>::new());
        assert_eq!(m.apply(Intent::Move(Move::First)), Some(Change::Opened));
        assert_eq!(m.highlighted, None);
        assert_eq!(m.apply(Intent::Move(Move::Next)), None);
        assert_eq!(m.apply(Intent::ActivateHighlighted), None);
        assert_eq!(m.apply(Intent::Close), Some(Change::Closed));
    }

    #[test]
    fn keys_while_closed() {
        let m = gappy();
        for key in [Key::Enter, Key::Space, Key::ArrowDown] {
            assert_eq!(m.on_key(key), Some(Intent::Move(Move::First)), "{key:?}");
        }
        assert_eq!(m.on_key(Key::ArrowUp), Some(Intent::Move(Move::Last)));
        for key in [Key::Escape, Key::Home, Key::End, Key::ArrowLeft] {
            assert_eq!(m.on_key(key), None, "{key:?}");
        }
    }

    #[test]
    fn keys_while_open() {
        let m = opened(gappy());
        assert_eq!(m.on_key(Key::ArrowDown), Some(Intent::Move(Move::Next)));
        assert_eq!(m.on_key(Key::ArrowUp), Some(Intent::Move(Move::Prev)));
        assert_eq!(m.on_key(Key::Home), Some(Intent::Move(Move::First)));
        assert_eq!(m.on_key(Key::End), Some(Intent::Move(Move::Last)));
        assert_eq!(m.on_key(Key::Enter), Some(Intent::ActivateHighlighted));
        assert_eq!(m.on_key(Key::Space), Some(Intent::ActivateHighlighted));
        assert_eq!(m.on_key(Key::Escape), Some(Intent::Close));
        for key in [Key::ArrowLeft, Key::PageDown] {
            assert_eq!(m.on_key(key), None, "{key:?}");
        }
    }

    #[test]
    fn keys_and_intents_agree() {
        let mut by_key = gappy();
        let intent = by_key.on_key(Key::ArrowUp).unwrap();
        by_key.apply(intent);
        let intent = by_key.on_key(Key::ArrowUp).unwrap();
        by_key.apply(intent);
        let intent = by_key.on_key(Key::Enter).unwrap();
        assert_eq!(by_key.apply(intent), Some(Change::Activated(2)));
    }
}
