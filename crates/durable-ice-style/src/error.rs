//! The error type for parsing tokens and loading stylesheets.

use thiserror::Error;

/// Everything that can go wrong turning a stylesheet source into a
/// [`Stylesheet`](crate::Stylesheet).
///
/// Errors name the place they came from (`button/danger.hover`, say) rather
/// than a byte offset: by the time a stylesheet reaches this crate it has
/// been evaluated to plain data, and the rule path is the only location
/// that still means anything to the person who wrote it.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum StyleError {
    /// A utility token this crate does not know.
    #[error("unknown token `{token}`")]
    UnknownToken {
        /// The token as written.
        token: String,
    },

    /// A token or declaration whose value could not be read.
    #[error("invalid value for `{what}`: {reason}")]
    InvalidValue {
        /// The token or declaration key.
        what: String,
        /// What was wrong with it.
        reason: String,
    },

    /// A key a rule does not accept.
    #[error("unknown key `{key}` in `{rule}`")]
    UnknownKey {
        /// The rule path, such as `button/danger` or `button.hover`.
        rule: String,
        /// The offending key.
        key: String,
    },

    /// A value of the wrong shape: a list where a map belongs, and so on.
    #[error("`{path}` should be {expected}")]
    Shape {
        /// Where the value was found.
        path: String,
        /// What was expected there.
        expected: &'static str,
    },

    /// An error anywhere inside a rule, with the rule's path attached.
    #[error("in `{rule}`: {source}")]
    InRule {
        /// The rule path.
        rule: String,
        /// The underlying error.
        #[source]
        source: Box<StyleError>,
    },

    /// Evaluating a Trongoscript source failed.
    #[error("trongoscript: {0}")]
    Trongo(String),
}

impl StyleError {
    pub(crate) fn invalid(what: impl Into<String>, reason: impl Into<String>) -> Self {
        Self::InvalidValue {
            what: what.into(),
            reason: reason.into(),
        }
    }

    pub(crate) fn in_rule(self, rule: &str) -> Self {
        Self::InRule {
            rule: rule.to_owned(),
            source: Box::new(self),
        }
    }
}

/// Shorthand for results in this crate.
pub type Result<T, E = StyleError> = std::result::Result<T, E>;
