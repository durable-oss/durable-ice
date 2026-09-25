//! A headless radio group.
//!
//! A set of options of which at most one is chosen. Unlike tabs, a radio
//! group may start with nothing chosen, and once something is chosen the
//! user cannot go back to nothing: that is what makes it a radio group
//! rather than a set of checkboxes.
//!
//! Keyboard behavior follows the WAI-ARIA radio group pattern: arrow keys
//! move the choice itself (moving focus in a radio group checks the radio
//! it lands on), skipping disabled options and, unless
//! [`RadioGroup::ends`] is [`Ends::Stop`], wrapping round the ends. With
//! nothing chosen, the next option is the first enabled one. See
//! [`RadioGroup::on_key`] for the details.
//!
//! Styled under two names: the group under `radio-group`
//! ([`RadioGroup::NAME`]), and each option under `radio` ([`RADIO`]). An
//! option is drawn `checked:` (or `selected:`) when chosen, and `disabled`
//! when it or the whole group is disabled.
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_radio_group::{Change, Intent, RadioGroup, RadioOption};
//! use durable_ice_core::{Component, Key, Move};
//!
//! let mut size = RadioGroup::new(["Small", "Medium"])
//!     .with_option(RadioOption::new("Large").disabled(true));
//! assert_eq!(size.selected, None);
//!
//! // Down with nothing chosen chooses the first option.
//! let down = Intent::Move(Move::Next);
//! assert_eq!(size.on_key(Key::ArrowDown), Some(down));
//! assert_eq!(size.apply(down), Some(Change::Selected(0)));
//!
//! // The disabled option is skipped, round to the start.
//! size.apply(down);
//! assert_eq!(size.apply(down), Some(Change::Selected(0)));
//! ```

#![forbid(unsafe_code)]

use durable_ice_core::nav::{self, Ends, Move, Orientation};
use durable_ice_core::{Component, Key};

/// The stylesheet component name each option is styled under. The group
/// itself is styled under [`RadioGroup::NAME`].
pub const RADIO: &str = "radio";

/// One option in a radio group.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RadioOption {
    /// The text beside the radio.
    pub label: String,
    /// Whether the option refuses to be chosen.
    pub disabled: bool,
}

impl RadioOption {
    /// An enabled option labelled `label`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_radio_group::RadioOption;
    /// let o = RadioOption::new("Large");
    /// assert_eq!(o.label, "Large");
    /// assert!(!o.disabled);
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
    /// use durable_ice_component_radio_group::RadioOption;
    /// assert!(RadioOption::new("Large").disabled(true).disabled);
    /// ```
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl From<&str> for RadioOption {
    fn from(label: &str) -> Self {
        Self::new(label)
    }
}

impl From<String> for RadioOption {
    fn from(label: String) -> Self {
        Self::new(label)
    }
}

/// A radio group's model.
///
/// As with tabs, the model takes [`RadioGroup::selected`] as the app sets
/// it: a chosen option that is disabled stays chosen, and is drawn so,
/// until the user moves away from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RadioGroup {
    /// The options, in order.
    pub options: Vec<RadioOption>,
    /// The index of the chosen option, if any.
    pub selected: Option<usize>,
    /// How adapters lay the options out: a column for vertical (the
    /// default, and the usual form), a row for horizontal. It does not
    /// change which arrows work; see [`RadioGroup::on_key`].
    pub orientation: Orientation,
    /// Whether moving past the last option goes to the first, and back.
    pub ends: Ends,
    /// Whether the whole group refuses every intent.
    pub disabled: bool,
}

impl Default for RadioGroup {
    fn default() -> Self {
        Self {
            options: Vec::new(),
            selected: None,
            orientation: Orientation::Vertical,
            ends: Ends::Wrap,
            disabled: false,
        }
    }
}

impl RadioGroup {
    /// A vertical, wrapping, enabled group of `options` with nothing
    /// chosen.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_radio_group::RadioGroup;
    /// use durable_ice_core::Orientation;
    /// let g = RadioGroup::new(["Tea", "Coffee"]);
    /// assert_eq!((g.selected, g.orientation), (None, Orientation::Vertical));
    /// ```
    pub fn new<T: Into<RadioOption>>(options: impl IntoIterator<Item = T>) -> Self {
        Self {
            options: options.into_iter().map(Into::into).collect(),
            ..Self::default()
        }
    }

    /// Appends an option.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_radio_group::RadioGroup;
    /// let g = RadioGroup::new(["Tea"]).with_option("Coffee");
    /// assert_eq!(g.options[1].label, "Coffee");
    /// ```
    #[must_use]
    pub fn with_option(mut self, option: impl Into<RadioOption>) -> Self {
        self.options.push(option.into());
        self
    }

    /// Chooses the option at `index`, as-is: see the type's docs for a
    /// disabled one.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_radio_group::RadioGroup;
    /// assert_eq!(RadioGroup::new(["Tea", "Coffee"]).selected(1).selected, Some(1));
    /// ```
    #[must_use]
    pub fn selected(mut self, index: usize) -> Self {
        self.selected = Some(index);
        self
    }

    /// Sets how the options are laid out.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_radio_group::RadioGroup;
    /// use durable_ice_core::Orientation;
    /// let g = RadioGroup::new(["Tea"]).orientation(Orientation::Horizontal);
    /// assert_eq!(g.orientation, Orientation::Horizontal);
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
    /// use durable_ice_component_radio_group::{Intent, RadioGroup};
    /// use durable_ice_core::{Component, Ends, Move};
    /// let mut g = RadioGroup::new(["Tea", "Coffee"]).selected(1).ends(Ends::Stop);
    /// assert_eq!(g.apply(Intent::Move(Move::Next)), None);
    /// ```
    #[must_use]
    pub fn ends(mut self, ends: Ends) -> Self {
        self.ends = ends;
        self
    }

    /// Sets whether the whole group is disabled.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_radio_group::{Intent, RadioGroup};
    /// use durable_ice_core::Component;
    /// let mut g = RadioGroup::new(["Tea"]).disabled(true);
    /// assert_eq!(g.apply(Intent::Select(0)), None);
    /// ```
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The chosen option, if any.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_radio_group::RadioGroup;
    /// let g = RadioGroup::new(["Tea", "Coffee"]).selected(1);
    /// assert_eq!(g.selected_option().map(|o| o.label.as_str()), Some("Coffee"));
    /// ```
    #[must_use]
    pub fn selected_option(&self) -> Option<&RadioOption> {
        self.selected.and_then(|i| self.options.get(i))
    }

    /// Whether the option at `index` can be chosen: it exists, it is
    /// enabled, and so is the group. Adapters draw the rest disabled.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_radio_group::RadioGroup;
    /// let g = RadioGroup::new(["Tea"]);
    /// assert!(g.is_enabled(0));
    /// assert!(!g.is_enabled(1));
    /// assert!(!g.disabled(true).is_enabled(0));
    /// ```
    #[must_use]
    pub fn is_enabled(&self, index: usize) -> bool {
        !self.disabled && self.options.get(index).is_some_and(|o| !o.disabled)
    }

    /// The intent a key means for this group, if any.
    ///
    /// Following WAI-ARIA, both arrow pairs move the choice whatever the
    /// orientation: Down and Right to the next option, Up and Left to the
    /// previous. Home and End go to the first and last enabled option, as
    /// they do for tabs.
    ///
    /// Space chooses the focused radio. The model has no focus apart from
    /// the choice, so with something chosen Space has nothing to do; with
    /// nothing chosen, focus sits on the first enabled option (where
    /// WAI-ARIA puts it when the group is tabbed into), and Space chooses
    /// that. Enter means nothing, as in a native radio group.
    ///
    /// A disabled group answers nothing.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_radio_group::{Intent, RadioGroup, RadioOption};
    /// use durable_ice_core::{Key, Move};
    /// let g = RadioGroup::new([RadioOption::new("Tea").disabled(true), "Coffee".into()]);
    /// assert_eq!(g.on_key(Key::ArrowRight), Some(Intent::Move(Move::Next)));
    /// assert_eq!(g.on_key(Key::ArrowDown), Some(Intent::Move(Move::Next)));
    /// assert_eq!(g.on_key(Key::Space), Some(Intent::Select(1)));
    /// assert_eq!(g.clone().selected(1).on_key(Key::Space), None);
    /// assert_eq!(g.disabled(true).on_key(Key::ArrowDown), None);
    /// ```
    pub fn on_key(&self, key: Key) -> Option<Intent> {
        if self.disabled {
            return None;
        }
        match key {
            Key::Space if self.selected.is_none() => {
                nav::step(None, self.options.len(), Move::First, self.ends, |i| {
                    !self.is_enabled(i)
                })
                .map(Intent::Select)
            }
            _ => Move::from_key(key, Orientation::Horizontal)
                .or_else(|| Move::from_key(key, Orientation::Vertical))
                .map(Intent::Move),
        }
    }
}

/// What the user can do to a radio group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// Click or tap the option at this index.
    Select(usize),
    /// Move the choice with the keyboard.
    Move(Move),
}

/// What can happen to a radio group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The option at this index is now the chosen one.
    Selected(usize),
}

impl Component for RadioGroup {
    const NAME: &'static str = "radio-group";
    type Intent = Intent;
    type Change = Change;

    fn apply(&mut self, intent: Intent) -> Option<Change> {
        if self.disabled {
            return None;
        }
        let target = match intent {
            Intent::Select(i) if Some(i) == self.selected || !self.is_enabled(i) => None,
            Intent::Select(i) => Some(i),
            Intent::Move(movement) => nav::step(
                self.selected,
                self.options.len(),
                movement,
                self.ends,
                |i| !self.is_enabled(i),
            ),
        }?;
        self.selected = Some(target);
        Some(Change::Selected(target))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn four_with_second_disabled() -> RadioGroup {
        RadioGroup::new([
            RadioOption::new("a"),
            RadioOption::new("b").disabled(true),
            RadioOption::new("c"),
            RadioOption::new("d"),
        ])
    }

    #[test]
    fn defaults_are_vertical_wrapping_enabled_and_unchosen() {
        let g = RadioGroup::new(["a"]);
        assert_eq!(g.orientation, Orientation::Vertical);
        assert_eq!(g.ends, Ends::Wrap);
        assert!(!g.disabled);
        assert_eq!(g.selected, None);
        assert_eq!(g.selected_option(), None);
    }

    #[test]
    fn selecting_chooses() {
        let mut g = four_with_second_disabled();
        assert_eq!(g.apply(Intent::Select(2)), Some(Change::Selected(2)));
        assert_eq!(g.selected, Some(2));
    }

    #[test]
    fn selecting_the_chosen_option_is_a_no_op() {
        let mut g = four_with_second_disabled().selected(2);
        assert_eq!(g.apply(Intent::Select(2)), None);
    }

    #[test]
    fn selecting_a_disabled_option_is_refused() {
        let mut g = four_with_second_disabled();
        assert_eq!(g.apply(Intent::Select(1)), None);
        assert_eq!(g.selected, None);
    }

    #[test]
    fn selecting_out_of_range_is_refused() {
        let mut g = four_with_second_disabled();
        assert_eq!(g.apply(Intent::Select(4)), None);
        assert_eq!(g.selected, None);
    }

    #[test]
    fn with_nothing_chosen_next_lands_on_the_first_enabled_option() {
        let mut g = RadioGroup::new([RadioOption::new("a").disabled(true), "b".into()]);
        assert_eq!(g.apply(Intent::Move(Move::Next)), Some(Change::Selected(1)));
    }

    #[test]
    fn with_nothing_chosen_prev_lands_on_the_last_enabled_option() {
        let mut g = four_with_second_disabled();
        assert_eq!(g.apply(Intent::Move(Move::Prev)), Some(Change::Selected(3)));
    }

    #[test]
    fn moves_skip_disabled_options() {
        let mut g = four_with_second_disabled().selected(0);
        assert_eq!(g.apply(Intent::Move(Move::Next)), Some(Change::Selected(2)));
        assert_eq!(g.apply(Intent::Move(Move::Prev)), Some(Change::Selected(0)));
    }

    #[test]
    fn moves_wrap_by_default() {
        let mut g = four_with_second_disabled().selected(3);
        assert_eq!(g.apply(Intent::Move(Move::Next)), Some(Change::Selected(0)));
        assert_eq!(g.apply(Intent::Move(Move::Prev)), Some(Change::Selected(3)));
    }

    #[test]
    fn moves_stop_at_the_ends_without_wrap() {
        let mut g = four_with_second_disabled().ends(Ends::Stop).selected(3);
        assert_eq!(g.apply(Intent::Move(Move::Next)), None);
        g.selected = Some(0);
        assert_eq!(g.apply(Intent::Move(Move::Prev)), None);
        assert_eq!(g.selected, Some(0));
    }

    #[test]
    fn a_disabled_group_refuses_everything() {
        let mut g = four_with_second_disabled().disabled(true);
        assert_eq!(g.apply(Intent::Select(0)), None);
        assert_eq!(g.apply(Intent::Move(Move::Next)), None);
        assert_eq!(g.apply(Intent::Move(Move::First)), None);
        assert_eq!(g.selected, None);
        assert_eq!(g.on_key(Key::ArrowDown), None);
        assert_eq!(g.on_key(Key::Space), None);
        assert!(!g.is_enabled(0));
    }

    #[test]
    fn an_empty_group_does_nothing() {
        let mut g = RadioGroup::new(Vec::<RadioOption>::new());
        assert_eq!(g.apply(Intent::Select(0)), None);
        assert_eq!(g.apply(Intent::Move(Move::Next)), None);
        assert_eq!(g.on_key(Key::Space), None);
    }

    #[test]
    fn an_all_disabled_group_does_nothing() {
        let mut g = RadioGroup::new([
            RadioOption::new("a").disabled(true),
            RadioOption::new("b").disabled(true),
        ]);
        assert_eq!(g.apply(Intent::Select(0)), None);
        assert_eq!(g.apply(Intent::Move(Move::Next)), None);
        assert_eq!(g.apply(Intent::Move(Move::Last)), None);
        assert_eq!(g.on_key(Key::Space), None);
        assert_eq!(g.selected, None);
    }

    #[test]
    fn a_disabled_chosen_option_stays_until_moved_away_from() {
        let mut g = four_with_second_disabled().selected(1);
        assert_eq!(g.selected_option().map(|o| o.disabled), Some(true));
        assert_eq!(g.apply(Intent::Move(Move::Next)), Some(Change::Selected(2)));
        assert_eq!(g.apply(Intent::Select(1)), None);
    }

    #[test]
    fn every_arrow_moves_whatever_the_orientation() {
        for orientation in [Orientation::Horizontal, Orientation::Vertical] {
            let g = RadioGroup::new(["a", "b"]).orientation(orientation);
            let next = Some(Intent::Move(Move::Next));
            let prev = Some(Intent::Move(Move::Prev));
            assert_eq!(g.on_key(Key::ArrowDown), next);
            assert_eq!(g.on_key(Key::ArrowRight), next);
            assert_eq!(g.on_key(Key::ArrowUp), prev);
            assert_eq!(g.on_key(Key::ArrowLeft), prev);
            assert_eq!(g.on_key(Key::Home), Some(Intent::Move(Move::First)));
            assert_eq!(g.on_key(Key::End), Some(Intent::Move(Move::Last)));
        }
    }

    #[test]
    fn space_chooses_the_first_enabled_option_only_when_nothing_is_chosen() {
        let g = four_with_second_disabled();
        assert_eq!(g.on_key(Key::Space), Some(Intent::Select(0)));
        let g = RadioGroup::new([RadioOption::new("a").disabled(true), "b".into()]);
        assert_eq!(g.on_key(Key::Space), Some(Intent::Select(1)));
        assert_eq!(g.selected(1).on_key(Key::Space), None);
    }

    #[test]
    fn enter_and_escape_mean_nothing() {
        let g = RadioGroup::new(["a"]);
        assert_eq!(g.on_key(Key::Enter), None);
        assert_eq!(g.on_key(Key::Escape), None);
    }

    #[test]
    fn keys_drive_the_model() {
        let mut g = four_with_second_disabled();
        let space = g.on_key(Key::Space).unwrap();
        assert_eq!(g.apply(space), Some(Change::Selected(0)));
        let down = g.on_key(Key::ArrowDown).unwrap();
        assert_eq!(g.apply(down), Some(Change::Selected(2)));
    }
}
