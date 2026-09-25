//! Layout parameters, and helpers for reading them.
//!
//! Parameters arrive as the JSON-shaped values a stylesheet evaluates to,
//! so every layout reads them the same way and reports bad ones the same
//! way.

use serde_json::{Map, Value};

use crate::LayoutError;

/// A layout's, or a child's, parameters: keyword to value.
pub type Params = Map<String, Value>;

fn invalid(layout: &str, param: &str, reason: &str) -> LayoutError {
    LayoutError::InvalidParam {
        layout: layout.to_owned(),
        param: param.to_owned(),
        reason: reason.to_owned(),
    }
}

/// Reads an optional number.
///
/// # Errors
///
/// Returns [`LayoutError::InvalidParam`] if the key is present but not a
/// number.
///
/// # Examples
///
/// ```
/// use durable_ice_layout::params::{number, Params};
/// let mut p = Params::new();
/// p.insert("grow".into(), 2.into());
/// assert_eq!(number(&p, "flex", "grow")?, Some(2.0));
/// assert_eq!(number(&p, "flex", "shrink")?, None);
/// # Ok::<(), durable_ice_layout::LayoutError>(())
/// ```
pub fn number(params: &Params, layout: &str, key: &str) -> Result<Option<f32>, LayoutError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_f64()
            .map(|n| Some(n as f32))
            .ok_or_else(|| invalid(layout, key, "expected a number")),
    }
}

/// Reads an optional number that must not be negative.
///
/// # Errors
///
/// Returns [`LayoutError::InvalidParam`] if the key is present but not a
/// non-negative number.
///
/// # Examples
///
/// ```
/// use durable_ice_layout::params::{non_negative, Params};
/// let mut p = Params::new();
/// p.insert("grow".into(), (-1).into());
/// assert!(non_negative(&p, "flex", "grow").is_err());
/// ```
pub fn non_negative(params: &Params, layout: &str, key: &str) -> Result<Option<f32>, LayoutError> {
    match number(params, layout, key)? {
        Some(n) if n < 0.0 || !n.is_finite() => {
            Err(invalid(layout, key, "must be a finite number, 0 or more"))
        }
        n => Ok(n),
    }
}

/// Reads an optional keyword out of a fixed set, returning its index in
/// `choices`.
///
/// # Errors
///
/// Returns [`LayoutError::InvalidParam`] if the key is present but not
/// one of `choices`.
///
/// # Examples
///
/// ```
/// use durable_ice_layout::params::{choice, Params};
/// let mut p = Params::new();
/// p.insert("direction".into(), "column".into());
/// assert_eq!(choice(&p, "flex", "direction", &["row", "column"])?, Some(1));
/// # Ok::<(), durable_ice_layout::LayoutError>(())
/// ```
pub fn choice(
    params: &Params,
    layout: &str,
    key: &str,
    choices: &[&str],
) -> Result<Option<usize>, LayoutError> {
    match params.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) => choices
            .iter()
            .position(|c| c == s)
            .map(Some)
            .ok_or_else(|| {
                invalid(
                    layout,
                    key,
                    &format!("expected one of {}", choices.join(", ")),
                )
            }),
        Some(_) => Err(invalid(layout, key, "expected a keyword")),
    }
}

/// Fails if `params` holds a key not in `known`.
///
/// Layouts call this so a misspelt parameter (`:gorw 1`) is an error
/// rather than a silent no-op, the same rule the stylesheet follows for
/// tokens.
///
/// # Errors
///
/// Returns [`LayoutError::InvalidParam`] naming the first unknown key.
///
/// # Examples
///
/// ```
/// use durable_ice_layout::params::{only, Params};
/// let mut p = Params::new();
/// p.insert("gorw".into(), 1.into());
/// assert!(only(&p, "flex", &["grow"]).is_err());
/// ```
pub fn only(params: &Params, layout: &str, known: &[&str]) -> Result<(), LayoutError> {
    match params.keys().find(|k| !known.contains(&k.as_str())) {
        Some(k) => Err(invalid(
            layout,
            k,
            &format!("unknown parameter; expected one of {}", known.join(", ")),
        )),
        None => Ok(()),
    }
}
