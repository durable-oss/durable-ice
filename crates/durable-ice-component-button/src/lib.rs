//! A headless button.
//!
//! The least stateful component there is: a label, and whether it can be
//! pressed. It exists as a crate of its own so that every component has
//! the same shape, and so a disabled button refuses a press in one place
//! rather than in every adapter.
//!
//! Styled under `button`. A button is drawn in the `hover`, `pressed`
//! (`active:`) and `disabled` states; it is never `checked`.
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_button::{Button, Change, Intent};
//! use durable_ice_core::Component;
//!
//! let mut save = Button::new("Save");
//! assert_eq!(save.apply(Intent::Press), Some(Change::Pressed));
//!
//! let mut off = Button::new("Save").disabled(true);
//! assert_eq!(off.apply(Intent::Press), None);
//! ```

#![forbid(unsafe_code)]

use durable_ice_core::Component;

/// A button's model.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Button {
    /// The text on the button.
    pub label: String,
    /// Whether presses are refused.
    pub disabled: bool,
}

impl Button {
    /// An enabled button labelled `label`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_button::Button;
    /// let b = Button::new("Save");
    /// assert_eq!(b.label, "Save");
    /// assert!(!b.disabled);
    /// ```
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            disabled: false,
        }
    }

    /// Sets whether the button is disabled.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_button::Button;
    /// assert!(Button::new("Save").disabled(true).disabled);
    /// ```
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl From<&str> for Button {
    fn from(label: &str) -> Self {
        Self::new(label)
    }
}

impl From<String> for Button {
    fn from(label: String) -> Self {
        Self::new(label)
    }
}

/// What the user can do to a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Intent {
    /// Click, tap, or Enter/Space while focused.
    Press,
}

/// What can happen to a button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    /// It was pressed while enabled.
    Pressed,
}

impl Component for Button {
    const NAME: &'static str = "button";
    type Intent = Intent;
    type Change = Change;

    fn apply(&mut self, intent: Intent) -> Option<Change> {
        match intent {
            Intent::Press if self.disabled => None,
            Intent::Press => Some(Change::Pressed),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_from_a_label() {
        let b: Button = "OK".into();
        assert_eq!(b, Button::new("OK"));
        assert!(!b.disabled);
    }

    #[test]
    fn a_disabled_button_ignores_presses() {
        let mut b = Button::new("x").disabled(true);
        assert_eq!(b.apply(Intent::Press), None);
        b.disabled = false;
        assert_eq!(b.apply(Intent::Press), Some(Change::Pressed));
    }
}
