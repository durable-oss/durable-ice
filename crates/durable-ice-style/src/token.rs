//! UnoCSS-style utility tokens.
//!
//! The vocabulary is a subset of UnoCSS `preset-mini`, with the same
//! names and the same scale, so that a token means here what it means in
//! a stylesheet for the web. What is supported:
//!
//! | Token                                  | Sets                          |
//! | -------------------------------------- | ----------------------------- |
//! | `p-N` `px-N` `py-N` `pt-N` `pr-N` `pb-N` `pl-N` | padding, `N × 4px`   |
//! | `gap-N`                                | space between children, `N × 4px` |
//! | `bg-COLOR`                             | background                    |
//! | `text-COLOR`, `c-COLOR`                | text color                    |
//! | `text-xs` … `text-6xl`                 | font size                     |
//! | `border`, `border-N`                   | border width, `N` px          |
//! | `border-COLOR`                         | border color                  |
//! | `rounded`, `rounded-sm` … `rounded-full` | corner radius               |
//! | `op-N`, `opacity-N`                    | opacity, `N` percent          |
//! | `accent-COLOR`                         | accent: checkmark, toggle knob, radio dot, text selection |
//! | `placeholder-COLOR`                    | placeholder text color        |
//!
//! `N` may be fractional (`p-1.5`), and `p-px` is one pixel. `COLOR` is
//! anything [`Color::parse`] reads. Any value can instead be given in
//! brackets, UnoCSS's arbitrary-value syntax: `p-[10px]`, `rounded-[0.5rem]`,
//! `bg-[#1e1e2e]`, `text-[15px]`.
//!
//! A token may carry one state prefix, `hover:`, `active:`, `focus:`,
//! `checked:`, `selected:` or `disabled:`; see [`split_state`].
//!
//! Anything not in the table is an error. A stylesheet that silently
//! ignored `bg-red-550` would leave its author staring at a button that is
//! the wrong color with nothing to say why.

use crate::color::Color;
use crate::decl::{Declarations, Sides};
use crate::error::{Result, StyleError};
use crate::sheet::State;

/// One step of the spacing scale: `0.25rem`.
const SPACING_UNIT: f32 = 4.0;
/// Pixels per `rem`.
const REM: f32 = 16.0;

const FONT_SIZES: &[(&str, f32)] = &[
    ("xs", 0.75),
    ("sm", 0.875),
    ("base", 1.0),
    ("lg", 1.125),
    ("xl", 1.25),
    ("2xl", 1.5),
    ("3xl", 1.875),
    ("4xl", 2.25),
    ("5xl", 3.0),
    ("6xl", 3.75),
];

const RADII: &[(&str, f32)] = &[
    ("none", 0.0),
    ("sm", 2.0),
    ("md", 6.0),
    ("lg", 8.0),
    ("xl", 12.0),
    ("2xl", 16.0),
    ("3xl", 24.0),
    ("full", 9999.0),
];

/// The state prefixes a token may carry, as UnoCSS spells them.
pub const STATE_PREFIXES: [&str; 6] = [
    "hover", "active", "focus", "checked", "selected", "disabled",
];

/// Splits a state prefix off a token.
///
/// `active:` is UnoCSS's name for what iced calls pressed. `checked:` and
/// `selected:` are the same state, [`State::Checked`], under the name that
/// reads better for a checkbox and for a tab respectively.
///
/// # Errors
///
/// Returns [`StyleError::UnknownToken`] for an unrecognized prefix, or
/// more than one.
///
/// # Examples
///
/// ```
/// use durable_ice_style::{token::split_state, State};
/// assert_eq!(split_state("hover:bg-red-500")?, (Some(State::Hovered), "bg-red-500"));
/// assert_eq!(split_state("p-2")?, (None, "p-2"));
/// # Ok::<(), durable_ice_style::StyleError>(())
/// ```
pub fn split_state(token: &str) -> Result<(Option<State>, &str)> {
    let Some((prefix, rest)) = token.split_once(':') else {
        return Ok((None, token));
    };
    let state = match prefix {
        "hover" => State::Hovered,
        "active" => State::Pressed,
        "focus" => State::Focused,
        "checked" | "selected" => State::Checked,
        "disabled" => State::Disabled,
        _ => return Err(unknown(token)),
    };
    if rest.contains(':') {
        return Err(unknown(token));
    }
    Ok((Some(state), rest))
}

/// Applies one token, without a state prefix, to `decl`.
///
/// # Errors
///
/// Returns [`StyleError::UnknownToken`] if the token is not in the
/// vocabulary, or [`StyleError::InvalidValue`] if its value is malformed.
///
/// # Examples
///
/// ```
/// use durable_ice_style::{token::apply, Declarations};
/// let mut d = Declarations::default();
/// apply("px-3", &mut d)?;
/// apply("rounded-md", &mut d)?;
/// assert_eq!(d.padding.left, Some(12.0));
/// assert_eq!(d.radius, Some(6.0));
/// # Ok::<(), durable_ice_style::StyleError>(())
/// ```
pub fn apply(token: &str, decl: &mut Declarations) -> Result<()> {
    if STATE_PREFIXES.contains(&token) {
        // Almost always `:hover:bg-red-500` written as a Trongoscript
        // keyword or symbol: `:` ends a symbol there, so it arrives as two
        // tokens, `hover` and `bg-red-500`, and this is the first one.
        return Err(StyleError::invalid(
            token,
            format!(
                "a state name on its own is not a token; write `{token}:TOKEN` \
                 in a string, or `({token} TOKEN ...)` in Trongoscript"
            ),
        ));
    }
    if token == "border" {
        decl.border_width = Some(1.0);
        return Ok(());
    }
    if token == "rounded" {
        decl.radius = Some(4.0);
        return Ok(());
    }

    let (head, value) = token.split_once('-').ok_or_else(|| unknown(token))?;
    match head {
        "p" | "px" | "py" | "pt" | "pr" | "pb" | "pl" => {
            let v = spacing(token, value)?;
            let sides = &mut decl.padding;
            let set = |s: &mut Sides, t: bool, r: bool, b: bool, l: bool| {
                if t {
                    s.top = Some(v);
                }
                if r {
                    s.right = Some(v);
                }
                if b {
                    s.bottom = Some(v);
                }
                if l {
                    s.left = Some(v);
                }
            };
            match head {
                "p" => set(sides, true, true, true, true),
                "px" => set(sides, false, true, false, true),
                "py" => set(sides, true, false, true, false),
                "pt" => set(sides, true, false, false, false),
                "pr" => set(sides, false, true, false, false),
                "pb" => set(sides, false, false, true, false),
                _ => set(sides, false, false, false, true),
            }
        }
        "gap" => decl.gap = Some(spacing(token, value)?),
        "bg" => decl.background = Some(color(token, value)?),
        "accent" => decl.accent = Some(color(token, value)?),
        "placeholder" => decl.placeholder = Some(color(token, value)?),
        "c" => decl.text_color = Some(color(token, value)?),
        "text" => {
            if let Some(&(_, rem)) = FONT_SIZES.iter().find(|(n, _)| *n == value) {
                decl.font_size = Some(rem * REM);
            } else if let Some(inner) = bracketed(value) {
                // `text-[15px]` is a size, `text-[#fff]` a color.
                match length(token, inner) {
                    Ok(px) => decl.font_size = Some(px),
                    Err(_) => decl.text_color = Some(color(token, value)?),
                }
            } else {
                decl.text_color = Some(color(token, value)?);
            }
        }
        "border" => {
            if let Ok(px) = value.parse::<f32>() {
                decl.border_width = Some(px);
            } else if let Some(inner) = bracketed(value)
                && let Ok(px) = length(token, inner)
            {
                decl.border_width = Some(px);
            } else {
                decl.border_color = Some(color(token, value)?);
            }
        }
        "rounded" => {
            decl.radius = Some(match RADII.iter().find(|(n, _)| *n == value) {
                Some(&(_, px)) => px,
                None => length(token, bracketed(value).ok_or_else(|| unknown(token))?)?,
            });
        }
        "op" | "opacity" => {
            let pct: f32 = value
                .parse()
                .map_err(|_| StyleError::invalid(token, "opacity is not a number"))?;
            if !(0.0..=100.0).contains(&pct) {
                return Err(StyleError::invalid(token, "opacity must be 0 to 100"));
            }
            decl.opacity = Some(pct / 100.0);
        }
        _ => return Err(unknown(token)),
    }
    Ok(())
}

fn unknown(token: &str) -> StyleError {
    StyleError::UnknownToken {
        token: token.to_owned(),
    }
}

fn bracketed(value: &str) -> Option<&str> {
    value.strip_prefix('[')?.strip_suffix(']')
}

fn color(token: &str, value: &str) -> Result<Color> {
    let inner = bracketed(value).unwrap_or(value);
    Color::parse(inner).map_err(|_| unknown(token))
}

fn spacing(token: &str, value: &str) -> Result<f32> {
    if value == "px" {
        return Ok(1.0);
    }
    if let Some(inner) = bracketed(value) {
        return length(token, inner);
    }
    let steps: f32 = value.parse().map_err(|_| unknown(token))?;
    if steps < 0.0 {
        return Err(StyleError::invalid(token, "must not be negative"));
    }
    Ok(steps * SPACING_UNIT)
}

/// An arbitrary length: `12px`, `0.75rem`, or a bare number of pixels.
fn length(token: &str, value: &str) -> Result<f32> {
    let (number, scale) = if let Some(n) = value.strip_suffix("rem") {
        (n, REM)
    } else if let Some(n) = value.strip_suffix("px") {
        (n, 1.0)
    } else {
        (value, 1.0)
    };
    let v: f32 = number
        .parse()
        .map_err(|_| StyleError::invalid(token, "not a length"))?;
    if v < 0.0 {
        return Err(StyleError::invalid(token, "must not be negative"));
    }
    Ok(v * scale)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn decl(tokens: &str) -> Declarations {
        let mut d = Declarations::default();
        for t in tokens.split_whitespace() {
            apply(t, &mut d).unwrap();
        }
        d
    }

    #[test]
    fn spacing_uses_the_quarter_rem_scale() {
        let d = decl("px-3 py-1.5");
        assert_eq!(d.padding.left, Some(12.0));
        assert_eq!(d.padding.top, Some(6.0));
        assert_eq!(decl("p-px").padding, Sides::all(1.0));
        assert_eq!(decl("pl-[10px]").padding.left, Some(10.0));
        assert_eq!(decl("pt-[0.5rem]").padding.top, Some(8.0));
    }

    #[test]
    fn gap_uses_the_spacing_scale() {
        assert_eq!(decl("gap-2").gap, Some(8.0));
        assert_eq!(decl("gap-px").gap, Some(1.0));
        assert_eq!(decl("gap-[6px]").gap, Some(6.0));
    }

    #[test]
    fn text_is_a_size_or_a_color() {
        assert_eq!(decl("text-lg").font_size, Some(18.0));
        assert_eq!(decl("text-[15px]").font_size, Some(15.0));
        assert_eq!(
            decl("text-red-500").text_color,
            Some(Color::from_rgb_u32(0xef4444))
        );
        assert_eq!(decl("text-[#fff]").text_color, Some(Color::WHITE));
        assert_eq!(decl("c-white").text_color, Some(Color::WHITE));
    }

    #[test]
    fn border_is_a_width_or_a_color() {
        assert_eq!(decl("border").border_width, Some(1.0));
        assert_eq!(decl("border-2").border_width, Some(2.0));
        assert_eq!(decl("border-[1.5px]").border_width, Some(1.5));
        assert_eq!(decl("border-white").border_color, Some(Color::WHITE));
        assert_eq!(decl("border-[#000]").border_color, Some(Color::BLACK));
    }

    #[test]
    fn radius_scale() {
        assert_eq!(decl("rounded").radius, Some(4.0));
        assert_eq!(decl("rounded-lg").radius, Some(8.0));
        assert_eq!(decl("rounded-[3px]").radius, Some(3.0));
    }

    #[test]
    fn opacity_is_a_percentage() {
        assert_eq!(decl("op-50").opacity, Some(0.5));
        assert_eq!(decl("opacity-25").opacity, Some(0.25));
    }

    #[test]
    fn colors_take_an_opacity_suffix() {
        assert_eq!(decl("bg-black/40").background.map(|c| c.a), Some(0.4));
    }

    #[test]
    fn later_tokens_win() {
        assert_eq!(decl("p-2 p-4").padding, Sides::all(16.0));
    }

    #[test]
    fn unknown_tokens_are_errors() {
        let mut d = Declarations::default();
        for bad in [
            "flex",
            "bg-red-550",
            "text-huge",
            "rounded-enormous",
            "p-x",
            "p--1",
            "op-200",
            "m-4",
        ] {
            assert!(apply(bad, &mut d).is_err(), "{bad} should be rejected");
        }
    }

    #[test]
    fn a_bare_state_name_explains_itself() {
        let mut d = Declarations::default();
        let err = apply("hover", &mut d).unwrap_err().to_string();
        assert!(err.contains("(hover TOKEN ...)"), "{err}");
    }

    #[test]
    fn accent_and_placeholder_are_colors() {
        assert_eq!(decl("accent-white").accent, Some(Color::WHITE));
        assert_eq!(
            decl("placeholder-black/50").placeholder.map(|c| c.a),
            Some(0.5)
        );
    }

    #[test]
    fn checked_and_selected_are_one_state() {
        assert_eq!(split_state("checked:p-1").unwrap().0, Some(State::Checked));
        assert_eq!(split_state("selected:p-1").unwrap().0, Some(State::Checked));
    }

    #[test]
    fn state_prefixes() {
        assert_eq!(
            split_state("active:bg-red-500").unwrap(),
            (Some(State::Pressed), "bg-red-500")
        );
        assert_eq!(split_state("focus:border").unwrap().0, Some(State::Focused));
        assert!(split_state("dark:bg-red-500").is_err());
        assert!(split_state("hover:active:p-1").is_err());
    }
}
