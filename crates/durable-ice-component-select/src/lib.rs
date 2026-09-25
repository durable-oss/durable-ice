//! A headless select: one choice from a dropdown list.
//!
//! The model follows the WAI-ARIA "select-only combobox" pattern: a field
//! that shows the current choice and, when opened, a list of options with
//! one of them *highlighted* (the option Enter would choose). The
//! highlight is separate from the selection so the user can move through
//! the list with the arrow keys without changing the value until they
//! commit.
//!
//! Styled under two names:
//!
//! - `select` ([`Component::NAME`]), the field. Drawn in the `hover`,
//!   `focus` and `disabled` states; `focus` while the list is open.
//! - `select-menu` ([`MENU`]), the dropdown list. Its current entry, the
//!   one that is selected or highlighted, is drawn in the `checked` state
//!   (written `selected:` or `checked:`); the rest of the list is idle.
//!
//! # What changes report
//!
//! [`Component::apply`] returns one [`Change`] per intent, and `None` only
//! when the intent changed nothing. Moving the highlight reports
//! [`Change::Highlighted`]; most apps ignore it, but one drawing its own
//! list needs to know. Choosing an option both selects it and closes the
//! list, and reports [`Change::Selected`] alone, with the close implied.
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_select::{Change, Intent, Select, SelectOption};
//! use durable_ice_core::{Component, Move};
//!
//! let mut size = Select::new(["Small", "Medium", "Large"]).placeholder("Size");
//! assert_eq!(size.apply(Intent::Open), Some(Change::Opened));
//! assert_eq!(size.highlighted, Some(0));
//!
//! size.apply(Intent::Move(Move::Next));
//! assert_eq!(size.apply(Intent::ChooseHighlighted), Some(Change::Selected(1)));
//! assert!(!size.open);
//! assert_eq!(size.selected_option().map(|o| o.label.as_str()), Some("Medium"));
//! ```

#![forbid(unsafe_code)]

use durable_ice_core::nav::{self, Ends, Move, Orientation};
use durable_ice_core::{Component, Key};

/// The name the dropdown list is styled under. Its current entry is drawn
/// in the `checked` state.
pub const MENU: &str = "select-menu";

/// One entry in a select's list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SelectOption {
    /// The text shown for the option, in the list and in the field once
    /// chosen.
    pub label: String,
    /// Whether the option can be highlighted or chosen. A disabled option
    /// is still listed, so users can see it exists.
    pub disabled: bool,
}

impl SelectOption {
    /// An enabled option labelled `label`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_select::SelectOption;
    /// let o = SelectOption::new("Large").disabled(true);
    /// assert_eq!(o.label, "Large");
    /// assert!(o.disabled);
    /// ```
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            disabled: false,
        }
    }

    /// Sets whether the option is disabled.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_select::SelectOption;
    /// assert!(SelectOption::new("Large").disabled(true).disabled);
    /// ```
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl From<&str> for SelectOption {
    fn from(label: &str) -> Self {
        Self::new(label)
    }
}

impl From<String> for SelectOption {
    fn from(label: String) -> Self {
        Self::new(label)
    }
}

/// A select's model.
///
/// The fields are public so an app can read and set them directly: set
/// `selected` to change the value from code, and read `open` and
/// `highlighted` to draw a list of its own. Indices past the end of
/// `options` are tolerated and treated as no choice, so shrinking the
/// list never needs fixing up first.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Select {
    /// The options, in list order.
    pub options: Vec<SelectOption>,
    /// The chosen option's index, if any.
    pub selected: Option<usize>,
    /// Shown in the field while nothing is chosen. Empty means none.
    pub placeholder: String,
    /// Whether the list is showing.
    pub open: bool,
    /// The option Enter would choose while the list is open: where the
    /// keyboard is in the list. `None` while closed.
    pub highlighted: Option<usize>,
    /// Whether the select refuses every intent.
    pub disabled: bool,
}

impl Select {
    /// A closed, enabled select over `options`, with nothing chosen.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_select::{Select, SelectOption};
    /// let s = Select::new(["Red".into(), SelectOption::new("Green").disabled(true)]);
    /// assert_eq!(s.options.len(), 2);
    /// assert_eq!(s.selected, None);
    /// ```
    pub fn new<O: Into<SelectOption>>(options: impl IntoIterator<Item = O>) -> Self {
        Self {
            options: options.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    /// Sets the chosen option.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_select::Select;
    /// assert_eq!(Select::new(["a", "b"]).selected(Some(1)).selected, Some(1));
    /// ```
    #[must_use]
    pub fn selected(mut self, index: Option<usize>) -> Self {
        self.selected = index;
        self
    }

    /// Sets the placeholder.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_select::Select;
    /// assert_eq!(Select::new(["a"]).placeholder("Pick one").placeholder, "Pick one");
    /// ```
    #[must_use]
    pub fn placeholder(mut self, placeholder: impl Into<String>) -> Self {
        self.placeholder = placeholder.into();
        self
    }

    /// Sets whether the select is disabled.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_select::{Intent, Select};
    /// use durable_ice_core::Component;
    /// let mut s = Select::new(["a"]).disabled(true);
    /// assert_eq!(s.apply(Intent::Open), None);
    /// ```
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The chosen option, if any and in range.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_select::Select;
    /// let s = Select::new(["a", "b"]).selected(Some(1));
    /// assert_eq!(s.selected_option().map(|o| o.label.as_str()), Some("b"));
    /// assert_eq!(Select::new(["a"]).selected(Some(5)).selected_option(), None);
    /// ```
    #[must_use]
    pub fn selected_option(&self) -> Option<&SelectOption> {
        self.selected.and_then(|i| self.options.get(i))
    }

    /// Whether option `index` exists and can be highlighted or chosen.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_select::{Select, SelectOption};
    /// let s = Select::new(["a".into(), SelectOption::new("b").disabled(true)]);
    /// assert!(s.is_available(0));
    /// assert!(!s.is_available(1));
    /// assert!(!s.is_available(2));
    /// ```
    #[must_use]
    pub fn is_available(&self, index: usize) -> bool {
        self.options.get(index).is_some_and(|o| !o.disabled)
    }

    /// The intent a key press means, given whether the list is open.
    ///
    /// Follows the WAI-ARIA select-only combobox pattern. While closed,
    /// Enter, Space and Down open the list at the chosen option, Up opens
    /// it at the first option, and Home and End at the first or last.
    /// While open, the arrows move the highlight, Home and Page Up jump
    /// to the first option, End and Page Down to the last, Enter and Space
    /// choose, and Escape closes the list.
    ///
    /// A disabled select means nothing by any key, except Escape while
    /// its list is open: a list left open when the select was disabled
    /// can still be closed.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_select::{Intent, Select};
    /// use durable_ice_core::{Key, Move};
    /// let mut s = Select::new(["a", "b"]);
    /// assert_eq!(s.on_key(Key::ArrowDown), Some(Intent::Open));
    /// s.open = true;
    /// assert_eq!(s.on_key(Key::ArrowDown), Some(Intent::Move(Move::Next)));
    /// assert_eq!(s.on_key(Key::Enter), Some(Intent::ChooseHighlighted));
    /// ```
    pub fn on_key(&self, key: Key) -> Option<Intent> {
        if self.open {
            match key {
                Key::Escape => Some(Intent::Close),
                _ if self.disabled => None,
                Key::Enter | Key::Space => Some(Intent::ChooseHighlighted),
                Key::PageUp => Some(Intent::Move(Move::First)),
                Key::PageDown => Some(Intent::Move(Move::Last)),
                _ => Move::from_key(key, Orientation::Vertical).map(Intent::Move),
            }
        } else if self.disabled {
            None
        } else {
            match key {
                Key::Enter | Key::Space | Key::ArrowDown => Some(Intent::Open),
                Key::ArrowUp => Some(Intent::Move(Move::Prev)),
                Key::Home => Some(Intent::Move(Move::First)),
                Key::End => Some(Intent::Move(Move::Last)),
                _ => None,
            }
        }
    }

    /// Where the highlight goes by `movement`, from the current one.
    /// No wrapping: the list stops at its ends, as a native select does.
    fn step(&self, from: Option<usize>, movement: Move) -> Option<usize> {
        nav::step(from, self.options.len(), movement, Ends::Stop, |i| {
            !self.is_available(i)
        })
    }

    /// The highlight on opening: the chosen option if it can be
    /// highlighted, otherwise the first one that can.
    fn opening_highlight(&self) -> Option<usize> {
        self.selected
            .filter(|&i| self.is_available(i))
            .or_else(|| self.step(None, Move::First))
    }

    fn close(&mut self) {
        self.open = false;
        self.highlighted = None;
    }
}

/// What the user can do to a select.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// Show the list, highlighting the chosen option, or the first
    /// enabled one if nothing usable is chosen.
    Open,
    /// Hide the list without choosing. The one intent a disabled select
    /// accepts, so a list open when the select is disabled can close.
    Close,
    /// [`Intent::Open`] if closed, [`Intent::Close`] if open.
    Toggle,
    /// Highlight an option: the pointer is over it. Refused while closed
    /// and for disabled or missing options.
    Highlight(usize),
    /// Move the highlight, skipping disabled options, without wrapping.
    ///
    /// While closed this opens the list, as the WAI-ARIA select-only
    /// combobox does: [`Move::Next`] opens as [`Intent::Open`] does,
    /// [`Move::Prev`] and [`Move::First`] open at the first enabled
    /// option, and [`Move::Last`] at the last.
    Move(Move),
    /// Choose an option: select it and close the list. Works while closed
    /// too, for toolkits that change the value without opening (iced's
    /// pick list does on Ctrl + scroll).
    Choose(usize),
    /// Choose the highlighted option: Enter while open. With nothing
    /// highlighted, just closes.
    ChooseHighlighted,
}

/// What can happen to a select.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The list opened.
    Opened,
    /// The list closed without a new choice.
    Closed,
    /// A different option was chosen. The list is closed too; that close
    /// is not reported separately.
    Selected(usize),
    /// The highlight moved to this option while the list was open.
    Highlighted(usize),
}

impl Component for Select {
    const NAME: &'static str = "select";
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
                self.highlighted = self.opening_highlight();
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
                    Move::Next => self.opening_highlight(),
                    Move::Prev | Move::First => self.step(None, Move::First),
                    Move::Last => self.step(None, Move::Last),
                };
                Some(Change::Opened)
            }
            Intent::Move(movement) => {
                let i = self.step(self.highlighted, movement)?;
                self.highlighted = Some(i);
                Some(Change::Highlighted(i))
            }
            Intent::Choose(i) if !self.is_available(i) => None,
            Intent::Choose(i) => {
                let was_open = self.open;
                self.close();
                if self.selected == Some(i) {
                    was_open.then_some(Change::Closed)
                } else {
                    self.selected = Some(i);
                    Some(Change::Selected(i))
                }
            }
            Intent::ChooseHighlighted if !self.open => None,
            Intent::ChooseHighlighted => match self.highlighted {
                Some(i) if self.is_available(i) => self.apply(Intent::Choose(i)),
                _ => self.apply(Intent::Close),
            },
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    /// Five options with the second and fourth disabled.
    fn gappy() -> Select {
        Select::new([
            SelectOption::new("a"),
            SelectOption::new("b").disabled(true),
            SelectOption::new("c"),
            SelectOption::new("d").disabled(true),
            SelectOption::new("e"),
        ])
    }

    fn opened(mut s: Select) -> Select {
        assert_eq!(s.apply(Intent::Open), Some(Change::Opened));
        s
    }

    #[test]
    fn builders_set_fields() {
        let s = Select::new(["x"])
            .selected(Some(0))
            .placeholder("Pick")
            .disabled(true);
        assert_eq!(s.selected, Some(0));
        assert_eq!(s.placeholder, "Pick");
        assert!(s.disabled);
        assert!(!s.open);
        assert_eq!(s.highlighted, None);
        let o: SelectOption = String::from("y").into();
        assert_eq!(o, SelectOption::new("y"));
    }

    #[test]
    fn open_close_and_toggle() {
        let mut s = Select::new(["a", "b"]);
        assert_eq!(s.apply(Intent::Close), None);
        assert_eq!(s.apply(Intent::Open), Some(Change::Opened));
        assert!(s.open);
        assert_eq!(s.apply(Intent::Open), None);
        assert_eq!(s.apply(Intent::Close), Some(Change::Closed));
        assert!(!s.open);
        assert_eq!(s.highlighted, None);
        assert_eq!(s.apply(Intent::Toggle), Some(Change::Opened));
        assert_eq!(s.apply(Intent::Toggle), Some(Change::Closed));
    }

    #[test]
    fn opening_highlights_the_selected_option() {
        let s = opened(gappy().selected(Some(2)));
        assert_eq!(s.highlighted, Some(2));
    }

    #[test]
    fn opening_falls_back_to_the_first_enabled_option() {
        let mut first_disabled = gappy();
        first_disabled.options[0].disabled = true;
        assert_eq!(opened(first_disabled).highlighted, Some(2));
        // A disabled or out-of-range choice is no place to start.
        assert_eq!(opened(gappy().selected(Some(1))).highlighted, Some(0));
        assert_eq!(opened(gappy().selected(Some(9))).highlighted, Some(0));
    }

    #[test]
    fn moves_skip_disabled_options_and_stop_at_the_ends() {
        let mut s = opened(gappy());
        assert_eq!(
            s.apply(Intent::Move(Move::Next)),
            Some(Change::Highlighted(2))
        );
        s.apply(Intent::Move(Move::Next));
        assert_eq!(s.highlighted, Some(4));
        assert_eq!(
            s.apply(Intent::Move(Move::Next)),
            None,
            "no wrap past the end"
        );
        assert_eq!(s.highlighted, Some(4));
        s.apply(Intent::Move(Move::First));
        assert_eq!(s.highlighted, Some(0));
        assert_eq!(
            s.apply(Intent::Move(Move::Prev)),
            None,
            "no wrap past the start"
        );
        assert_eq!(s.highlighted, Some(0));
        s.apply(Intent::Move(Move::Last));
        assert_eq!(s.highlighted, Some(4));
        s.apply(Intent::Move(Move::Prev));
        assert_eq!(s.highlighted, Some(2));
    }

    #[test]
    fn moving_while_closed_opens() {
        let mut s = gappy().selected(Some(2));
        assert_eq!(s.apply(Intent::Move(Move::Next)), Some(Change::Opened));
        assert_eq!(s.highlighted, Some(2), "down opens at the choice");

        let mut s = gappy().selected(Some(2));
        assert_eq!(s.apply(Intent::Move(Move::Prev)), Some(Change::Opened));
        assert_eq!(s.highlighted, Some(0), "up opens at the first option");

        let mut s = gappy();
        assert_eq!(s.apply(Intent::Move(Move::Last)), Some(Change::Opened));
        assert_eq!(s.highlighted, Some(4));
        assert_eq!(s.selected, None, "opening never chooses");
    }

    #[test]
    fn highlight_refuses_disabled_missing_and_closed() {
        let mut s = gappy();
        assert_eq!(s.apply(Intent::Highlight(2)), None, "closed");
        assert_eq!(s.highlighted, None);
        let mut s = opened(s);
        assert_eq!(s.apply(Intent::Highlight(1)), None, "disabled");
        assert_eq!(s.apply(Intent::Highlight(9)), None, "missing");
        assert_eq!(s.apply(Intent::Highlight(0)), None, "already there");
        assert_eq!(s.highlighted, Some(0));
        assert_eq!(s.apply(Intent::Highlight(4)), Some(Change::Highlighted(4)));
        assert_eq!(s.highlighted, Some(4));
    }

    #[test]
    fn a_stale_highlight_moves_from_the_nearest_end() {
        let mut s = opened(gappy());
        s.highlighted = Some(9);
        assert_eq!(
            s.apply(Intent::Move(Move::Next)),
            None,
            "already past the end"
        );
        assert_eq!(
            s.apply(Intent::Move(Move::Prev)),
            Some(Change::Highlighted(4))
        );
    }

    #[test]
    fn choosing_selects_and_closes() {
        let mut s = opened(gappy());
        assert_eq!(s.apply(Intent::Choose(2)), Some(Change::Selected(2)));
        assert_eq!(s.selected, Some(2));
        assert!(!s.open);
        assert_eq!(s.highlighted, None);
    }

    #[test]
    fn choosing_works_while_closed() {
        let mut s = gappy();
        assert_eq!(s.apply(Intent::Choose(4)), Some(Change::Selected(4)));
        assert!(!s.open);
    }

    #[test]
    fn choosing_the_current_option_only_closes() {
        let mut s = opened(gappy().selected(Some(2)));
        assert_eq!(s.apply(Intent::Choose(2)), Some(Change::Closed));
        assert!(!s.open);
        assert_eq!(s.apply(Intent::Choose(2)), None, "closed already");
    }

    #[test]
    fn choosing_a_disabled_or_missing_option_changes_nothing() {
        let mut s = opened(gappy().selected(Some(0)));
        assert_eq!(s.apply(Intent::Choose(1)), None);
        assert_eq!(s.apply(Intent::Choose(9)), None);
        assert_eq!(s.selected, Some(0));
        assert!(s.open, "a refused choice leaves the list open");
    }

    #[test]
    fn choose_highlighted() {
        let mut s = gappy();
        assert_eq!(s.apply(Intent::ChooseHighlighted), None, "closed");
        let mut s = opened(s);
        s.apply(Intent::Move(Move::Last));
        assert_eq!(
            s.apply(Intent::ChooseHighlighted),
            Some(Change::Selected(4))
        );
        assert!(!s.open);
    }

    #[test]
    fn choose_highlighted_with_nothing_highlighted_closes() {
        let mut s = opened(Select::new([SelectOption::new("a").disabled(true)]));
        assert_eq!(s.highlighted, None);
        assert_eq!(s.apply(Intent::ChooseHighlighted), Some(Change::Closed));
        assert_eq!(s.selected, None);
    }

    #[test]
    fn a_disabled_select_refuses_everything() {
        let mut s = gappy().disabled(true);
        for intent in [
            Intent::Open,
            Intent::Toggle,
            Intent::Move(Move::Next),
            Intent::Choose(0),
        ] {
            assert_eq!(s.apply(intent), None);
        }
        assert_eq!(s.apply(Intent::Close), None, "already closed");
        assert_eq!(s.on_key(Key::Escape), None);
    }

    #[test]
    fn a_select_disabled_while_open_can_still_close() {
        let mut s = opened(gappy());
        s.disabled = true;
        for intent in [
            Intent::Highlight(2),
            Intent::Move(Move::Next),
            Intent::ChooseHighlighted,
        ] {
            assert_eq!(s.apply(intent), None);
        }
        assert_eq!((s.selected, s.highlighted), (None, Some(0)));
        for key in [Key::Enter, Key::ArrowDown] {
            assert_eq!(s.on_key(key), None);
        }
        assert_eq!(s.on_key(Key::Escape), Some(Intent::Close));
        assert_eq!(s.apply(Intent::Close), Some(Change::Closed));
        assert!(!s.open);
    }

    #[test]
    fn up_while_closed_opens_at_the_first_option_by_either_path() {
        let mut by_key = gappy().selected(Some(2));
        let intent = by_key.on_key(Key::ArrowUp).unwrap();
        by_key.apply(intent);
        let mut by_intent = gappy().selected(Some(2));
        by_intent.apply(Intent::Move(Move::Prev));
        assert_eq!(by_key.highlighted, Some(0));
        assert_eq!(by_key, by_intent);
    }

    #[test]
    fn an_empty_select_opens_with_nothing_to_highlight() {
        let mut s = Select::new(Vec::<SelectOption>::new());
        assert_eq!(s.apply(Intent::Open), Some(Change::Opened));
        assert_eq!(s.highlighted, None);
        assert_eq!(s.apply(Intent::Move(Move::Next)), None);
        assert_eq!(s.highlighted, None);
        assert_eq!(s.apply(Intent::Choose(0)), None);
        assert_eq!(s.apply(Intent::ChooseHighlighted), Some(Change::Closed));
    }

    #[test]
    fn keys_while_closed() {
        let s = gappy();
        for key in [Key::Enter, Key::Space, Key::ArrowDown] {
            assert_eq!(s.on_key(key), Some(Intent::Open), "{key:?}");
        }
        assert_eq!(s.on_key(Key::ArrowUp), Some(Intent::Move(Move::Prev)));
        assert_eq!(s.on_key(Key::Home), Some(Intent::Move(Move::First)));
        assert_eq!(s.on_key(Key::End), Some(Intent::Move(Move::Last)));
        for key in [Key::Escape, Key::ArrowLeft, Key::ArrowRight, Key::PageDown] {
            assert_eq!(s.on_key(key), None, "{key:?}");
        }
    }

    #[test]
    fn keys_while_open() {
        let s = opened(gappy());
        assert_eq!(s.on_key(Key::ArrowDown), Some(Intent::Move(Move::Next)));
        assert_eq!(s.on_key(Key::ArrowUp), Some(Intent::Move(Move::Prev)));
        assert_eq!(s.on_key(Key::Home), Some(Intent::Move(Move::First)));
        assert_eq!(s.on_key(Key::End), Some(Intent::Move(Move::Last)));
        assert_eq!(s.on_key(Key::PageUp), Some(Intent::Move(Move::First)));
        assert_eq!(s.on_key(Key::PageDown), Some(Intent::Move(Move::Last)));
        assert_eq!(s.on_key(Key::Enter), Some(Intent::ChooseHighlighted));
        assert_eq!(s.on_key(Key::Space), Some(Intent::ChooseHighlighted));
        assert_eq!(s.on_key(Key::Escape), Some(Intent::Close));
        assert_eq!(s.on_key(Key::ArrowLeft), None);
    }
}
