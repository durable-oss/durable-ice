//! A headless split pane: two panes side by side, or one above the other,
//! with a divider the user drags to share the space between them.
//!
//! The model keeps the first pane's share as a fraction of the space, so
//! a split survives the window being resized. The space itself is only
//! known to whoever lays the panes out, so every intent that moves the
//! divider carries it as `extent`: the length along the split's axis the
//! two panes share, divider excluded.
//!
//! The model owns the rules an adapter would otherwise repeat: neither
//! pane is made smaller than its minimum while there is room for both,
//! Escape during a drag puts the divider back where the drag started,
//! disabled refuses everything but letting go, and an intent that
//! changes nothing reports nothing.
//!
//! Styled under `split-pane`. The rule styles the divider, which is drawn
//! in the `hover`, `active` (dragged), `focus` and `disabled` states. The
//! panes are the app's to style.
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_split_pane::{Change, Intent, SplitPane};
//! use durable_ice_core::Component;
//!
//! let mut sidebar = SplitPane::new().ratio(0.25).min_first(100.0);
//! assert_eq!(sidebar.first_size(800.0), 200.0);
//!
//! sidebar.apply(Intent::Grab);
//! assert_eq!(
//!     sidebar.apply(Intent::Resize { first: 40.0, extent: 800.0 }),
//!     Some(Change::Resized(0.125)),
//! );
//! assert_eq!(sidebar.apply(Intent::Cancel), Some(Change::Resized(0.25)));
//! ```

#![forbid(unsafe_code)]

use durable_ice_core::{Component, Key, Orientation};

/// A split pane's model.
#[derive(Debug, Clone, PartialEq)]
pub struct SplitPane {
    /// How the panes sit: [`Orientation::Horizontal`] puts them side by
    /// side with an upright divider between, [`Orientation::Vertical`]
    /// stacks them.
    pub orientation: Orientation,
    /// The first pane's share of the space, from `0.0` to `1.0`. The
    /// minimums can override it when the panes are laid out; see
    /// [`SplitPane::first_size`].
    pub ratio: f32,
    /// The first pane's smallest size, in pixels.
    pub min_first: f32,
    /// The second pane's smallest size, in pixels.
    pub min_second: f32,
    /// How far, in pixels, an arrow key moves the divider.
    pub step: f32,
    /// Whether every intent that moves the divider is refused.
    pub disabled: bool,
    /// The ratio when the current drag started, or `None` when there is
    /// no drag.
    pub grabbed: Option<f32>,
}

impl SplitPane {
    /// An enabled, side-by-side split at the middle, with no minimums.
    /// Arrow keys move the divider 16 pixels.
    #[must_use]
    pub fn new() -> Self {
        Self {
            orientation: Orientation::Horizontal,
            ratio: 0.5,
            min_first: 0.0,
            min_second: 0.0,
            step: 16.0,
            disabled: false,
            grabbed: None,
        }
    }

    /// Sets how the panes sit.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_split_pane::SplitPane;
    /// use durable_ice_core::Orientation;
    /// let s = SplitPane::new().orientation(Orientation::Vertical);
    /// assert_eq!(s.orientation, Orientation::Vertical);
    /// ```
    #[must_use]
    pub fn orientation(mut self, orientation: Orientation) -> Self {
        self.orientation = orientation;
        self
    }

    /// Sets the first pane's share, clamped to `0.0..=1.0`. A share that
    /// is not a number is ignored.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_split_pane::SplitPane;
    /// assert_eq!(SplitPane::new().ratio(0.3).ratio, 0.3);
    /// assert_eq!(SplitPane::new().ratio(4.0).ratio, 1.0);
    /// assert_eq!(SplitPane::new().ratio(f32::NAN).ratio, 0.5);
    /// ```
    #[must_use]
    pub fn ratio(mut self, ratio: f32) -> Self {
        if !ratio.is_nan() {
            self.ratio = ratio.clamp(0.0, 1.0);
        }
        self
    }

    /// Sets the first pane's smallest size, in pixels. A size that is not
    /// a finite, non-negative number is ignored.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_split_pane::SplitPane;
    /// assert_eq!(SplitPane::new().min_first(120.0).min_first, 120.0);
    /// assert_eq!(SplitPane::new().min_first(-1.0).min_first, 0.0);
    /// ```
    #[must_use]
    pub fn min_first(mut self, min: f32) -> Self {
        if min.is_finite() && min >= 0.0 {
            self.min_first = min;
        }
        self
    }

    /// Sets the second pane's smallest size, in pixels. A size that is
    /// not a finite, non-negative number is ignored.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_split_pane::SplitPane;
    /// assert_eq!(SplitPane::new().min_second(80.0).min_second, 80.0);
    /// ```
    #[must_use]
    pub fn min_second(mut self, min: f32) -> Self {
        if min.is_finite() && min >= 0.0 {
            self.min_second = min;
        }
        self
    }

    /// Sets how far an arrow key moves the divider, in pixels. A step
    /// that is not a positive number is ignored.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_split_pane::SplitPane;
    /// assert_eq!(SplitPane::new().step(32.0).step, 32.0);
    /// assert_eq!(SplitPane::new().step(0.0).step, 16.0);
    /// ```
    #[must_use]
    pub fn step(mut self, step: f32) -> Self {
        if step.is_finite() && step > 0.0 {
            self.step = step;
        }
        self
    }

    /// Sets whether the split pane is disabled.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_split_pane::SplitPane;
    /// assert!(SplitPane::new().disabled(true).disabled);
    /// ```
    #[must_use]
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// Whether the divider is being dragged.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_split_pane::{Intent, SplitPane};
    /// use durable_ice_core::Component;
    /// let mut s = SplitPane::new();
    /// s.apply(Intent::Grab);
    /// assert!(s.is_dragging());
    /// ```
    #[must_use]
    pub fn is_dragging(&self) -> bool {
        self.grabbed.is_some()
    }

    /// The first pane's size, in pixels, when the panes share `extent`.
    /// The second pane gets the rest.
    ///
    /// This is the ratio's share of `extent`, kept within both minimums.
    /// When `extent` is too small for both minimums, the space is divided
    /// between the panes in proportion to them. An `extent` that is not a
    /// positive number gives `0.0`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_split_pane::SplitPane;
    /// let s = SplitPane::new().ratio(0.1).min_first(50.0).min_second(150.0);
    /// assert_eq!(s.first_size(1000.0), 100.0);
    /// assert_eq!(s.first_size(300.0), 50.0);
    /// // Too small for both: a quarter each way, as 50 is to 150.
    /// assert_eq!(s.first_size(100.0), 25.0);
    /// ```
    #[must_use]
    pub fn first_size(&self, extent: f32) -> f32 {
        self.clamped(self.ratio * extent, extent).unwrap_or(0.0)
    }

    /// The intent a key press means while the divider has focus, for
    /// panes that share `extent`.
    ///
    /// Follows WAI-ARIA's window splitter pattern: the arrows along the
    /// split's axis move the divider a step (Left and Up shrink the first
    /// pane, Right and Down grow it), Home and End move it as far as the
    /// minimums let it go, and Escape cancels a drag. Arrows across the
    /// axis mean nothing, and are left to whatever contains the split. A
    /// disabled split still maps the key: [`Component::apply`] refuses
    /// the intent, so the rule stays in one place.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_split_pane::{Intent, SplitPane};
    /// use durable_ice_core::Key;
    /// let s = SplitPane::new().step(10.0);
    /// assert_eq!(
    ///     s.on_key(Key::ArrowRight, 200.0),
    ///     Some(Intent::Resize { first: 110.0, extent: 200.0 }),
    /// );
    /// assert_eq!(s.on_key(Key::ArrowUp, 200.0), None);
    /// assert_eq!(s.on_key(Key::Escape, 200.0), Some(Intent::Cancel));
    /// ```
    #[must_use]
    pub fn on_key(&self, key: Key, extent: f32) -> Option<Intent> {
        let current = self.first_size(extent);
        let first = match (key, self.orientation) {
            (Key::ArrowRight, Orientation::Horizontal)
            | (Key::ArrowDown, Orientation::Vertical) => current + self.step,
            (Key::ArrowLeft, Orientation::Horizontal) | (Key::ArrowUp, Orientation::Vertical) => {
                current - self.step
            }
            (Key::Home, _) => 0.0,
            (Key::End, _) => f32::INFINITY,
            (Key::Escape, _) => return Some(Intent::Cancel),
            _ => return None,
        };
        Some(Intent::Resize { first, extent })
    }

    /// `first` kept within the minimums for panes sharing `extent`, or
    /// `None` if either is not a number or `extent` is not positive.
    fn clamped(&self, first: f32, extent: f32) -> Option<f32> {
        if first.is_nan() || !extent.is_finite() || extent <= 0.0 {
            return None;
        }
        let lo = self.min_first;
        let hi = extent - self.min_second;
        if lo <= hi {
            return Some(first.clamp(lo, hi));
        }
        let wanted = self.min_first + self.min_second;
        Some(extent * self.min_first / wanted)
    }

    /// Sets the ratio, reporting it if it moved.
    fn set_ratio(&mut self, ratio: f32) -> Option<Change> {
        if ratio == self.ratio {
            return None;
        }
        self.ratio = ratio;
        Some(Change::Resized(ratio))
    }
}

impl Default for SplitPane {
    /// The same as [`SplitPane::new`].
    fn default() -> Self {
        Self::new()
    }
}

/// What the user can do to a split pane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Intent {
    /// Start dragging the divider. The ratio is remembered so
    /// [`Intent::Cancel`] can put it back.
    Grab,
    /// Make the first pane `first` pixels long, of the `extent` the panes
    /// share, within the minimums. A drag, or an arrow key.
    Resize {
        /// The first pane's wanted size, in pixels.
        first: f32,
        /// The length the two panes share, divider excluded, in pixels.
        extent: f32,
    },
    /// Stop dragging, keeping the divider where it is.
    Release,
    /// Stop dragging, putting the divider back where the drag started.
    Cancel,
}

/// What can happen to a split pane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Change {
    /// The divider was picked up.
    Grabbed,
    /// The divider moved; this is the new ratio.
    Resized(f32),
    /// A drag ended with the divider at this ratio. Apps that save their
    /// layout save it here, not on every [`Change::Resized`].
    Released(f32),
}

impl Component for SplitPane {
    const NAME: &'static str = "split-pane";
    type Intent = Intent;
    type Change = Change;

    fn apply(&mut self, intent: Intent) -> Option<Change> {
        match intent {
            // Letting go is always allowed, so a split disabled mid-drag
            // is not left holding the divider.
            Intent::Release => self.grabbed.take().map(|_| Change::Released(self.ratio)),
            Intent::Cancel => {
                let start = self.grabbed.take()?;
                if self.disabled {
                    return None;
                }
                self.set_ratio(start)
            }
            _ if self.disabled => None,
            Intent::Grab => {
                if self.grabbed.is_some() {
                    return None;
                }
                self.grabbed = Some(self.ratio);
                Some(Change::Grabbed)
            }
            Intent::Resize { first, extent } => {
                let first = self.clamped(first, extent)?;
                self.set_ratio((first / extent).clamp(0.0, 1.0))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resize(s: &mut SplitPane, first: f32, extent: f32) -> Option<Change> {
        s.apply(Intent::Resize { first, extent })
    }

    #[test]
    fn defaults_to_an_even_side_by_side_split() {
        let s = SplitPane::default();
        assert_eq!(s.orientation, Orientation::Horizontal);
        assert_eq!(
            (s.ratio, s.min_first, s.min_second, s.step),
            (0.5, 0.0, 0.0, 16.0)
        );
        assert!(!s.disabled);
        assert!(!s.is_dragging());
    }

    #[test]
    fn resize_sets_the_ratio_from_pixels() {
        let mut s = SplitPane::new();
        assert_eq!(resize(&mut s, 300.0, 1000.0), Some(Change::Resized(0.3)));
        assert_eq!(s.first_size(2000.0), 600.0);
        assert_eq!(resize(&mut s, 600.0, 2000.0), None);
    }

    #[test]
    fn resize_stays_within_the_minimums() {
        let mut s = SplitPane::new().min_first(100.0).min_second(200.0);
        assert_eq!(resize(&mut s, 10.0, 1000.0), Some(Change::Resized(0.1)));
        assert_eq!(resize(&mut s, 990.0, 1000.0), Some(Change::Resized(0.8)));
        assert_eq!(resize(&mut s, f32::INFINITY, 1000.0), None);
    }

    #[test]
    fn a_resize_without_room_or_a_number_changes_nothing() {
        let mut s = SplitPane::new();
        for (first, extent) in [
            (10.0, 0.0),
            (10.0, -5.0),
            (10.0, f32::NAN),
            (10.0, f32::INFINITY),
            (f32::NAN, 100.0),
        ] {
            assert_eq!(resize(&mut s, first, extent), None, "{first} of {extent}");
        }
        assert_eq!(s.ratio, 0.5);
    }

    #[test]
    fn first_size_keeps_the_minimums_without_touching_the_ratio() {
        let s = SplitPane::new().ratio(0.9).min_second(100.0);
        assert_eq!(s.first_size(500.0), 400.0);
        assert_eq!(s.first_size(2000.0), 1800.0);
        assert_eq!(s.ratio, 0.9);
        assert_eq!(s.first_size(0.0), 0.0);
    }

    #[test]
    fn too_little_room_divides_in_proportion_to_the_minimums() {
        let s = SplitPane::new().min_first(100.0).min_second(300.0);
        assert_eq!(s.first_size(200.0), 50.0);
        let mut s = s;
        assert_eq!(resize(&mut s, 0.0, 200.0), Some(Change::Resized(0.25)));
    }

    #[test]
    fn grab_then_release_reports_the_final_ratio() {
        let mut s = SplitPane::new();
        assert_eq!(s.apply(Intent::Grab), Some(Change::Grabbed));
        assert_eq!(s.apply(Intent::Grab), None);
        resize(&mut s, 25.0, 100.0);
        assert_eq!(s.apply(Intent::Release), Some(Change::Released(0.25)));
        assert!(!s.is_dragging());
        assert_eq!(s.apply(Intent::Release), None);
    }

    #[test]
    fn cancel_puts_the_divider_back_where_the_drag_started() {
        let mut s = SplitPane::new().ratio(0.4);
        s.apply(Intent::Grab);
        resize(&mut s, 90.0, 100.0);
        assert_eq!(s.apply(Intent::Cancel), Some(Change::Resized(0.4)));
        assert!(!s.is_dragging());
        assert_eq!(s.apply(Intent::Cancel), None);
    }

    #[test]
    fn cancel_without_a_move_ends_the_drag_quietly() {
        let mut s = SplitPane::new();
        s.apply(Intent::Grab);
        assert_eq!(s.apply(Intent::Cancel), None);
        assert!(!s.is_dragging());
    }

    #[test]
    fn a_disabled_split_refuses_moves_but_lets_go() {
        let mut s = SplitPane::new().disabled(true);
        assert_eq!(s.apply(Intent::Grab), None);
        assert_eq!(resize(&mut s, 10.0, 100.0), None);
        assert_eq!(s.ratio, 0.5);

        let mut s = SplitPane::new();
        s.apply(Intent::Grab);
        resize(&mut s, 10.0, 100.0);
        s.disabled = true;
        assert_eq!(s.apply(Intent::Cancel), None);
        assert!(!s.is_dragging());
        assert_eq!(s.ratio, 0.1);

        s.disabled = false;
        s.apply(Intent::Grab);
        s.disabled = true;
        assert_eq!(s.apply(Intent::Release), Some(Change::Released(0.1)));
    }

    #[test]
    fn keys_follow_the_split_axis() {
        let across = SplitPane::new().step(10.0);
        let down = SplitPane::new()
            .step(10.0)
            .orientation(Orientation::Vertical);
        let r = |first| {
            Some(Intent::Resize {
                first,
                extent: 100.0,
            })
        };
        let cases = [
            (Key::ArrowRight, r(60.0), None),
            (Key::ArrowLeft, r(40.0), None),
            (Key::ArrowDown, None, r(60.0)),
            (Key::ArrowUp, None, r(40.0)),
            (Key::Home, r(0.0), r(0.0)),
            (Key::End, r(f32::INFINITY), r(f32::INFINITY)),
            (Key::Escape, Some(Intent::Cancel), Some(Intent::Cancel)),
            (Key::Enter, None, None),
            (Key::PageUp, None, None),
        ];
        for (key, horizontal, vertical) in cases {
            assert_eq!(across.on_key(key, 100.0), horizontal, "{key:?} across");
            assert_eq!(down.on_key(key, 100.0), vertical, "{key:?} down");
        }
    }

    #[test]
    fn keys_step_from_where_the_divider_is_drawn() {
        let mut s = SplitPane::new().ratio(0.0).min_first(50.0).step(10.0);
        let intent = s.on_key(Key::ArrowRight, 200.0);
        assert_eq!(
            intent,
            Some(Intent::Resize {
                first: 60.0,
                extent: 200.0
            })
        );
        assert_eq!(
            s.apply(intent.unwrap_or(Intent::Release)),
            Some(Change::Resized(0.3))
        );
    }

    #[test]
    fn home_and_end_go_as_far_as_the_minimums_allow() {
        let mut s = SplitPane::new().min_first(20.0).min_second(30.0);
        let home = s.on_key(Key::Home, 100.0).unwrap_or(Intent::Release);
        assert_eq!(s.apply(home), Some(Change::Resized(0.2)));
        let end = s.on_key(Key::End, 100.0).unwrap_or(Intent::Release);
        assert_eq!(s.apply(end), Some(Change::Resized(0.7)));
    }

    #[test]
    fn builders_ignore_values_that_make_no_sense() {
        let s = SplitPane::new()
            .ratio(-1.0)
            .min_first(f32::NAN)
            .min_second(f32::INFINITY)
            .step(-4.0);
        assert_eq!(
            (s.ratio, s.min_first, s.min_second, s.step),
            (0.0, 0.0, 0.0, 16.0)
        );
    }
}
