//! A headless toggle: an on/off switch.
//!
//! A toggle holds the same value as a checkbox without the indeterminate
//! state, and means something slightly different: flipping it takes
//! effect at once (Wi-Fi on), where a checkbox is usually one answer in a
//! form submitted later. It is a crate of its own so a stylesheet can
//! draw the two differently, and so the rules—disabled refuses
//! everything, an intent that changes nothing reports nothing—live in one
//! place rather than in each adapter.
//!
//! Styled under `toggle`. A toggle is drawn in the `hover`, `checked`
//! (on) and `disabled` states, and in both of the last two at once when
//! it is disabled while on.
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_toggle::{Change, Intent, Toggle};
//! use durable_ice_core::Component;
//!
//! let mut wifi = Toggle::new("Wi-Fi");
//! assert_eq!(wifi.apply(Intent::Toggle), Some(Change::Changed(true)));
//! assert_eq!(wifi.apply(Intent::Set(true)), None);
//!
//! let mut locked = Toggle::new("Wi-Fi").disabled(true);
//! assert_eq!(locked.apply(Intent::Toggle), None);
//! ```

#![forbid(unsafe_code)]

use durable_ice_core::{Component, Key};

/// A toggle's model.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Toggle {
    /// The text beside the switch.
    pub label: String,
    /// Whether the switch is on.
    pub on: bool,
    /// Whether every intent is refused.
    pub disabled: bool,
}

impl Toggle {
    /// An enabled toggle labelled `label`, off.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_toggle::Toggle;
    /// let t = Toggle::new("Dark mode");
    /// assert!(!t.on);
    /// assert!(!t.disabled);
    /// ```
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            on: false,
            disabled: false,
        }
    }

    /// Sets whether the toggle is on.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_toggle::Toggle;
    /// assert!(Toggle::new("x").on(true).on);
    /// ```
    #[must_use]
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }

    /// Sets whether the toggle is disabled.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_toggle::Toggle;
    /// assert!(Toggle::new("x").disabled(true).disabled);
    /// ```
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// The intent a key press means while the toggle has focus.
    ///
    /// Space flips it, as WAI-ARIA's switch pattern asks; every other key
    /// means nothing. A disabled toggle still maps the key:
    /// [`Component::apply`] refuses the intent, so the rule stays in one
    /// place.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_toggle::{Intent, Toggle};
    /// use durable_ice_core::Key;
    /// let t = Toggle::new("x");
    /// assert_eq!(t.on_key(Key::Space), Some(Intent::Toggle));
    /// assert_eq!(t.on_key(Key::Enter), None);
    /// ```
    #[must_use]
    pub fn on_key(&self, key: Key) -> Option<Intent> {
        match key {
            Key::Space => Some(Intent::Toggle),
            _ => None,
        }
    }
}

impl From<&str> for Toggle {
    fn from(label: &str) -> Self {
        Self::new(label)
    }
}

impl From<String> for Toggle {
    fn from(label: String) -> Self {
        Self::new(label)
    }
}

/// What the user can do to a toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// Flip it.
    Toggle,
    /// Turn it on (`true`) or off (`false`).
    Set(bool),
}

/// What can happen to a toggle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// It was flipped; this is whether it is now on.
    Changed(bool),
}

impl Component for Toggle {
    const NAME: &'static str = "toggle";
    type Intent = Intent;
    type Change = Change;

    fn apply(&mut self, intent: Intent) -> Option<Change> {
        if self.disabled {
            return None;
        }
        let next = match intent {
            Intent::Toggle => !self.on,
            Intent::Set(on) => on,
        };
        if next == self.on {
            return None;
        }
        self.on = next;
        Some(Change::Changed(next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_from_a_label() {
        let t: Toggle = "OK".into();
        assert_eq!(t, Toggle::new("OK"));
        let t: Toggle = String::from("OK").into();
        assert!(!t.on);
        assert!(!t.disabled);
    }

    #[test]
    fn toggle_flips_the_value() {
        let mut t = Toggle::new("x");
        assert_eq!(t.apply(Intent::Toggle), Some(Change::Changed(true)));
        assert!(t.on);
        assert_eq!(t.apply(Intent::Toggle), Some(Change::Changed(false)));
        assert!(!t.on);
    }

    #[test]
    fn set_changes_only_a_different_value() {
        let mut t = Toggle::new("x");
        assert_eq!(t.apply(Intent::Set(false)), None);
        assert_eq!(t.apply(Intent::Set(true)), Some(Change::Changed(true)));
        assert_eq!(t.apply(Intent::Set(true)), None);
        assert!(t.on);
    }

    #[test]
    fn a_disabled_toggle_refuses_everything() {
        for on in [false, true] {
            let mut t = Toggle::new("x").on(on).disabled(true);
            assert_eq!(t.apply(Intent::Toggle), None);
            assert_eq!(t.apply(Intent::Set(true)), None);
            assert_eq!(t.apply(Intent::Set(false)), None);
            assert_eq!(t.on, on);
        }
    }

    #[test]
    fn only_space_toggles() {
        let t = Toggle::new("x");
        assert_eq!(t.on_key(Key::Space), Some(Intent::Toggle));
        for key in [Key::Enter, Key::Escape, Key::ArrowLeft, Key::End] {
            assert_eq!(t.on_key(key), None);
        }
    }
}
