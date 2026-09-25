//! Sizes and rectangles, in logical pixels.

/// A width and a height.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Size {
    /// Width.
    pub width: f32,
    /// Height.
    pub height: f32,
}

impl Size {
    /// Zero by zero.
    pub const ZERO: Size = Size::new(0.0, 0.0);

    /// A size.
    pub const fn new(width: f32, height: f32) -> Self {
        Self { width, height }
    }

    /// The larger of each dimension.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_layout::Size;
    /// assert_eq!(Size::new(1.0, 5.0).max(Size::new(3.0, 2.0)), Size::new(3.0, 5.0));
    /// ```
    pub fn max(self, other: Size) -> Size {
        Size::new(self.width.max(other.width), self.height.max(other.height))
    }
}

/// A rectangle: position of the top-left corner, and size.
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
    /// A rectangle.
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    /// The rectangle's size.
    pub fn size(&self) -> Size {
        Size::new(self.width, self.height)
    }
}
