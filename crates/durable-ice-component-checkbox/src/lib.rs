//! A headless checkbox.
//!
//! A label, a value, and whether the user may change it. The value has a
//! third state besides checked and unchecked: *indeterminate*, the "some
//! of these" state a parent checkbox shows over a partly checked list.
//! The user can never put a checkbox into it; only the app can, and the
//! first toggle takes the box out of it to checked, as browsers do.
//!
//! The rules live here rather than in each adapter so that every toolkit
//! agrees on them: a disabled checkbox refuses everything, and an intent
//! that would leave the value where it is reports no change.
//!
//! Styled under `checkbox`. A checkbox is drawn in the `hover`,
//! `checked` and `disabled` states, and in both of the last two at once
//! when it is disabled while checked.
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_checkbox::{Change, Checkbox, Intent};
//! use durable_ice_core::Component;
//!
//! let mut terms = Checkbox::new("I agree");
//! assert_eq!(terms.apply(Intent::Toggle), Some(Change::Changed(true)));
//! assert_eq!(terms.apply(Intent::Set(true)), None);
//!
//! let mut locked = Checkbox::new("I agree").disabled(true);
//! assert_eq!(locked.apply(Intent::Toggle), None);
//! ```

#![forbid(unsafe_code)]

use durable_ice_core::{Component, Key};

/// The value a checkbox shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum CheckState {
    /// Not checked.
    #[default]
    Unchecked,
    /// Checked.
    Checked,
    /// Neither: some, but not all, of what the checkbox stands for is
    /// checked. Only the app sets this.
    Indeterminate,
}

impl CheckState {
    /// Whether this is [`CheckState::Checked`]. Indeterminate is not
    /// checked.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_checkbox::CheckState;
    /// assert!(CheckState::Checked.is_checked());
    /// assert!(!CheckState::Indeterminate.is_checked());
    /// ```
    #[must_use]
    pub fn is_checked(self) -> bool {
        self == CheckState::Checked
    }
}

impl From<bool> for CheckState {
    fn from(checked: bool) -> Self {
        if checked {
            CheckState::Checked
        } else {
            CheckState::Unchecked
        }
    }
}

/// A checkbox's model.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Checkbox {
    /// The text beside the box.
    pub label: String,
    /// The value the box shows.
    pub state: CheckState,
    /// Whether every intent is refused.
    pub disabled: bool,
}

impl Checkbox {
    /// An enabled, unchecked checkbox labelled `label`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_checkbox::{CheckState, Checkbox};
    /// let c = Checkbox::new("Subscribe");
    /// assert_eq!(c.state, CheckState::Unchecked);
    /// assert!(!c.disabled);
    /// ```
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            state: CheckState::Unchecked,
            disabled: false,
        }
    }

    /// Sets the value to checked or unchecked.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_checkbox::{CheckState, Checkbox};
    /// assert_eq!(Checkbox::new("x").checked(true).state, CheckState::Checked);
    /// ```
    #[must_use]
    pub fn checked(mut self, checked: bool) -> Self {
        self.state = checked.into();
        self
    }

    /// Sets the value to indeterminate.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_checkbox::{CheckState, Checkbox};
    /// assert_eq!(Checkbox::new("All").indeterminate().state, CheckState::Indeterminate);
    /// ```
    #[must_use]
    pub fn indeterminate(mut self) -> Self {
        self.state = CheckState::Indeterminate;
        self
    }

    /// Sets whether the checkbox is disabled.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_checkbox::Checkbox;
    /// assert!(Checkbox::new("x").disabled(true).disabled);
    /// ```
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The intent a key press means while the checkbox has focus.
    ///
    /// Space toggles, as it does for a native checkbox; every other key
    /// means nothing. Enter is left alone because in a form it submits.
    /// A disabled checkbox still maps the key: [`Component::apply`]
    /// refuses the intent, so the rule stays in one place.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_checkbox::{Checkbox, Intent};
    /// use durable_ice_core::Key;
    /// let c = Checkbox::new("x");
    /// assert_eq!(c.on_key(Key::Space), Some(Intent::Toggle));
    /// assert_eq!(c.on_key(Key::Enter), None);
    /// ```
    #[must_use]
    pub fn on_key(&self, key: Key) -> Option<Intent> {
        match key {
            Key::Space => Some(Intent::Toggle),
            _ => None,
        }
    }
}

impl From<&str> for Checkbox {
    fn from(label: &str) -> Self {
        Self::new(label)
    }
}

impl From<String> for Checkbox {
    fn from(label: String) -> Self {
        Self::new(label)
    }
}

/// What the user can do to a checkbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// Flip the value. Unchecked and indeterminate both become checked;
    /// checked becomes unchecked.
    Toggle,
    /// Make the value checked (`true`) or unchecked (`false`).
    Set(bool),
}

/// What can happen to a checkbox.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// The value changed; this is whether it is now checked.
    Changed(bool),
}

impl Component for Checkbox {
    const NAME: &'static str = "checkbox";
    type Intent = Intent;
    type Change = Change;

    fn apply(&mut self, intent: Intent) -> Option<Change> {
        if self.disabled {
            return None;
        }
        let next = match intent {
            Intent::Toggle => !self.state.is_checked(),
            Intent::Set(checked) => checked,
        };
        let next_state = CheckState::from(next);
        if next_state == self.state {
            return None;
        }
        self.state = next_state;
        Some(Change::Changed(next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_from_a_label() {
        let c: Checkbox = "OK".into();
        assert_eq!(c, Checkbox::new("OK"));
        let c: Checkbox = String::from("OK").into();
        assert_eq!(c.state, CheckState::Unchecked);
        assert!(!c.disabled);
    }

    #[test]
    fn builders_set_the_value() {
        assert_eq!(Checkbox::new("x").checked(true).state, CheckState::Checked);
        assert_eq!(
            Checkbox::new("x").checked(true).checked(false).state,
            CheckState::Unchecked
        );
        assert_eq!(
            Checkbox::new("x").indeterminate().state,
            CheckState::Indeterminate
        );
    }

    #[test]
    fn toggle_flips_the_value() {
        let mut c = Checkbox::new("x");
        assert_eq!(c.apply(Intent::Toggle), Some(Change::Changed(true)));
        assert_eq!(c.state, CheckState::Checked);
        assert_eq!(c.apply(Intent::Toggle), Some(Change::Changed(false)));
        assert_eq!(c.state, CheckState::Unchecked);
    }

    #[test]
    fn toggling_indeterminate_checks() {
        let mut c = Checkbox::new("x").indeterminate();
        assert_eq!(c.apply(Intent::Toggle), Some(Change::Changed(true)));
        assert_eq!(c.state, CheckState::Checked);
    }

    #[test]
    fn set_changes_only_a_different_value() {
        let mut c = Checkbox::new("x");
        assert_eq!(c.apply(Intent::Set(false)), None);
        assert_eq!(c.apply(Intent::Set(true)), Some(Change::Changed(true)));
        assert_eq!(c.apply(Intent::Set(true)), None);
        assert_eq!(c.state, CheckState::Checked);
    }

    #[test]
    fn set_leaves_indeterminate_either_way() {
        let mut c = Checkbox::new("x").indeterminate();
        assert_eq!(c.apply(Intent::Set(false)), Some(Change::Changed(false)));
        assert_eq!(c.state, CheckState::Unchecked);
        let mut c = Checkbox::new("x").indeterminate();
        assert_eq!(c.apply(Intent::Set(true)), Some(Change::Changed(true)));
        assert_eq!(c.state, CheckState::Checked);
    }

    #[test]
    fn a_disabled_checkbox_refuses_everything() {
        for state in [
            CheckState::Unchecked,
            CheckState::Checked,
            CheckState::Indeterminate,
        ] {
            let mut c = Checkbox {
                state,
                ..Checkbox::new("x").disabled(true)
            };
            assert_eq!(c.apply(Intent::Toggle), None);
            assert_eq!(c.apply(Intent::Set(true)), None);
            assert_eq!(c.apply(Intent::Set(false)), None);
            assert_eq!(c.state, state);
        }
    }

    #[test]
    fn only_space_toggles() {
        let c = Checkbox::new("x");
        assert_eq!(c.on_key(Key::Space), Some(Intent::Toggle));
        for key in [Key::Enter, Key::Escape, Key::ArrowUp, Key::Home] {
            assert_eq!(c.on_key(key), None);
        }
    }

    #[test]
    fn is_checked_excludes_indeterminate() {
        assert!(CheckState::Checked.is_checked());
        assert!(!CheckState::Unchecked.is_checked());
        assert!(!CheckState::Indeterminate.is_checked());
        assert_eq!(CheckState::from(true), CheckState::Checked);
        assert_eq!(CheckState::from(false), CheckState::Unchecked);
    }
}
