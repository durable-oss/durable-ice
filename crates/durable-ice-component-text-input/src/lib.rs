//! A headless single-line text input.
//!
//! The toolkit does the editing: cursor movement, selection, clipboard,
//! the keys that go with them. What it cannot know is what the app will
//! accept, so every edit comes back here as the whole new value, and the
//! model decides what it becomes. That is where a disabled input refuses
//! input, where a length limit holds, and where a character filter
//! (digits only, say) drops what it does not allow, once, rather than in
//! every adapter.
//!
//! Styled under `text-input`. A text input is drawn in the `hover`,
//! `focus` and `disabled` states; focused and hovered at once resolves
//! both blocks, `focus` winning. It is never `pressed` or `checked`.
//! Besides the usual colors it reads `placeholder` for the placeholder
//! text and `accent` for the selection.
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_text_input::{Change, Intent, TextInput};
//! use durable_ice_core::Component;
//!
//! let mut pin = TextInput::new("PIN")
//!     .max_len(4)
//!     .filter(|c| c.is_ascii_digit());
//!
//! // A paste of "12a345": the letter is dropped, and only what fits is kept.
//! assert_eq!(
//!     pin.apply(Intent::Paste("12a345".into())),
//!     Some(Change::Changed("1234".into()))
//! );
//! assert_eq!(pin.apply(Intent::Submit), Some(Change::Submitted("1234".into())));
//! ```

#![forbid(unsafe_code)]

use durable_ice_core::Component;

/// A text input's model.
///
/// Fields are public so the app can read and reset them directly; the
/// value is taken as the app sets it. The limit and the filter apply to
/// edits the user makes, not to what the app writes.
///
/// Equality compares filters by function address (see
/// [`std::ptr::fn_addr_eq`]), which the compiler does not promise to keep
/// stable: two models built with the same filter compare equal in
/// practice, but do not rely on it across crates.
#[derive(Debug, Clone, Default)]
pub struct TextInput {
    /// The current text.
    pub value: String,
    /// What is shown while the value is empty.
    pub placeholder: String,
    /// Whether every edit and submit is refused.
    pub disabled: bool,
    /// Whether the value is drawn masked, as for a password.
    pub secure: bool,
    /// The most `char`s an edit may bring the value to. See
    /// [`TextInput::max_len`].
    pub max_len: Option<usize>,
    /// Which characters an edit may add. See [`TextInput::filter`].
    pub filter: Option<fn(char) -> bool>,
}

impl TextInput {
    /// An empty, enabled input showing `placeholder`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_text_input::TextInput;
    /// let name = TextInput::new("Your name");
    /// assert_eq!(name.placeholder, "Your name");
    /// assert!(name.value.is_empty());
    /// ```
    pub fn new(placeholder: impl Into<String>) -> Self {
        Self {
            placeholder: placeholder.into(),
            ..Self::default()
        }
    }

    /// Sets the current text, as is: neither the limit nor the filter is
    /// applied to it.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_text_input::TextInput;
    /// assert_eq!(TextInput::new("Name").value("Ada").value, "Ada");
    /// ```
    #[must_use]
    pub fn value(mut self, value: impl Into<String>) -> Self {
        self.value = value.into();
        self
    }

    /// Sets whether the value is masked.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_text_input::TextInput;
    /// assert!(TextInput::new("Password").secure(true).secure);
    /// ```
    #[must_use]
    pub fn secure(mut self, secure: bool) -> Self {
        self.secure = secure;
        self
    }

    /// Limits edits to `max_len` characters.
    ///
    /// The limit counts `char`s, Unicode scalar values. Bytes would cut
    /// "é" in half and make the limit depend on the script; graphemes are
    /// what a user would count, but segmenting them needs Unicode tables
    /// this crate does not carry. So a flag or an accented letter written
    /// with a combining mark counts as two or more.
    ///
    /// An edit that would go over the limit is truncated, not refused:
    /// the characters it adds are kept up to the limit and the rest are
    /// dropped, so pasting a long string keeps its beginning, and typing
    /// at the limit does nothing. The limit never removes text already
    /// there; a value the app set longer than the limit stays until the
    /// user deletes from it.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_text_input::{Change, Intent, TextInput};
    /// use durable_ice_core::Component;
    /// let mut code = TextInput::new("Code").max_len(3);
    /// assert_eq!(
    ///     code.apply(Intent::Paste("ABCDEF".into())),
    ///     Some(Change::Changed("ABC".into()))
    /// );
    /// assert_eq!(code.apply(Intent::Input("ABCD".into())), None);
    /// ```
    #[must_use]
    pub fn max_len(mut self, max_len: usize) -> Self {
        self.max_len = Some(max_len);
        self
    }

    /// Only lets edits add characters `allow` accepts; the others are
    /// dropped and the rest of the edit goes through.
    ///
    /// A plain `fn` rather than a closure, so the model stays `Clone`,
    /// `Eq` and `Debug` like every other durable-ice model. Characters
    /// already in the value are not checked.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_text_input::{Change, Intent, TextInput};
    /// use durable_ice_core::Component;
    /// let mut qty = TextInput::new("Quantity").filter(|c| c.is_ascii_digit());
    /// assert_eq!(qty.apply(Intent::Input("x".into())), None);
    /// assert_eq!(
    ///     qty.apply(Intent::Input("4x2".into())),
    ///     Some(Change::Changed("42".into()))
    /// );
    /// ```
    #[must_use]
    pub fn filter(mut self, allow: fn(char) -> bool) -> Self {
        self.filter = Some(allow);
        self
    }

    /// Sets whether the input is disabled.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_text_input::{Intent, TextInput};
    /// use durable_ice_core::Component;
    /// let mut name = TextInput::new("Name").disabled(true);
    /// assert_eq!(name.apply(Intent::Input("x".into())), None);
    /// ```
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// What the value becomes if the user's edit leaves it as `proposed`.
    ///
    /// The toolkit reports only the whole new value, so the edit is found
    /// by comparing: the text both share at the start and at the end was
    /// kept, what lies between in `proposed` was added. Only the added
    /// text is filtered and cut to the limit. When the added text repeats
    /// its neighbors ("aa" to "aaa") the comparison cannot tell which copy
    /// is new and takes the later one; the result is the same string
    /// unless the limit cuts it.
    fn edit(&self, proposed: &str) -> String {
        let old: Vec<char> = self.value.chars().collect();
        let new: Vec<char> = proposed.chars().collect();

        let prefix = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let suffix = old[prefix..]
            .iter()
            .rev()
            .zip(new[prefix..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();

        let kept = prefix + suffix;
        let room = self.max_len.map_or(usize::MAX, |m| m.saturating_sub(kept));
        let added = new[prefix..new.len() - suffix]
            .iter()
            .copied()
            .filter(|&c| self.filter.is_none_or(|allow| allow(c)))
            .take(room);

        old[..prefix]
            .iter()
            .copied()
            .chain(added)
            .chain(old[old.len() - suffix..].iter().copied())
            .collect()
    }
}

impl PartialEq for TextInput {
    fn eq(&self, other: &Self) -> bool {
        let filters = match (self.filter, other.filter) {
            (Some(a), Some(b)) => std::ptr::fn_addr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        self.value == other.value
            && self.placeholder == other.placeholder
            && self.disabled == other.disabled
            && self.secure == other.secure
            && self.max_len == other.max_len
            && filters
    }
}

impl Eq for TextInput {}

impl From<&str> for TextInput {
    fn from(placeholder: &str) -> Self {
        Self::new(placeholder)
    }
}

impl From<String> for TextInput {
    fn from(placeholder: String) -> Self {
        Self::new(placeholder)
    }
}

/// What the user can do to a text input.
///
/// Both edits carry the whole new value, because that is what toolkits
/// report: iced's `on_input` and `on_paste` both hand over the value with
/// the edit already made, not the text typed or pasted. The model works
/// out what was added itself (see [`TextInput::max_len`]), so the two are
/// applied the same way; they are kept apart so an app that wants to
/// treat a paste differently (trim it, log it) can match on it before
/// applying.
///
/// There is no key intent. The toolkit's input already turns Enter into
/// [`Intent::Submit`] and handles every editing key itself; a headless
/// key map would only duplicate it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Intent {
    /// The value after typing, deleting, cutting or any other edit.
    Input(String),
    /// The value after a paste.
    Paste(String),
    /// Enter while focused.
    Submit,
}

/// What can happen to a text input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// The value changed; this is the new value.
    Changed(String),
    /// The user submitted this value.
    Submitted(String),
}

impl Component for TextInput {
    const NAME: &'static str = "text-input";
    type Intent = Intent;
    type Change = Change;

    fn apply(&mut self, intent: Intent) -> Option<Change> {
        if self.disabled {
            return None;
        }
        match intent {
            Intent::Input(proposed) | Intent::Paste(proposed) => {
                let value = self.edit(&proposed);
                if value == self.value {
                    return None;
                }
                self.value.clone_from(&value);
                Some(Change::Changed(value))
            }
            Intent::Submit => Some(Change::Submitted(self.value.clone())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(model: &mut TextInput, value: &str) -> Option<Change> {
        model.apply(Intent::Input(value.into()))
    }

    fn changed(value: &str) -> Option<Change> {
        Some(Change::Changed(value.into()))
    }

    #[test]
    fn converts_from_a_placeholder() {
        let t: TextInput = "Name".into();
        assert_eq!(t, TextInput::new("Name"));
        assert!(!t.disabled && !t.secure);
        assert_eq!(t.max_len, None);
        assert!(t.filter.is_none());
    }

    #[test]
    fn an_edit_becomes_the_value() {
        let mut t = TextInput::new("x");
        assert_eq!(input(&mut t, "hi"), changed("hi"));
        assert_eq!(t.value, "hi");
        assert_eq!(
            t.apply(Intent::Paste("hi there".into())),
            changed("hi there")
        );
        assert_eq!(input(&mut t, ""), changed(""));
        assert_eq!(t.value, "");
    }

    #[test]
    fn an_edit_that_changes_nothing_is_no_change() {
        let mut t = TextInput::new("x").value("same");
        assert_eq!(input(&mut t, "same"), None);
        assert_eq!(t.apply(Intent::Paste("same".into())), None);
    }

    #[test]
    fn a_disabled_input_refuses_everything() {
        let mut t = TextInput::new("x").value("v").disabled(true);
        assert_eq!(input(&mut t, "w"), None);
        assert_eq!(t.apply(Intent::Paste("w".into())), None);
        assert_eq!(t.apply(Intent::Submit), None);
        assert_eq!(t.value, "v");
    }

    #[test]
    fn submit_returns_the_current_value() {
        let mut t = TextInput::new("x").value("done");
        assert_eq!(
            t.apply(Intent::Submit),
            Some(Change::Submitted("done".into()))
        );
        let mut empty = TextInput::new("x");
        assert_eq!(
            empty.apply(Intent::Submit),
            Some(Change::Submitted(String::new()))
        );
    }

    #[test]
    fn the_limit_keeps_the_start_of_a_paste() {
        let mut t = TextInput::new("x").max_len(5);
        assert_eq!(t.apply(Intent::Paste("abcdefgh".into())), changed("abcde"));
    }

    #[test]
    fn the_limit_cuts_what_was_added_not_what_was_there() {
        // A paste into the middle of "ab|cd", limit 6.
        let mut t = TextInput::new("x").value("abcd").max_len(6);
        assert_eq!(t.apply(Intent::Paste("abXYZcd".into())), changed("abXYcd"));
    }

    #[test]
    fn typing_at_the_limit_does_nothing() {
        let mut t = TextInput::new("x").value("abc").max_len(3);
        assert_eq!(input(&mut t, "abcd"), None);
        assert_eq!(input(&mut t, "xabc"), None);
        assert_eq!(t.value, "abc");
    }

    #[test]
    fn the_limit_counts_chars_not_bytes() {
        let mut t = TextInput::new("x").max_len(3);
        assert_eq!(input(&mut t, "éüñø"), changed("éüñ"));
    }

    #[test]
    fn the_limit_leaves_an_overlong_value_until_it_is_edited_down() {
        let mut t = TextInput::new("x").value("abcdef").max_len(3);
        assert_eq!(input(&mut t, "abcdefg"), None);
        assert_eq!(input(&mut t, "abcde"), changed("abcde"));
    }

    #[test]
    fn replacing_a_selection_counts_the_removed_text_as_room() {
        // "a[bc]d" selected and replaced by typing "X", limit 4.
        let mut t = TextInput::new("x").value("abcd").max_len(4);
        assert_eq!(input(&mut t, "aXd"), changed("aXd"));
        // Pasting over "X" with more than fits.
        assert_eq!(t.apply(Intent::Paste("a123d".into())), changed("a12d"));
    }

    #[test]
    fn the_filter_drops_disallowed_characters() {
        let mut t = TextInput::new("x").filter(|c| c.is_ascii_digit());
        assert_eq!(t.apply(Intent::Paste("1a2b3".into())), changed("123"));
        assert_eq!(input(&mut t, "12a3"), None);
        assert_eq!(t.value, "123");
    }

    #[test]
    fn the_filter_runs_before_the_limit() {
        let mut t = TextInput::new("x")
            .max_len(3)
            .filter(|c| c.is_ascii_digit());
        assert_eq!(t.apply(Intent::Paste("a1b2c3d4".into())), changed("123"));
    }

    #[test]
    fn the_filter_does_not_touch_existing_text() {
        let mut t = TextInput::new("x")
            .value("ab")
            .filter(|c| c.is_ascii_digit());
        assert_eq!(input(&mut t, "ab1"), changed("ab1"));
        // Deleting is never filtered.
        assert_eq!(input(&mut t, "b1"), changed("b1"));
    }

    #[test]
    fn a_repeated_insertion_is_found_either_way() {
        let mut t = TextInput::new("x").value("aa");
        assert_eq!(input(&mut t, "aaa"), changed("aaa"));
        assert_eq!(input(&mut t, "a"), changed("a"));
    }

    #[test]
    fn equality_covers_every_field() {
        let base = TextInput::new("x");
        assert_ne!(base, base.clone().value("v"));
        assert_ne!(base, base.clone().secure(true));
        assert_ne!(base, base.clone().max_len(1));
        assert_ne!(base, base.clone().disabled(true));
        assert_ne!(base, base.clone().filter(char::is_alphabetic));
        let filtered = base.clone().filter(char::is_alphabetic);
        assert_eq!(filtered, filtered.clone());
    }

    #[test]
    fn secure_is_carried_for_the_adapter() {
        assert!(TextInput::new("Password").secure(true).secure);
    }
}
