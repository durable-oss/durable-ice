//! Declarations: the resolved, toolkit-neutral properties of one style.

use durable_ice_layout::LayoutSpec;
use serde_json::Value;

use crate::color::Color;
use crate::error::{Result, StyleError};

/// A property per side, each set or not.
///
/// Sides are tracked separately so that `px-3` followed by `pt-1` leaves
/// the horizontal padding alone, the way it does in CSS.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Sides {
    /// Top.
    pub top: Option<f32>,
    /// Right.
    pub right: Option<f32>,
    /// Bottom.
    pub bottom: Option<f32>,
    /// Left.
    pub left: Option<f32>,
}

impl Sides {
    /// Sets all four sides.
    pub fn all(v: f32) -> Self {
        Self::xy(v, v)
    }

    /// Sets the horizontal sides to `x` and the vertical ones to `y`.
    pub fn xy(x: f32, y: f32) -> Self {
        Self {
            top: Some(y),
            right: Some(x),
            bottom: Some(y),
            left: Some(x),
        }
    }

    /// Whether no side is set.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    fn merge(&mut self, other: &Sides) {
        self.top = other.top.or(self.top);
        self.right = other.right.or(self.right);
        self.bottom = other.bottom.or(self.bottom);
        self.left = other.left.or(self.left);
    }
}

/// The properties one style sets.
///
/// Every field is optional: a declaration set says what it changes, not
/// what everything is. Layers are combined with [`Declarations::merge`],
/// later layers winning field by field, and whatever is still unset when
/// all layers are applied is left to the adapter's defaults.
///
/// Lengths are logical pixels, with `1rem = 16px`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Declarations {
    /// Fill behind the content.
    pub background: Option<Color>,
    /// Text and icon color.
    pub text_color: Option<Color>,
    /// Border color.
    pub border_color: Option<Color>,
    /// Border width.
    pub border_width: Option<f32>,
    /// Corner radius.
    pub radius: Option<f32>,
    /// Space between the border and the content.
    pub padding: Sides,
    /// Text size.
    pub font_size: Option<f32>,
    /// Opacity of the whole widget, `0.0..=1.0`.
    pub opacity: Option<f32>,
    /// The color of the part of a widget that shows its value: a
    /// checkbox's checkmark, a toggle's knob, a radio's dot, selected
    /// text.
    pub accent: Option<Color>,
    /// Placeholder text color.
    pub placeholder: Option<Color>,
    /// Space between a container's children, along whichever axis its
    /// layout places them.
    pub gap: Option<f32>,
    /// How a container arranges its children. Checked against the layout
    /// registry when the stylesheet loads.
    pub layout: Option<LayoutSpec>,
}

impl Declarations {
    /// Overlays `other` on `self`: every field `other` sets replaces the
    /// same field here, and every field it leaves unset is kept.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_style::{Color, Declarations};
    /// let mut base = Declarations { radius: Some(4.0), ..Default::default() };
    /// let hover = Declarations { background: Some(Color::WHITE), ..Default::default() };
    /// base.merge(&hover);
    /// assert_eq!(base.radius, Some(4.0));
    /// assert_eq!(base.background, Some(Color::WHITE));
    /// ```
    pub fn merge(&mut self, other: &Declarations) {
        self.background = other.background.or(self.background);
        self.text_color = other.text_color.or(self.text_color);
        self.border_color = other.border_color.or(self.border_color);
        self.border_width = other.border_width.or(self.border_width);
        self.radius = other.radius.or(self.radius);
        self.padding.merge(&other.padding);
        self.font_size = other.font_size.or(self.font_size);
        self.opacity = other.opacity.or(self.opacity);
        self.accent = other.accent.or(self.accent);
        self.placeholder = other.placeholder.or(self.placeholder);
        self.gap = other.gap.or(self.gap);
        if other.layout.is_some() {
            self.layout.clone_from(&other.layout);
        }
    }

    /// Whether nothing is set.
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Sets one property from a direct declaration, as written in a
    /// stylesheet rule: `:background "red-500"`, `:padding [4 8]`.
    ///
    /// Direct declarations are the escape hatch from the token vocabulary.
    /// Colors take any form [`Color::parse`] does; lengths are numbers of
    /// pixels.
    ///
    /// Returns `Ok(false)` if `key` is not a declaration at all, so the
    /// caller can decide whether it means something else.
    ///
    /// # Errors
    ///
    /// Returns [`StyleError::InvalidValue`] if `key` is a declaration but
    /// `value` is the wrong type or out of range.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_style::Declarations;
    /// use serde_json::json;
    /// let mut d = Declarations::default();
    /// assert!(d.set("radius", &json!(6))?);
    /// assert!(!d.set("hover", &json!({}))?);
    /// assert_eq!(d.radius, Some(6.0));
    /// # Ok::<(), durable_ice_style::StyleError>(())
    /// ```
    pub fn set(&mut self, key: &str, value: &Value) -> Result<bool> {
        match key {
            "background" => self.background = Some(color(key, value)?),
            "color" => self.text_color = Some(color(key, value)?),
            "border-color" => self.border_color = Some(color(key, value)?),
            "accent" => self.accent = Some(color(key, value)?),
            "placeholder" => self.placeholder = Some(color(key, value)?),
            "border-width" => self.border_width = Some(length(key, value)?),
            "radius" => self.radius = Some(length(key, value)?),
            "font-size" => self.font_size = Some(length(key, value)?),
            "gap" => self.gap = Some(length(key, value)?),
            "layout" => {
                self.layout = Some(
                    LayoutSpec::from_value(value)
                        .map_err(|e| StyleError::invalid(key, e.to_string()))?,
                );
            }
            "opacity" => {
                let v = number(key, value)?;
                if !(0.0..=1.0).contains(&v) {
                    return Err(StyleError::invalid(key, "must be from 0 to 1"));
                }
                self.opacity = Some(v);
            }
            "padding" => self.padding.merge(&padding(key, value)?),
            "padding-x" => {
                let v = length(key, value)?;
                self.padding.left = Some(v);
                self.padding.right = Some(v);
            }
            "padding-y" => {
                let v = length(key, value)?;
                self.padding.top = Some(v);
                self.padding.bottom = Some(v);
            }
            "padding-top" => self.padding.top = Some(length(key, value)?),
            "padding-right" => self.padding.right = Some(length(key, value)?),
            "padding-bottom" => self.padding.bottom = Some(length(key, value)?),
            "padding-left" => self.padding.left = Some(length(key, value)?),
            _ => return Ok(false),
        }
        Ok(true)
    }
}

fn color(key: &str, value: &Value) -> Result<Color> {
    let s = value
        .as_str()
        .ok_or_else(|| StyleError::invalid(key, "expected a color string"))?;
    Color::parse(s)
}

fn number(key: &str, value: &Value) -> Result<f32> {
    value
        .as_f64()
        .map(|v| v as f32)
        .ok_or_else(|| StyleError::invalid(key, "expected a number"))
}

fn length(key: &str, value: &Value) -> Result<f32> {
    let v = number(key, value)?;
    if v < 0.0 {
        return Err(StyleError::invalid(key, "must not be negative"));
    }
    Ok(v)
}

/// CSS shorthand order: one value for all sides, two for vertical then
/// horizontal, four for top, right, bottom, left.
fn padding(key: &str, value: &Value) -> Result<Sides> {
    if value.is_number() {
        return Ok(Sides::all(length(key, value)?));
    }
    let items = value
        .as_array()
        .ok_or_else(|| StyleError::invalid(key, "expected a number or a list"))?;
    let v: Vec<f32> = items
        .iter()
        .map(|item| length(key, item))
        .collect::<Result<_>>()?;
    match v.as_slice() {
        [all] => Ok(Sides::all(*all)),
        [y, x] => Ok(Sides::xy(*x, *y)),
        [t, r, b, l] => Ok(Sides {
            top: Some(*t),
            right: Some(*r),
            bottom: Some(*b),
            left: Some(*l),
        }),
        _ => Err(StyleError::invalid(key, "expected 1, 2 or 4 values")),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn padding_follows_css_shorthand_order() {
        let mut d = Declarations::default();
        d.set("padding", &json!([2, 8])).unwrap();
        assert_eq!(d.padding, Sides::xy(8.0, 2.0));

        d.set("padding", &json!([1, 2, 3, 4])).unwrap();
        assert_eq!(
            (
                d.padding.top,
                d.padding.right,
                d.padding.bottom,
                d.padding.left
            ),
            (Some(1.0), Some(2.0), Some(3.0), Some(4.0))
        );
    }

    #[test]
    fn a_single_side_leaves_the_others() {
        let mut d = Declarations::default();
        d.set("padding-x", &json!(12)).unwrap();
        d.set("padding-top", &json!(2)).unwrap();
        assert_eq!(d.padding.left, Some(12.0));
        assert_eq!(d.padding.top, Some(2.0));
        assert_eq!(d.padding.bottom, None);
    }

    #[test]
    fn bad_values_are_errors_not_silence() {
        let mut d = Declarations::default();
        assert!(d.set("radius", &json!("big")).is_err());
        assert!(d.set("radius", &json!(-1)).is_err());
        assert!(d.set("opacity", &json!(2)).is_err());
        assert!(d.set("background", &json!(3)).is_err());
        assert!(d.set("padding", &json!([1, 2, 3])).is_err());
    }

    #[test]
    fn merge_is_field_by_field() {
        let mut a = Declarations::default();
        a.set("padding", &json!(4)).unwrap();
        a.set("radius", &json!(2)).unwrap();
        let mut b = Declarations::default();
        b.set("padding-left", &json!(10)).unwrap();
        a.merge(&b);
        assert_eq!(a.padding.left, Some(10.0));
        assert_eq!(a.padding.right, Some(4.0));
        assert_eq!(a.radius, Some(2.0));
    }
}
