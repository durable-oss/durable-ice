//! The rectangle the dock lays out in.

/// A rectangle in logical pixels: the dock's area, a group's place in it,
/// a floating panel.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    /// Left edge.
    pub x: f32,
    /// Top edge.
    pub y: f32,
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl Rect {
    /// A rectangle from its top-left corner and size.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_dock::Rect;
    /// let r = Rect::new(10.0, 20.0, 100.0, 50.0);
    /// assert_eq!((r.right(), r.bottom()), (110.0, 70.0));
    /// ```
    #[must_use]
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// The right edge.
    #[must_use]
    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    /// The bottom edge.
    #[must_use]
    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }

    /// Whether the point is inside, counting the top and left edges but
    /// not the bottom and right, so adjacent rectangles never both
    /// contain a point.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_dock::Rect;
    /// let r = Rect::new(0.0, 0.0, 10.0, 10.0);
    /// assert!(r.contains(0.0, 0.0));
    /// assert!(!r.contains(10.0, 5.0));
    /// ```
    #[must_use]
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    /// Whether every field is a finite number.
    pub(crate) fn is_finite(&self) -> bool {
        self.x.is_finite()
            && self.y.is_finite()
            && self.width.is_finite()
            && self.height.is_finite()
    }
}
