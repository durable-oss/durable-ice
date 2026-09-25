//! Loading stylesheets from Trongoscript.
//!
//! A `.trongo` stylesheet is an ordinary Trongoscript document whose value
//! is the map [`Stylesheet::from_value`] reads. Everything the language
//! offers is available for building it: `def` for shared tokens, `str`
//! and `concat` for composing token strings, `include` for splitting a
//! theme across files.
//!
//! ```clojure
//! (def accent "amber-400")
//!
//! {:button        {:uno "px-3 py-1 rounded bg-neutral-800 text-neutral-100
//!                        hover:bg-neutral-700"
//!                  :pressed {:uno (str "text-" accent)}}
//!  :button/danger {:uno "bg-red-600 hover:bg-red-500"}}
//! ```
//!
//! # Tokens as symbols
//!
//! Keywords and quoted symbols evaluate to strings, so a token list can be
//! written without quotation marks, and lists nest:
//!
//! ```clojure
//! (def framed [:border :rounded-md])
//!
//! {:button {:uno [:px-3 :py-1 framed '(bg-stone-800 text-stone-100)]}}
//! ```
//!
//! Two kinds of token cannot be symbols. Trongoscript ends a symbol at
//! `:`, so `:hover:bg-red-500` reads as two tokens; use the state
//! functions below instead. And `[` starts a vector, so arbitrary values
//! such as `p-[10px]` stay strings, which can sit in the same list.
//!
//! # State functions
//!
//! `hover`, `active`, `focus`, `checked`, `selected` and `disabled` are defined while a
//! stylesheet evaluates. Each takes tokens, as strings, keywords, quoted
//! symbols or lists of them, and returns them with its state prefix, like
//! UnoCSS's variant groups (`hover:(bg-red-500 text-white)`):
//!
//! ```clojure
//! {:button {:uno [:bg-stone-800
//!                 (hover :bg-stone-700 :text-white)
//!                 (disabled :op-40)]}}
//! ```
//!
//! Evaluation runs with Trongoscript's default fuel limits, so a
//! stylesheet cannot hang the app that loads it. It has no filesystem
//! access unless loaded with [`Stylesheet::from_trongo_file`], which roots
//! a read-only sandbox at the file's directory so `include` works.

use std::path::Path;
use std::sync::Arc;

use trongoscript::{BuiltinError, Context, EvalConfig, HostBuiltin, Sandbox, Value, eval_source};

use crate::error::{Result, StyleError};
use crate::sheet::Stylesheet;
use crate::token::STATE_PREFIXES;

impl Stylesheet {
    /// Evaluates Trongoscript source and reads the result as a stylesheet.
    ///
    /// The source has no filesystem access; `include` fails.
    ///
    /// # Errors
    ///
    /// Returns [`StyleError::Trongo`] if the source does not parse or
    /// evaluate, or any error [`Stylesheet::from_value`] returns for the
    /// value it produces.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_style::{Stylesheet, State};
    /// let sheet = Stylesheet::from_trongo(r#"
    ///     (def pad "px-4")
    ///     {:button {:uno (str pad " rounded")}}
    /// "#)?;
    /// let d = sheet.resolve("button", None, State::Idle);
    /// assert_eq!(d.padding.left, Some(16.0));
    /// # Ok::<(), durable_ice_style::StyleError>(())
    /// ```
    pub fn from_trongo(source: &str) -> Result<Self> {
        eval(source, config())
    }

    /// Reads and evaluates a `.trongo` stylesheet file.
    ///
    /// The file's directory becomes the root of a read-only sandbox, so
    /// `(include "colors.trongo")` finds a sibling file. Nothing outside
    /// that directory is reachable.
    ///
    /// # Errors
    ///
    /// Returns [`StyleError::Trongo`] if the file cannot be read, the
    /// sandbox cannot be set up, or the source fails to evaluate; or any
    /// error [`Stylesheet::from_value`] returns.
    pub fn from_trongo_file(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let source = std::fs::read_to_string(path)
            .map_err(|e| StyleError::Trongo(format!("reading {}: {e}", path.display())))?;
        let dir = match path.parent() {
            Some(p) if !p.as_os_str().is_empty() => p,
            _ => Path::new("."),
        };
        let sandbox = Sandbox::new(dir).map_err(|e| StyleError::Trongo(e.to_string()))?;
        eval(&source, config().with_sandbox(sandbox))
    }
}

/// The evaluation config every stylesheet gets: the defaults, plus the
/// state functions.
fn config() -> EvalConfig {
    STATE_PREFIXES
        .into_iter()
        .fold(EvalConfig::default(), |config, prefix| {
            config.with_host_builtin(prefix, state_function(prefix))
        })
}

/// `(hover :bg-red-500 "text-white p-1")` → `["hover:bg-red-500",
/// "hover:text-white", "hover:p-1"]`.
fn state_function(prefix: &'static str) -> HostBuiltin {
    Arc::new(move |_ctx: &mut Context, args: &[Value]| {
        fn walk(prefix: &str, value: &Value, out: &mut Vec<Value>) -> Result<(), BuiltinError> {
            match value {
                Value::String(s) => {
                    for token in s.split_whitespace() {
                        if token.contains(':') {
                            return Err(BuiltinError::ArgError {
                                function: prefix.to_owned(),
                                message: format!(
                                    "`{token}` already has a state; states do not combine"
                                ),
                            });
                        }
                        out.push(Value::String(format!("{prefix}:{token}")));
                    }
                    Ok(())
                }
                Value::Array(items) => items.iter().try_for_each(|item| walk(prefix, item, out)),
                other => Err(BuiltinError::TypeError {
                    function: prefix.to_owned(),
                    expected: "tokens: strings, keywords, symbols or lists of them".to_owned(),
                    got: type_name(other).to_owned(),
                }),
            }
        }

        if args.is_empty() {
            return Err(BuiltinError::ArgError {
                function: prefix.to_owned(),
                message: "expected at least one token".to_owned(),
            });
        }
        let mut out = Vec::new();
        for arg in args {
            walk(prefix, arg, &mut out)?;
        }
        Ok(Value::Array(out))
    })
}

fn type_name(value: &Value) -> &'static str {
    match value {
        Value::Null => "nil",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "list",
        Value::Object(_) => "map",
    }
}

fn eval(source: &str, config: EvalConfig) -> Result<Stylesheet> {
    let mut ctx = Context::new(config);
    let value = eval_source(source, &mut ctx).map_err(|e| StyleError::Trongo(e.to_string()))?;
    Stylesheet::from_value(&value)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::{Color, State};

    fn resolve(src: &str, state: State) -> crate::Declarations {
        Stylesheet::from_trongo(src)
            .unwrap()
            .resolve("button", None, state)
    }

    #[test]
    fn keywords_and_quoted_symbols_are_tokens() {
        let d = resolve(r#"{:button {:uno [:px-3 :rounded-md]}}"#, State::Idle);
        assert_eq!((d.padding.left, d.radius), (Some(12.0), Some(6.0)));

        let d = resolve(r#"{:button {:uno '[px-3 bg-red-500/50]}}"#, State::Idle);
        assert_eq!(d.background.map(|c| c.a), Some(0.5));
    }

    #[test]
    fn named_token_sets_nest() {
        let d = resolve(
            r#"(def framed [:border :rounded-md])
               {:button {:uno [:p-1 framed "p-[10px]"]}}"#,
            State::Idle,
        );
        assert_eq!(d.border_width, Some(1.0));
        assert_eq!(d.padding.top, Some(10.0));
    }

    #[test]
    fn state_functions_prefix_their_tokens() {
        let src = r#"{:button {:uno [:bg-black
                                     (hover :bg-white '(text-black))
                                     (active "border p-2")
                                     (disabled :op-40)]}}"#;
        let hovered = resolve(src, State::Hovered);
        assert_eq!(hovered.background, Some(Color::WHITE));
        assert_eq!(hovered.text_color, Some(Color::BLACK));
        assert_eq!(resolve(src, State::Pressed).border_width, Some(1.0));
        assert_eq!(resolve(src, State::Disabled).opacity, Some(0.4));
        assert_eq!(resolve(src, State::Idle).opacity, None);
    }

    #[test]
    fn state_functions_reject_nonsense() {
        for bad in [
            r#"{:button {:uno (hover)}}"#,
            r#"{:button {:uno (hover 3)}}"#,
            r#"{:button {:uno (hover (active :p-1))}}"#,
        ] {
            let err = Stylesheet::from_trongo(bad).unwrap_err();
            assert!(matches!(err, StyleError::Trongo(_)), "{bad}: {err:?}");
        }
    }

    #[test]
    fn a_colon_keyword_gets_a_useful_error() {
        let err = Stylesheet::from_trongo(r#"{:button {:uno [:hover:bg-red-500]}}"#)
            .unwrap_err()
            .to_string();
        assert!(err.contains("(hover TOKEN ...)"), "{err}");
    }
}
