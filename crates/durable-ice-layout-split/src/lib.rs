//! Equal-division layouts: `split-x` and `split-y`.
//!
//! The simplest useful layouts: divide the container's content box into
//! as many equal cells as there are children, with the stylesheet's gap
//! between cells, and give each child one cell whole. `split-x` divides
//! the width and gives every child the full height; `split-y` divides the
//! height and gives every child the full width.
//!
//! Padding is the container's (`p-4` and friends), taken off before the
//! layout runs, so these layouts only deal in the division and the gap.
//!
//! ```clojure
//! {:container/toolbar {:uno [:p-2 :gap-2] :layout "split-x"}}
//! ```
//!
//! Children's preferred sizes do not affect the division, only the
//! container's natural size: when the container shrinks to fit, every
//! cell is as big as the biggest child wants, so equal cells never cut a
//! child short.
//!
//! Neither layout takes parameters; any given are an error.
//!
//! # Examples
//!
//! ```
//! use durable_ice_layout::{Child, Rect, Size};
//! use durable_ice_layout_split::{Axis, Split};
//! use durable_ice_layout::Layout;
//!
//! let children = [Child::new(Size::new(30.0, 10.0)), Child::new(Size::new(50.0, 20.0))];
//! let rects = Split::new(Axis::X).arrange(Size::new(110.0, 40.0), &children, 10.0);
//! assert_eq!(rects, [Rect::new(0.0, 0.0, 50.0, 40.0), Rect::new(60.0, 0.0, 50.0, 40.0)]);
//! ```

#![forbid(unsafe_code)]

use durable_ice_layout::{Child, Layout, LayoutError, Params, Rect, Size, params, register_layout};

/// The axis a split divides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    /// Divide the width: children side by side.
    X,
    /// Divide the height: children stacked.
    Y,
}

/// An equal-division layout along one axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Split {
    axis: Axis,
}

impl Split {
    /// A split along `axis`.
    pub fn new(axis: Axis) -> Self {
        Self { axis }
    }

    /// The registered name for this split.
    pub fn name(self) -> &'static str {
        match self.axis {
            Axis::X => "split-x",
            Axis::Y => "split-y",
        }
    }

    /// Swaps width and height when splitting on Y, so the arithmetic below
    /// is written once, for X.
    fn orient(self, size: Size) -> Size {
        match self.axis {
            Axis::X => size,
            Axis::Y => Size::new(size.height, size.width),
        }
    }

    fn orient_rect(self, r: Rect) -> Rect {
        match self.axis {
            Axis::X => r,
            Axis::Y => Rect::new(r.y, r.x, r.height, r.width),
        }
    }
}

/// Total space taken by gaps between `n` cells.
fn gaps(n: usize, gap: f32) -> f32 {
    gap * n.saturating_sub(1) as f32
}

impl Layout for Split {
    fn natural_size(&self, children: &[Child], gap: f32) -> Size {
        let biggest = children
            .iter()
            .fold(Size::ZERO, |s, c| s.max(self.orient(c.preferred)));
        let n = children.len();
        self.orient(Size::new(
            biggest.width * n as f32 + gaps(n, gap),
            biggest.height,
        ))
    }

    fn arrange(&self, size: Size, children: &[Child], gap: f32) -> Vec<Rect> {
        let n = children.len();
        if n == 0 {
            return Vec::new();
        }
        let size = self.orient(size);
        // A box too small for its gaps gives every cell zero, rather than
        // negative, width; the gaps still hold their places.
        let cell = ((size.width - gaps(n, gap)) / n as f32).max(0.0);
        (0..n)
            .map(|i| {
                let x = i as f32 * (cell + gap);
                self.orient_rect(Rect::new(x, 0.0, cell, size.height))
            })
            .collect()
    }
}

fn build(axis: Axis) -> impl Fn(&Params) -> Result<Box<dyn Layout>, LayoutError> {
    move |p| {
        let split = Split::new(axis);
        params::only(p, split.name(), &[])?;
        Ok(Box::new(split))
    }
}

fn build_x(p: &Params) -> Result<Box<dyn Layout>, LayoutError> {
    build(Axis::X)(p)
}

fn build_y(p: &Params) -> Result<Box<dyn Layout>, LayoutError> {
    build(Axis::Y)(p)
}

register_layout!("split-x", build_x);
register_layout!("split-y", build_y);

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    fn kids(sizes: &[(f32, f32)]) -> Vec<Child> {
        sizes
            .iter()
            .map(|&(w, h)| Child::new(Size::new(w, h)))
            .collect()
    }

    #[test]
    fn split_x_divides_the_width_equally() {
        let rects =
            Split::new(Axis::X).arrange(Size::new(300.0, 50.0), &kids(&[(1.0, 1.0); 3]), 0.0);
        assert_eq!(
            rects,
            [
                Rect::new(0.0, 0.0, 100.0, 50.0),
                Rect::new(100.0, 0.0, 100.0, 50.0),
                Rect::new(200.0, 0.0, 100.0, 50.0),
            ]
        );
    }

    #[test]
    fn split_y_divides_the_height_equally() {
        let rects =
            Split::new(Axis::Y).arrange(Size::new(80.0, 100.0), &kids(&[(1.0, 1.0); 2]), 10.0);
        assert_eq!(
            rects,
            [
                Rect::new(0.0, 0.0, 80.0, 45.0),
                Rect::new(0.0, 55.0, 80.0, 45.0)
            ]
        );
    }

    #[test]
    fn preferred_sizes_do_not_change_the_division() {
        let rects = Split::new(Axis::X).arrange(
            Size::new(100.0, 10.0),
            &kids(&[(90.0, 1.0), (1.0, 1.0)]),
            0.0,
        );
        assert_eq!(rects[0].width, rects[1].width);
    }

    #[test]
    fn natural_size_fits_the_biggest_child_in_every_cell() {
        let children = kids(&[(30.0, 10.0), (50.0, 25.0), (20.0, 5.0)]);
        assert_eq!(
            Split::new(Axis::X).natural_size(&children, 4.0),
            Size::new(50.0 * 3.0 + 8.0, 25.0)
        );
        assert_eq!(
            Split::new(Axis::Y).natural_size(&children, 4.0),
            Size::new(50.0, 25.0 * 3.0 + 8.0)
        );
    }

    #[test]
    fn a_box_smaller_than_its_gaps_gives_empty_cells() {
        let rects =
            Split::new(Axis::X).arrange(Size::new(5.0, 10.0), &kids(&[(1.0, 1.0); 3]), 10.0);
        assert!(rects.iter().all(|r| r.width == 0.0));
        assert_eq!(rects[2].x, 20.0);
    }

    #[test]
    fn no_children_no_rects() {
        assert!(
            Split::new(Axis::X)
                .arrange(Size::new(10.0, 10.0), &[], 3.0)
                .is_empty()
        );
        assert_eq!(Split::new(Axis::Y).natural_size(&[], 3.0), Size::ZERO);
    }

    #[test]
    fn both_are_registered_and_reject_parameters() {
        assert!(durable_ice_layout::build("split-x", &Params::new()).is_ok());
        assert!(durable_ice_layout::build("split-y", &Params::new()).is_ok());
        let mut p = Params::new();
        p.insert("weights".into(), 1.into());
        assert!(durable_ice_layout::build("split-x", &p).is_err());
    }
}
