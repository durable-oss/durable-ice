//! Colors, and the three ways a stylesheet can name one.

use crate::error::{Result, StyleError};
use crate::palette::{PALETTE, SHADES};

/// A linear RGBA color with components in `0.0..=1.0`.
///
/// This crate owns its color type rather than borrowing a toolkit's, so
/// that the core stays headless. Each adapter converts at its edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Color {
    /// Red.
    pub r: f32,
    /// Green.
    pub g: f32,
    /// Blue.
    pub b: f32,
    /// Alpha.
    pub a: f32,
}

impl Color {
    /// Fully transparent black.
    pub const TRANSPARENT: Color = Color::rgba(0.0, 0.0, 0.0, 0.0);
    /// Opaque black.
    pub const BLACK: Color = Color::rgba(0.0, 0.0, 0.0, 1.0);
    /// Opaque white.
    pub const WHITE: Color = Color::rgba(1.0, 1.0, 1.0, 1.0);

    /// A color from its four components.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_style::Color;
    /// let c = Color::rgba(1.0, 0.5, 0.0, 1.0);
    /// assert_eq!(c.g, 0.5);
    /// ```
    pub const fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Self { r, g, b, a }
    }

    /// An opaque color from a packed `0xRRGGBB`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_style::Color;
    /// assert_eq!(Color::from_rgb_u32(0xffffff), Color::WHITE);
    /// ```
    pub fn from_rgb_u32(rgb: u32) -> Self {
        let channel = |shift: u32| ((rgb >> shift) & 0xff) as f32 / 255.0;
        Self::rgba(channel(16), channel(8), channel(0), 1.0)
    }

    /// The same color with its alpha multiplied by `factor`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_style::Color;
    /// assert_eq!(Color::WHITE.fade(0.5).a, 0.5);
    /// ```
    pub fn fade(self, factor: f32) -> Self {
        Self {
            a: self.a * factor,
            ..self
        }
    }

    /// Parses a color as a stylesheet writes one.
    ///
    /// Three forms are accepted:
    ///
    /// - a palette name: `red-500`, `neutral-50`, or the single-digit
    ///   shorthand UnoCSS also accepts, `red-5`;
    /// - a keyword: `black`, `white`, `transparent`;
    /// - a hex literal: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`.
    ///
    /// Any of them may carry an opacity suffix in percent, `red-500/40`.
    ///
    /// # Errors
    ///
    /// Returns [`StyleError::InvalidValue`] if `input` is none of the
    /// above, or the opacity suffix is not a number from 0 to 100.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_style::Color;
    /// let red = Color::parse("red-500")?;
    /// assert_eq!(red, Color::parse("#ef4444")?);
    /// assert_eq!(Color::parse("red-500/50")?.a, 0.5);
    /// # Ok::<(), durable_ice_style::StyleError>(())
    /// ```
    pub fn parse(input: &str) -> Result<Self> {
        let (base, alpha) = match input.split_once('/') {
            Some((base, pct)) => {
                let pct: f32 = pct
                    .parse()
                    .map_err(|_| StyleError::invalid(input, "opacity is not a number"))?;
                if !(0.0..=100.0).contains(&pct) {
                    return Err(StyleError::invalid(input, "opacity must be 0 to 100"));
                }
                (base, pct / 100.0)
            }
            None => (input, 1.0),
        };

        let color = match base {
            "black" => Self::BLACK,
            "white" => Self::WHITE,
            "transparent" => Self::TRANSPARENT,
            hex if hex.starts_with('#') => parse_hex(hex)?,
            named => parse_named(named)?,
        };
        Ok(color.fade(alpha))
    }
}

fn parse_hex(input: &str) -> Result<Color> {
    let digits = &input[1..];
    let bad = || StyleError::invalid(input, "not a hex color");
    if !digits.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(bad());
    }
    let nibble = |i: usize| u8::from_str_radix(&digits[i..=i], 16).map(|n| n * 17);
    let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16);

    let channels: Vec<u8> = match digits.len() {
        3 | 4 => (0..digits.len()).map(nibble).collect::<Result<_, _>>(),
        6 | 8 => (0..digits.len())
            .step_by(2)
            .map(byte)
            .collect::<Result<_, _>>(),
        _ => return Err(bad()),
    }
    .map_err(|_| bad())?;

    let f = |i: usize| channels.get(i).map_or(1.0, |&c| f32::from(c) / 255.0);
    Ok(Color::rgba(f(0), f(1), f(2), f(3)))
}

fn parse_named(input: &str) -> Result<Color> {
    let bad = || StyleError::invalid(input, "not a palette color");
    let (name, shade) = input.rsplit_once('-').ok_or_else(bad)?;
    let mut shade: u16 = shade.parse().map_err(|_| bad())?;
    // UnoCSS reads `red-5` as `red-500`. `red-50` is its own shade, so only
    // the single digits get widened.
    if (1..=9).contains(&shade) {
        shade *= 100;
    }
    let column = SHADES.iter().position(|&s| s == shade).ok_or_else(bad)?;
    let (_, row) = PALETTE.iter().find(|(n, _)| *n == name).ok_or_else(bad)?;
    Ok(Color::from_rgb_u32(row[column]))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn palette_names_resolve() {
        assert_eq!(
            Color::parse("amber-400").unwrap(),
            Color::from_rgb_u32(0xfbbf24)
        );
        assert_eq!(
            Color::parse("neutral-950").unwrap(),
            Color::from_rgb_u32(0x0a0a0a)
        );
    }

    #[test]
    fn single_digit_shades_widen_but_fifty_does_not() {
        assert_eq!(
            Color::parse("red-5").unwrap(),
            Color::parse("red-500").unwrap()
        );
        assert_eq!(
            Color::parse("red-50").unwrap(),
            Color::from_rgb_u32(0xfef2f2)
        );
    }

    #[test]
    fn hex_forms_agree() {
        let long = Color::parse("#ff8800").unwrap();
        let short = Color::parse("#f80").unwrap();
        assert_eq!(long, short);
        assert_eq!(Color::parse("#ff880080").unwrap().a, 128.0 / 255.0);
        assert_eq!(Color::parse("#f808").unwrap().a, 136.0 / 255.0);
    }

    #[test]
    fn opacity_suffix_applies_to_every_form() {
        assert_eq!(Color::parse("white/25").unwrap().a, 0.25);
        assert_eq!(Color::parse("#000/10").unwrap().a, 0.1);
        assert_eq!(Color::parse("sky-300/100").unwrap().a, 1.0);
    }

    #[test]
    fn rejects_what_it_does_not_know() {
        for bad in [
            "red",
            "red-450",
            "mauve-500",
            "#ff",
            "#gggggg",
            "red-500/x",
            "red-500/150",
        ] {
            assert!(Color::parse(bad).is_err(), "{bad} should not parse");
        }
    }
}
