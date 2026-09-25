//! A headless slider: one number picked from a range, in steps.
//!
//! The model owns the rules an adapter would otherwise repeat: every
//! value it takes is clamped to the range and snapped to a step, the
//! ends of the range are always reachable even when the steps do not
//! divide it evenly, disabled refuses everything, and an intent that
//! changes nothing reports nothing.
//!
//! Styled under `slider`. A slider is drawn in the `hover`, `active`
//! (dragged) and `disabled` states.
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_slider::{Change, Intent, Slider};
//! use durable_ice_core::Component;
//!
//! let mut volume = Slider::new(0.0..=100.0).step(5.0).value(50.0);
//! assert_eq!(volume.apply(Intent::Increase), Some(Change::Changed(55.0)));
//! assert_eq!(volume.apply(Intent::Set(71.0)), Some(Change::Changed(70.0)));
//! assert_eq!(volume.apply(Intent::Set(69.0)), None);
//!
//! let mut locked = Slider::new(0.0..=100.0).disabled(true);
//! assert_eq!(locked.apply(Intent::Max), None);
//! ```

#![forbid(unsafe_code)]

use std::ops::RangeInclusive;

use durable_ice_core::{Component, Key};

/// How close, in steps, a value has to be to a step to count as on it.
/// Values reached by adding steps drift by a few ulps; without this,
/// `0.1 * 3` would sit just short of step 3 and `Increase` would land
/// back on it.
const ON_STEP: f32 = 1e-4;

/// A slider's model.
#[derive(Debug, Clone, PartialEq)]
pub struct Slider {
    /// The current value, within `min..=max`.
    pub value: f32,
    /// The lowest value.
    pub min: f32,
    /// The highest value.
    pub max: f32,
    /// The distance between neighboring values, counted from `min`.
    /// Always positive when set through [`Slider::step`].
    pub step: f32,
    /// How many steps Page Up and Page Down move.
    pub page_steps: u32,
    /// Whether every intent is refused.
    pub disabled: bool,
}

impl Slider {
    /// An enabled slider over `range`, in steps of 1, at the range's
    /// start. Page Up and Page Down move 10 steps.
    ///
    /// A reversed range is taken the right way round.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_slider::Slider;
    /// let s = Slider::new(10.0..=0.0);
    /// assert_eq!((s.min, s.max, s.value), (0.0, 10.0, 0.0));
    /// ```
    #[must_use]
    pub fn new(range: RangeInclusive<f32>) -> Self {
        let (a, b) = range.into_inner();
        let (min, max) = if a <= b { (a, b) } else { (b, a) };
        Self {
            value: min,
            min,
            max,
            step: 1.0,
            page_steps: 10,
            disabled: false,
        }
    }

    /// Sets the value, clamped to the range and snapped to a step.
    ///
    /// Set the step first: the value is snapped to the steps as they are
    /// when this is called. A value that is not a number is ignored.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_slider::Slider;
    /// assert_eq!(Slider::new(0.0..=10.0).step(2.0).value(4.9).value, 4.0);
    /// assert_eq!(Slider::new(0.0..=10.0).value(99.0).value, 10.0);
    /// ```
    #[must_use]
    pub fn value(mut self, value: f32) -> Self {
        if let Some(v) = self.snap(value) {
            self.value = v;
        }
        self
    }

    /// Sets the distance between neighboring values.
    ///
    /// A step that is not a positive number is ignored. The current value
    /// is snapped to the new steps.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_slider::Slider;
    /// assert_eq!(Slider::new(0.0..=1.0).step(0.25).step, 0.25);
    /// assert_eq!(Slider::new(0.0..=1.0).step(-1.0).step, 1.0);
    /// ```
    #[must_use]
    pub fn step(mut self, step: f32) -> Self {
        if step.is_finite() && step > 0.0 {
            self.step = step;
            let current = self.value;
            self = self.value(current);
        }
        self
    }

    /// Sets how many steps Page Up and Page Down move.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_slider::Slider;
    /// assert_eq!(Slider::new(0.0..=100.0).page_steps(25).page_steps, 25);
    /// ```
    #[must_use]
    pub fn page_steps(mut self, page_steps: u32) -> Self {
        self.page_steps = page_steps;
        self
    }

    /// Sets whether the slider is disabled.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_slider::Slider;
    /// assert!(Slider::new(0.0..=1.0).disabled(true).disabled);
    /// ```
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Where the value sits between the ends, from `0.0` at `min` to
    /// `1.0` at `max`; `0.0` when the range is a single value.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_slider::Slider;
    /// assert_eq!(Slider::new(0.0..=200.0).value(50.0).fraction(), 0.25);
    /// ```
    #[must_use]
    pub fn fraction(&self) -> f32 {
        let span = self.max - self.min;
        if span > 0.0 {
            ((self.value - self.min) / span).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// The intent a key press means while the slider has focus.
    ///
    /// Follows WAI-ARIA's slider pattern: Right and Up increase by a step,
    /// Left and Down decrease, Page Up and Page Down move a page, Home and
    /// End go to the ends. A disabled slider still maps the key:
    /// [`Component::apply`] refuses the intent, so the rule stays in one
    /// place.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_slider::{Intent, Slider};
    /// use durable_ice_core::Key;
    /// let s = Slider::new(0.0..=1.0);
    /// assert_eq!(s.on_key(Key::ArrowUp), Some(Intent::Increase));
    /// assert_eq!(s.on_key(Key::Home), Some(Intent::Min));
    /// assert_eq!(s.on_key(Key::Space), None);
    /// ```
    #[must_use]
    pub fn on_key(&self, key: Key) -> Option<Intent> {
        match key {
            Key::ArrowRight | Key::ArrowUp => Some(Intent::Increase),
            Key::ArrowLeft | Key::ArrowDown => Some(Intent::Decrease),
            Key::PageUp => Some(Intent::IncreasePage),
            Key::PageDown => Some(Intent::DecreasePage),
            Key::Home => Some(Intent::Min),
            Key::End => Some(Intent::Max),
            _ => None,
        }
    }

    /// `v` clamped to the range and moved to the nearest step, or `None`
    /// if it is not a number. The ends are kept as they are, so `max` is
    /// reachable when the steps overshoot it.
    fn snap(&self, v: f32) -> Option<f32> {
        if v.is_nan() {
            return None;
        }
        let v = v.clamp(self.min, self.max);
        if v == self.min || v == self.max || !self.has_steps() {
            return Some(v);
        }
        let k = ((v - self.min) / self.step).round();
        Some((self.min + k * self.step).min(self.max))
    }

    /// The value `n` steps above (positive) or below (negative) the
    /// current one, on the steps and within the range.
    ///
    /// A value between steps moves to the neighboring step in the
    /// direction asked, so from `9.0` in `0..=10` with a step of `3`,
    /// one step down is `6.0` and one step up is the end, `10.0`.
    fn moved(&self, n: i64) -> f32 {
        if !self.has_steps() || n == 0 {
            return self.value;
        }
        let k = (self.value - self.min) / self.step;
        let k = if (k - k.round()).abs() < ON_STEP {
            k.round()
        } else if n > 0 {
            k.floor()
        } else {
            k.ceil()
        };
        let target = self.min + (k + n as f32) * self.step;
        target.clamp(self.min, self.max)
    }

    /// Whether the step can be moved by: a positive number.
    fn has_steps(&self) -> bool {
        self.step.is_finite() && self.step > 0.0
    }
}

impl Default for Slider {
    /// A slider over `0..=100`, in steps of 1, at 0.
    fn default() -> Self {
        Self::new(0.0..=100.0)
    }
}

/// What the user can do to a slider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Intent {
    /// Move to this value, clamped and snapped to a step. A drag or a
    /// click on the rail.
    Set(f32),
    /// Move one step up.
    Increase,
    /// Move one step down.
    Decrease,
    /// Move a page of steps up.
    IncreasePage,
    /// Move a page of steps down.
    DecreasePage,
    /// Move to the lowest value.
    Min,
    /// Move to the highest value.
    Max,
}

/// What can happen to a slider.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    /// It moved; this is the new value.
    Changed(f32),
}

impl Component for Slider {
    const NAME: &'static str = "slider";
    type Intent = Intent;
    type Change = Change;

    fn apply(&mut self, intent: Intent) -> Option<Change> {
        if self.disabled {
            return None;
        }
        let page = i64::from(self.page_steps);
        let next = match intent {
            Intent::Set(v) => self.snap(v)?,
            Intent::Increase => self.moved(1),
            Intent::Decrease => self.moved(-1),
            Intent::IncreasePage => self.moved(page),
            Intent::DecreasePage => self.moved(-page),
            Intent::Min => self.min,
            Intent::Max => self.max,
        };
        if next == self.value {
            return None;
        }
        self.value = next;
        Some(Change::Changed(next))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed(s: &mut Slider, intent: Intent) -> Option<f32> {
        s.apply(intent).map(|Change::Changed(v)| v)
    }

    #[test]
    fn defaults_to_zero_through_a_hundred() {
        let s = Slider::default();
        assert_eq!((s.min, s.max, s.value, s.step), (0.0, 100.0, 0.0, 1.0));
        assert_eq!(s.page_steps, 10);
        assert!(!s.disabled);
    }

    #[test]
    fn set_clamps_and_snaps() {
        let mut s = Slider::new(0.0..=10.0).step(2.0);
        assert_eq!(changed(&mut s, Intent::Set(3.2)), Some(4.0));
        assert_eq!(changed(&mut s, Intent::Set(4.9)), None);
        assert_eq!(changed(&mut s, Intent::Set(-5.0)), Some(0.0));
        assert_eq!(changed(&mut s, Intent::Set(f32::INFINITY)), Some(10.0));
        assert_eq!(changed(&mut s, Intent::Set(f32::NAN)), None);
        assert_eq!(s.value, 10.0);
    }

    #[test]
    fn steps_count_from_min() {
        let mut s = Slider::new(1.0..=11.0).step(3.0);
        assert_eq!(changed(&mut s, Intent::Set(3.0)), Some(4.0));
        assert_eq!(changed(&mut s, Intent::Increase), Some(7.0));
    }

    #[test]
    fn increase_and_decrease_move_one_step_and_stop_at_the_ends() {
        let mut s = Slider::new(0.0..=2.0).step(1.0);
        assert_eq!(changed(&mut s, Intent::Decrease), None);
        assert_eq!(changed(&mut s, Intent::Increase), Some(1.0));
        assert_eq!(changed(&mut s, Intent::Increase), Some(2.0));
        assert_eq!(changed(&mut s, Intent::Increase), None);
        assert_eq!(changed(&mut s, Intent::Decrease), Some(1.0));
    }

    #[test]
    fn uneven_steps_still_reach_both_ends() {
        let mut s = Slider::new(0.0..=10.0).step(3.0).value(9.0);
        assert_eq!(changed(&mut s, Intent::Increase), Some(10.0));
        assert_eq!(changed(&mut s, Intent::Decrease), Some(9.0));
        assert_eq!(changed(&mut s, Intent::Set(10.0)), Some(10.0));
        assert_eq!(changed(&mut s, Intent::Set(9.9)), Some(9.0));
    }

    #[test]
    fn a_value_between_steps_moves_to_the_neighbor_in_that_direction() {
        let mut s = Slider::new(0.0..=10.0).step(2.0);
        s.value = 5.0;
        assert_eq!(changed(&mut s, Intent::Increase), Some(6.0));
        s.value = 5.0;
        assert_eq!(changed(&mut s, Intent::Decrease), Some(4.0));
    }

    #[test]
    fn fractional_steps_do_not_stall_on_rounding() {
        let mut s = Slider::new(0.0..=1.0).step(0.1);
        for _ in 0..10 {
            assert!(
                s.apply(Intent::Increase).is_some(),
                "stalled at {}",
                s.value
            );
        }
        assert!((s.value - 1.0).abs() < 1e-5);
        assert_eq!(s.apply(Intent::Increase), None);
    }

    #[test]
    fn pages_move_page_steps() {
        let mut s = Slider::new(0.0..=100.0).step(2.0).page_steps(5);
        assert_eq!(changed(&mut s, Intent::IncreasePage), Some(10.0));
        assert_eq!(changed(&mut s, Intent::DecreasePage), Some(0.0));
        let mut s = s.value(96.0);
        assert_eq!(changed(&mut s, Intent::IncreasePage), Some(100.0));
    }

    #[test]
    fn min_and_max_jump_to_the_ends() {
        let mut s = Slider::new(-5.0..=5.0);
        assert_eq!(changed(&mut s, Intent::Min), None);
        assert_eq!(changed(&mut s, Intent::Max), Some(5.0));
        assert_eq!(changed(&mut s, Intent::Min), Some(-5.0));
    }

    #[test]
    fn a_disabled_slider_refuses_everything() {
        let mut s = Slider::new(0.0..=10.0).value(5.0).disabled(true);
        for intent in [
            Intent::Set(1.0),
            Intent::Increase,
            Intent::Decrease,
            Intent::IncreasePage,
            Intent::DecreasePage,
            Intent::Min,
            Intent::Max,
        ] {
            assert_eq!(s.apply(intent), None);
        }
        assert_eq!(s.value, 5.0);
    }

    #[test]
    fn a_single_value_range_never_changes() {
        let mut s = Slider::new(3.0..=3.0);
        assert_eq!(s.fraction(), 0.0);
        assert_eq!(s.apply(Intent::Increase), None);
        assert_eq!(s.apply(Intent::Set(10.0)), None);
    }

    #[test]
    fn a_changed_step_resnaps_the_value() {
        let s = Slider::new(0.0..=10.0).value(7.0).step(5.0);
        assert_eq!(s.value, 5.0);
        let s = Slider::new(0.0..=10.0).step(0.0).step(f32::NAN);
        assert_eq!(s.step, 1.0);
    }

    #[test]
    fn a_step_set_directly_to_zero_moves_nothing_but_set_still_clamps() {
        let mut s = Slider::new(0.0..=10.0);
        s.step = 0.0;
        assert_eq!(s.apply(Intent::Increase), None);
        assert_eq!(changed(&mut s, Intent::Set(3.3)), Some(3.3));
        assert_eq!(changed(&mut s, Intent::Set(30.0)), Some(10.0));
    }

    #[test]
    fn keys_follow_the_aria_slider_pattern() {
        let s = Slider::default();
        let cases = [
            (Key::ArrowRight, Some(Intent::Increase)),
            (Key::ArrowUp, Some(Intent::Increase)),
            (Key::ArrowLeft, Some(Intent::Decrease)),
            (Key::ArrowDown, Some(Intent::Decrease)),
            (Key::PageUp, Some(Intent::IncreasePage)),
            (Key::PageDown, Some(Intent::DecreasePage)),
            (Key::Home, Some(Intent::Min)),
            (Key::End, Some(Intent::Max)),
            (Key::Enter, None),
            (Key::Space, None),
            (Key::Escape, None),
        ];
        for (key, intent) in cases {
            assert_eq!(s.on_key(key), intent, "{key:?}");
        }
    }
}
