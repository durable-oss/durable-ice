//! Headless tabs.
//!
//! A row (or column) of tabs, exactly one of which is selected. The model
//! owns the rules: which tab is selected, which may not be, and where the
//! arrow keys go. Adapters only draw it and report what the user did.
//!
//! Keyboard behavior follows the WAI-ARIA tabs pattern with **automatic
//! activation**: an arrow key moves the selection itself, not a separate
//! focus ring, so the panel changes as the user arrows along. That is the
//! pattern's recommendation when panels are cheap to show, and it keeps
//! the model to one index. Apps whose panels are expensive to build can
//! defer the work on [`Change::Selected`] themselves. Arrows skip
//! disabled tabs and, unless [`Tabs::ends`] is [`Ends::Stop`], wrap
//! round the ends; Home and End go to the first and last enabled tab.
//!
//! Styled under two names: the bar under `tabs` ([`Tabs::NAME`]), and each
//! tab under `tab` ([`TAB`]). A tab is drawn `selected:` (the same state as
//! `checked:`) when it is the selected one, and `disabled` when disabled.
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_tabs::{Change, Intent, Tab, Tabs};
//! use durable_ice_core::{Component, Key, Move};
//!
//! let mut tabs = Tabs::new(["General", "Network", "Advanced"])
//!     .with_tab(Tab::new("Danger zone").disabled(true));
//!
//! assert_eq!(tabs.apply(Intent::Select(1)), Some(Change::Selected(1)));
//! // Already selected: nothing happens.
//! assert_eq!(tabs.apply(Intent::Select(1)), None);
//!
//! // End skips the disabled last tab.
//! let end = Intent::Move(Move::Last);
//! assert_eq!(tabs.on_key(Key::End), Some(end));
//! assert_eq!(tabs.apply(end), Some(Change::Selected(2)));
//! ```

#![forbid(unsafe_code)]

use durable_ice_core::nav::{self, Ends, Move, Orientation};
use durable_ice_core::{Component, Key};

/// The stylesheet component name each tab is styled under. The bar
/// itself is styled under [`Tabs::NAME`].
pub const TAB: &str = "tab";

/// One tab.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Tab {
    /// The text on the tab.
    pub label: String,
    /// Whether the tab refuses to be selected.
    pub disabled: bool,
}

impl Tab {
    /// An enabled tab labelled `label`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_tabs::Tab;
    /// let t = Tab::new("Settings");
    /// assert_eq!(t.label, "Settings");
    /// assert!(!t.disabled);
    /// ```
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            disabled: false,
        }
    }

    /// Sets whether the tab is disabled.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_tabs::Tab;
    /// assert!(Tab::new("Admin").disabled(true).disabled);
    /// ```
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl From<&str> for Tab {
    fn from(label: &str) -> Self {
        Self::new(label)
    }
}

impl From<String> for Tab {
    fn from(label: String) -> Self {
        Self::new(label)
    }
}

/// A tab bar's model.
///
/// # A selected tab that is disabled
///
/// [`Tabs::new`] selects the first enabled tab. Past that, the model does
/// not second-guess the app: if the app sets [`Tabs::selected`] to a
/// disabled tab (or disables the selected one), that tab stays selected
/// and is drawn both selected and disabled. Silently moving the selection
/// would show a panel the app did not ask for, without a
/// [`Change`] to say so. The user can still arrow away from it, and
/// cannot select it again once they have.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tabs {
    /// The tabs, in order.
    pub tabs: Vec<Tab>,
    /// The index of the selected tab.
    pub selected: usize,
    /// Which arrow keys move between tabs. Adapters also lay the tabs out
    /// this way: a row for horizontal, a column for vertical.
    pub orientation: Orientation,
    /// Whether moving past the last tab goes to the first, and back.
    pub ends: Ends,
}

impl Default for Tabs {
    fn default() -> Self {
        Self {
            tabs: Vec::new(),
            selected: 0,
            orientation: Orientation::Horizontal,
            ends: Ends::Wrap,
        }
    }
}

impl Tabs {
    /// A horizontal, wrapping tab bar of `tabs`, with the first enabled
    /// tab selected (or the first tab, if none is enabled).
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_tabs::{Tab, Tabs};
    /// let tabs = Tabs::new([Tab::new("Off").disabled(true), Tab::new("On")]);
    /// assert_eq!(tabs.selected, 1);
    /// ```
    pub fn new<T: Into<Tab>>(tabs: impl IntoIterator<Item = T>) -> Self {
        let tabs: Vec<Tab> = tabs.into_iter().map(Into::into).collect();
        let selected = tabs.iter().position(|t| !t.disabled).unwrap_or(0);
        Self {
            tabs,
            ..Self::default()
        }
        .selected(selected)
    }

    /// Appends a tab.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_tabs::Tabs;
    /// let tabs = Tabs::new(["General"]).with_tab("Advanced");
    /// assert_eq!(tabs.tabs[1].label, "Advanced");
    /// ```
    #[must_use]
    pub fn with_tab(mut self, tab: impl Into<Tab>) -> Self {
        self.tabs.push(tab.into());
        self
    }

    /// Selects the tab at `index`, as-is: see the type's docs for a
    /// disabled one.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_tabs::Tabs;
    /// assert_eq!(Tabs::new(["a", "b"]).selected(1).selected, 1);
    /// ```
    #[must_use]
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = index;
        self
    }

    /// Sets which arrow keys move between tabs, and how they are laid out.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_tabs::Tabs;
    /// use durable_ice_core::Orientation;
    /// let tabs = Tabs::new(["a", "b"]).orientation(Orientation::Vertical);
    /// assert_eq!(tabs.orientation, Orientation::Vertical);
    /// ```
    #[must_use]
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Sets what movement does at the ends. [`Ends::Wrap`] by default.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_tabs::{Intent, Tabs};
    /// use durable_ice_core::{Component, Ends, Move};
    /// let mut tabs = Tabs::new(["a", "b"]).selected(1).ends(Ends::Stop);
    /// assert_eq!(tabs.apply(Intent::Move(Move::Next)), None);
    /// ```
    #[must_use]
    pub fn ends(mut self, ends: Ends) -> Self {
        self.ends = ends;
        self
    }

    /// The selected tab, unless the index is out of range.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_tabs::Tabs;
    /// assert_eq!(Tabs::new(["a", "b"]).selected_tab().map(|t| t.label.as_str()), Some("a"));
    /// assert_eq!(Tabs::new(Vec::<&str>::new()).selected_tab(), None);
    /// ```
    #[must_use]
    pub fn selected_tab(&self) -> Option<&Tab> {
        self.tabs.get(self.selected)
    }

    /// The intent a key means for this tab bar, if any.
    ///
    /// Only movement keys mean anything: with automatic activation the
    /// tab the arrows land on is already selected, so Enter and Space
    /// have nothing left to do.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_tabs::{Intent, Tabs};
    /// use durable_ice_core::{Key, Move, Orientation};
    /// let tabs = Tabs::new(["a", "b"]);
    /// assert_eq!(tabs.on_key(Key::ArrowRight), Some(Intent::Move(Move::Next)));
    /// assert_eq!(tabs.on_key(Key::ArrowDown), None);
    /// assert_eq!(tabs.on_key(Key::Enter), None);
    /// let side = tabs.orientation(Orientation::Vertical);
    /// assert_eq!(side.on_key(Key::ArrowDown), Some(Intent::Move(Move::Next)));
    /// ```
    pub fn on_key(&self, key: Key) -> Option<Intent> {
        Move::from_key(key, self.orientation).map(Intent::Move)
    }

    fn is_disabled(&self, index: usize) -> bool {
        self.tabs.get(index).is_none_or(|t| t.disabled)
    }
}

/// What the user can do to a tab bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// Click or tap the tab at this index.
    Select(usize),
    /// Move the selection with the keyboard.
    Move(Move),
}

/// What can happen to a tab bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The tab at this index is now the selected one.
    Selected(usize),
}

impl Component for Tabs {
    const NAME: &'static str = "tabs";
    type Intent = Intent;
    type Change = Change;

    fn apply(&mut self, intent: Intent) -> Option<Change> {
        let target = match intent {
            Intent::Select(i) if i == self.selected || self.is_disabled(i) => None,
            Intent::Select(i) => Some(i),
            Intent::Move(movement) => nav::step(
                Some(self.selected),
                self.tabs.len(),
                movement,
                self.ends,
                |i| self.is_disabled(i),
            ),
        }?;
        self.selected = target;
        Some(Change::Selected(target))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn four_with_second_disabled() -> Tabs {
        Tabs::new([
            Tab::new("a"),
            Tab::new("b").disabled(true),
            Tab::new("c"),
            Tab::new("d"),
        ])
    }

    #[test]
    fn defaults_are_horizontal_and_wrapping() {
        let t = Tabs::new(["a"]);
        assert_eq!(t.orientation, Orientation::Horizontal);
        assert_eq!(t.ends, Ends::Wrap);
        assert_eq!(t.selected, 0);
    }

    #[test]
    fn new_selects_the_first_enabled_tab() {
        let t = Tabs::new([Tab::new("a").disabled(true), Tab::new("b")]);
        assert_eq!(t.selected, 1);
    }

    #[test]
    fn new_with_nothing_enabled_selects_the_first_tab() {
        let t = Tabs::new([Tab::new("a").disabled(true), Tab::new("b").disabled(true)]);
        assert_eq!(t.selected, 0);
    }

    #[test]
    fn selecting_changes_the_selection() {
        let mut t = four_with_second_disabled();
        assert_eq!(t.apply(Intent::Select(3)), Some(Change::Selected(3)));
        assert_eq!(t.selected, 3);
    }

    #[test]
    fn selecting_the_selected_tab_is_a_no_op() {
        let mut t = four_with_second_disabled();
        assert_eq!(t.apply(Intent::Select(0)), None);
        assert_eq!(t.selected, 0);
    }

    #[test]
    fn selecting_a_disabled_tab_is_refused() {
        let mut t = four_with_second_disabled();
        assert_eq!(t.apply(Intent::Select(1)), None);
        assert_eq!(t.selected, 0);
    }

    #[test]
    fn selecting_out_of_range_is_refused() {
        let mut t = four_with_second_disabled();
        assert_eq!(t.apply(Intent::Select(4)), None);
        assert_eq!(t.selected, 0);
    }

    #[test]
    fn moves_skip_disabled_tabs() {
        let mut t = four_with_second_disabled();
        assert_eq!(t.apply(Intent::Move(Move::Next)), Some(Change::Selected(2)));
        assert_eq!(t.apply(Intent::Move(Move::Prev)), Some(Change::Selected(0)));
    }

    #[test]
    fn moves_wrap_by_default() {
        let mut t = four_with_second_disabled().selected(3);
        assert_eq!(t.apply(Intent::Move(Move::Next)), Some(Change::Selected(0)));
        assert_eq!(t.apply(Intent::Move(Move::Prev)), Some(Change::Selected(3)));
    }

    #[test]
    fn moves_stop_at_the_ends_without_wrap() {
        let mut t = four_with_second_disabled().ends(Ends::Stop).selected(3);
        assert_eq!(t.apply(Intent::Move(Move::Next)), None);
        assert_eq!(t.selected, 3);
        t.selected = 0;
        assert_eq!(t.apply(Intent::Move(Move::Prev)), None);
        assert_eq!(t.selected, 0);
    }

    #[test]
    fn first_and_last_go_to_the_ends() {
        let mut t = Tabs::new(["a", "b"]).with_tab(Tab::new("c").disabled(true));
        assert_eq!(t.apply(Intent::Move(Move::Last)), Some(Change::Selected(1)));
        assert_eq!(
            t.apply(Intent::Move(Move::First)),
            Some(Change::Selected(0))
        );
        assert_eq!(t.apply(Intent::Move(Move::First)), None);
    }

    #[test]
    fn an_empty_bar_does_nothing() {
        let mut t = Tabs::new(Vec::<Tab>::new());
        assert_eq!(t.apply(Intent::Select(0)), None);
        assert_eq!(t.apply(Intent::Move(Move::Next)), None);
        assert_eq!(t.apply(Intent::Move(Move::Last)), None);
    }

    #[test]
    fn an_all_disabled_bar_does_nothing() {
        let mut t = Tabs::new([Tab::new("a").disabled(true), Tab::new("b").disabled(true)]);
        assert_eq!(t.apply(Intent::Select(1)), None);
        assert_eq!(t.apply(Intent::Move(Move::Next)), None);
        assert_eq!(t.selected, 0);
    }

    #[test]
    fn a_disabled_selected_tab_stays_until_moved_away_from() {
        let mut t = four_with_second_disabled().selected(1);
        assert_eq!(t.selected, 1);
        assert_eq!(t.apply(Intent::Move(Move::Next)), Some(Change::Selected(2)));
        assert_eq!(t.apply(Intent::Select(1)), None);
    }

    #[test]
    fn an_out_of_range_selection_is_recovered_by_moving() {
        let mut t = four_with_second_disabled().selected(9);
        assert_eq!(t.selected_tab(), None);
        assert_eq!(t.apply(Intent::Move(Move::Prev)), Some(Change::Selected(3)));
    }

    #[test]
    fn keys_follow_orientation() {
        let t = Tabs::new(["a", "b"]);
        assert_eq!(t.on_key(Key::ArrowLeft), Some(Intent::Move(Move::Prev)));
        assert_eq!(t.on_key(Key::ArrowUp), None);
        assert_eq!(t.on_key(Key::Home), Some(Intent::Move(Move::First)));
        let t = t.orientation(Orientation::Vertical);
        assert_eq!(t.on_key(Key::ArrowUp), Some(Intent::Move(Move::Prev)));
        assert_eq!(t.on_key(Key::ArrowLeft), None);
    }

    #[test]
    fn enter_and_space_mean_nothing() {
        let t = Tabs::new(["a", "b"]);
        assert_eq!(t.on_key(Key::Enter), None);
        assert_eq!(t.on_key(Key::Space), None);
    }

    #[test]
    fn keys_drive_the_model() {
        let mut t = four_with_second_disabled();
        let intent = t.on_key(Key::ArrowRight).unwrap();
        assert_eq!(t.apply(intent), Some(Change::Selected(2)));
    }
}
