//! A flexbox-style layout, `flex`, solved with Cassowary.
//!
//! Children sit in a line along the main axis (a row or a column). Each
//! starts at its *basis* size, then free space is shared out by *grow*
//! factor, or a shortfall taken back by *shrink* factor, within each
//! child's `min` and `max`. Whatever space is left over is placed by
//! `justify`; the cross axis is settled by `align`.
//!
//! ```clojure
//! {:container/toolbar {:uno [:p-2 :gap-2]
//!                      :layout {:kind "flex" :justify "space-between" :align "center"}}
//!  :container/body    {:layout {:kind "flex" :direction "column"
//!                               :children [{} {:grow 1} {}]}}}
//! ```
//!
//! # Parameters
//!
//! On the layout:
//!
//! | Key          | Values                                                         | Default   |
//! | ------------ | -------------------------------------------------------------- | --------- |
//! | `direction`  | `row`, `column`                                                | `row`     |
//! | `justify`    | `start`, `end`, `center`, `space-between`, `space-around`      | `start`   |
//! | `align`      | `start`, `end`, `center`, `stretch`                            | `stretch` |
//!
//! On each child, all lengths in pixels along the main axis:
//!
//! | Key      | Meaning                                                   | Default               |
//! | -------- | --------------------------------------------------------- | --------------------- |
//! | `grow`   | share of free space, relative to the other children       | `0`                   |
//! | `shrink` | share of a shortfall, weighted by basis as in CSS         | `1`                   |
//! | `basis`  | starting size                                             | the preferred size    |
//! | `min`    | never smaller than this                                   | `0`                   |
//! | `max`    | never larger than this                                    | none                  |
//!
//! # How it is solved
//!
//! Each arrangement is a small linear system handed to the Cassowary
//! solver. Per child there is a position and a size; shared across the
//! line are a grow unit `g`, a shrink unit `s`, and a spacing unit for the
//! `space-*` modes. In descending strength:
//!
//! - **required**: sizes within `min`/`max`, `g`, `s` and spacing not
//!   negative, and each child starting one gap (plus spacing) after the
//!   previous one ends;
//! - **strong**: `size = basis + grow·g − shrink·basis·s` for each child;
//! - **medium**: the line fits the box, the line fills the box when any
//!   child can grow, and the `justify` placement;
//! - **weak**: `g = 0` and `s = 0`, so neither moves unless something
//!   stronger needs it.
//!
//! One solve cannot redistribute around a child that hits its bound: the
//! bound is required, the size equation only strong, so the solver would
//! rather overflow than bend the others' equations further. CSS handles
//! this by *freezing* a clamped item at its bound and sharing the space
//! again among the rest, and this layout does the same: solve, freeze any
//! child the solver pinned to a bound, and solve again, at most once per
//! child.
//!
//! The cross axis needs no solver: each child is stretched to the line or
//! placed at its preferred size.
//!
//! # Examples
//!
//! ```
//! use durable_ice_layout::{Child, Layout, Params, Size};
//! use durable_ice_layout_flex::Flex;
//! use serde_json::json;
//!
//! let grow = |n: i32| {
//!     let mut p = Params::new();
//!     p.insert("grow".into(), json!(n));
//!     p
//! };
//! let children = [
//!     Child::new(Size::new(20.0, 10.0)).with_params(grow(1)),
//!     Child::new(Size::new(20.0, 10.0)).with_params(grow(3)),
//! ];
//! let rects = Flex::default().arrange(Size::new(120.0, 10.0), &children, 0.0);
//! // 80px free, shared 1:3.
//! assert!((rects[0].width - 40.0).abs() < 0.01);
//! assert!((rects[1].width - 80.0).abs() < 0.01);
//! ```

#![forbid(unsafe_code)]

use cassowary::WeightedRelation::{EQ, GE, LE};
use cassowary::strength::{MEDIUM, REQUIRED, STRONG, WEAK};
use cassowary::{Constraint, Expression, Solver, Variable};
use durable_ice_layout::{Child, Layout, LayoutError, Params, Rect, Size, params, register_layout};

const NAME: &str = "flex";

/// The main axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Direction {
    /// Children side by side, left to right.
    #[default]
    Row,
    /// Children stacked, top to bottom.
    Column,
}

/// Placement of leftover space along the main axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Justify {
    /// Children packed at the start.
    #[default]
    Start,
    /// Children packed at the end.
    End,
    /// Children packed in the middle.
    Center,
    /// First and last child at the edges, equal space between the rest.
    SpaceBetween,
    /// Equal space around each child: half at each outer edge.
    SpaceAround,
}

/// Placement of each child on the cross axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    /// At the start, at the child's preferred size.
    Start,
    /// At the end, at the child's preferred size.
    End,
    /// In the middle, at the child's preferred size.
    Center,
    /// The full cross size of the line.
    #[default]
    Stretch,
}

/// The flex layout. Build one from parameters with
/// `durable_ice_layout::build("flex", ..)`, or directly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Flex {
    /// The main axis.
    pub direction: Direction,
    /// Leftover space on the main axis.
    pub justify: Justify,
    /// Cross-axis placement.
    pub align: Align,
}

impl Flex {
    /// Reads a flex layout from its parameters.
    ///
    /// # Errors
    ///
    /// Returns [`LayoutError::InvalidParam`] for an unknown key or value.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_layout::Params;
    /// use durable_ice_layout_flex::{Direction, Flex, Justify};
    /// use serde_json::json;
    /// let mut p = Params::new();
    /// p.insert("direction".into(), json!("column"));
    /// p.insert("justify".into(), json!("center"));
    /// let flex = Flex::from_params(&p)?;
    /// assert_eq!((flex.direction, flex.justify), (Direction::Column, Justify::Center));
    /// # Ok::<(), durable_ice_layout::LayoutError>(())
    /// ```
    pub fn from_params(p: &Params) -> Result<Self, LayoutError> {
        params::only(p, NAME, &["direction", "justify", "align"])?;
        let direction = match params::choice(p, NAME, "direction", &["row", "column"])? {
            Some(1) => Direction::Column,
            _ => Direction::Row,
        };
        let justify = match params::choice(
            p,
            NAME,
            "justify",
            &["start", "end", "center", "space-between", "space-around"],
        )? {
            Some(1) => Justify::End,
            Some(2) => Justify::Center,
            Some(3) => Justify::SpaceBetween,
            Some(4) => Justify::SpaceAround,
            _ => Justify::Start,
        };
        let align = match params::choice(p, NAME, "align", &["start", "end", "center", "stretch"])?
        {
            Some(0) => Align::Start,
            Some(1) => Align::End,
            Some(2) => Align::Center,
            _ => Align::Stretch,
        };
        Ok(Self {
            direction,
            justify,
            align,
        })
    }

    /// (main, cross) for a size.
    fn split(self, s: Size) -> (f32, f32) {
        match self.direction {
            Direction::Row => (s.width, s.height),
            Direction::Column => (s.height, s.width),
        }
    }

    fn rect(self, main: f32, cross: f32, main_len: f32, cross_len: f32) -> Rect {
        match self.direction {
            Direction::Row => Rect::new(main, cross, main_len, cross_len),
            Direction::Column => Rect::new(cross, main, cross_len, main_len),
        }
    }
}

/// A child's main-axis parameters, read and defaulted.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Item {
    grow: f64,
    shrink: f64,
    basis: f64,
    min: f64,
    max: Option<f64>,
    cross: f32,
}

impl Item {
    /// Reads a child's parameters. Children's parameters are checked when
    /// the stylesheet loads (see [`check_child`]), so anything malformed
    /// here came from code, and falls back to the default rather than
    /// failing a frame.
    fn read(flex: Flex, child: &Child) -> Item {
        let (preferred_main, cross) = flex.split(child.preferred);
        let get = |key| {
            params::non_negative(&child.params, NAME, key)
                .ok()
                .flatten()
                .map(f64::from)
        };
        let min = get("min").unwrap_or(0.0);
        // A max below min would make the system infeasible; min wins, as
        // in CSS.
        let max = get("max").map(|m| m.max(min));
        let basis = get("basis").unwrap_or(f64::from(preferred_main));
        Item {
            grow: get("grow").unwrap_or(0.0),
            shrink: get("shrink").unwrap_or(1.0),
            basis,
            min,
            max,
            cross,
        }
    }

    fn clamp(&self, v: f64) -> f64 {
        let v = v.max(self.min);
        self.max.map_or(v, |m| v.min(m))
    }
}

/// Checks one child's parameters, for use when a stylesheet loads.
///
/// # Errors
///
/// Returns [`LayoutError::InvalidParam`] for an unknown key, or a value
/// that is not a non-negative number.
///
/// # Examples
///
/// ```
/// use durable_ice_layout::Params;
/// use serde_json::json;
/// let mut p = Params::new();
/// p.insert("gorw".into(), json!(1));
/// assert!(durable_ice_layout_flex::check_child(&p).is_err());
/// ```
pub fn check_child(p: &Params) -> Result<(), LayoutError> {
    const KEYS: [&str; 5] = ["grow", "shrink", "basis", "min", "max"];
    params::only(p, NAME, &KEYS)?;
    for key in KEYS {
        params::non_negative(p, NAME, key)?;
    }
    Ok(())
}

/// Solves the main axis: (position, size) per item.
///
/// `frozen[i]` holds a size item `i` must take, once an earlier pass found
/// it pinned to a bound.
fn solve_main(
    items: &[Item],
    frozen: &[Option<f64>],
    size: f64,
    gap: f64,
    justify: Justify,
) -> Vec<(f64, f64)> {
    let n = items.len();
    let pos: Vec<Variable> = (0..n).map(|_| Variable::new()).collect();
    let len: Vec<Variable> = (0..n).map(|_| Variable::new()).collect();
    let (g, s, space) = (Variable::new(), Variable::new(), Variable::new());

    let mut cs: Vec<Constraint> = vec![
        g | GE(REQUIRED) | 0.0,
        s | GE(REQUIRED) | 0.0,
        space | GE(REQUIRED) | 0.0,
        pos[0] | GE(REQUIRED) | 0.0,
        g | EQ(WEAK) | 0.0,
        s | EQ(WEAK) | 0.0,
    ];

    for (i, item) in items.iter().enumerate() {
        cs.push(len[i] | GE(REQUIRED) | item.min);
        if let Some(max) = item.max {
            cs.push(len[i] | LE(REQUIRED) | max);
        }
        match frozen[i] {
            Some(fixed) => cs.push(len[i] | EQ(REQUIRED) | fixed),
            None => cs.push(
                len[i]
                    | EQ(STRONG)
                    | (Expression::from_constant(item.basis) + g * item.grow
                        - s * (item.shrink * item.basis)),
            ),
        }
        if i + 1 < n {
            cs.push(pos[i + 1] | EQ(REQUIRED) | (pos[i] + len[i] + space + gap));
        }
    }

    let end = pos[n - 1] + len[n - 1];
    cs.push(end.clone() | LE(MEDIUM) | size);
    if items
        .iter()
        .zip(frozen)
        .any(|(it, f)| f.is_none() && it.grow > 0.0)
    {
        cs.push(end.clone() | GE(MEDIUM) | size);
    }

    match justify {
        Justify::SpaceBetween | Justify::SpaceAround => {}
        _ => cs.push(space | EQ(REQUIRED) | 0.0),
    }
    match justify {
        Justify::Start => cs.push(pos[0] | EQ(MEDIUM) | 0.0),
        Justify::End => cs.push(end | EQ(MEDIUM) | size),
        Justify::Center => {
            // Equal margins: start = size − end.
            cs.push((pos[0] + pos[n - 1] + len[n - 1]) | EQ(MEDIUM) | size);
        }
        Justify::SpaceBetween => {
            cs.push(pos[0] | EQ(MEDIUM) | 0.0);
            cs.push(end | EQ(MEDIUM) | size);
        }
        Justify::SpaceAround => {
            // Half a spacing unit outside each end.
            cs.push(pos[0] | EQ(REQUIRED) | (space * 0.5));
            cs.push((end + space * 0.5) | EQ(MEDIUM) | size);
        }
    }

    let mut solver = Solver::new();
    // Every constraint above is satisfiable at required strength: nothing
    // required conflicts (min <= max is enforced in `Item::read`, and the
    // only required equalities are the chain, frozen sizes within their
    // bounds, and `space = 0` or its half at the start). Should the solver
    // disagree, the fallback is the basis sizes packed at the start rather
    // than a failed frame.
    if solver.add_constraints(&cs).is_err() {
        let mut at = 0.0;
        return items
            .iter()
            .map(|it| {
                let l = it.clamp(it.basis);
                let r = (at, l);
                at += l + gap;
                r
            })
            .collect();
    }
    (0..n)
        .map(|i| (solver.get_value(pos[i]), solver.get_value(len[i])))
        .collect()
}

/// How close to a bound counts as pinned to it. Cassowary's arithmetic is
/// exact enough that this only absorbs float noise.
const PINNED: f64 = 1e-6;

impl Layout for Flex {
    fn natural_size(&self, children: &[Child], gap: f32) -> Size {
        let items: Vec<Item> = children.iter().map(|c| Item::read(*self, c)).collect();
        let main: f64 = items.iter().map(|it| it.clamp(it.basis)).sum::<f64>()
            + f64::from(gap) * items.len().saturating_sub(1) as f64;
        let cross = items.iter().fold(0.0_f32, |m, it| m.max(it.cross));
        match self.direction {
            Direction::Row => Size::new(main as f32, cross),
            Direction::Column => Size::new(cross, main as f32),
        }
    }

    fn arrange(&self, size: Size, children: &[Child], gap: f32) -> Vec<Rect> {
        if children.is_empty() {
            return Vec::new();
        }
        let items: Vec<Item> = children.iter().map(|c| Item::read(*self, c)).collect();
        let (main_size, cross_size) = self.split(size);
        let (main_size, gap) = (f64::from(main_size), f64::from(gap));

        let mut frozen = vec![None; items.len()];
        let mut solved = solve_main(&items, &frozen, main_size, gap, self.justify);
        for _ in 0..items.len() {
            let mut changed = false;
            for (i, item) in items.iter().enumerate() {
                if frozen[i].is_some() {
                    continue;
                }
                let l = solved[i].1;
                let at_min = l <= item.min + PINNED && item.basis > item.min;
                let at_max = item.max.is_some_and(|m| l >= m - PINNED && item.basis < m);
                if at_min || at_max {
                    frozen[i] = Some(item.clamp(l));
                    changed = true;
                }
            }
            if !changed {
                break;
            }
            solved = solve_main(&items, &frozen, main_size, gap, self.justify);
        }

        items
            .iter()
            .zip(solved)
            .map(|(item, (at, l))| {
                let (cross_at, cross_len) = match self.align {
                    Align::Stretch => (0.0, cross_size),
                    other => {
                        let c = item.cross.min(cross_size);
                        let at = match other {
                            Align::End => cross_size - c,
                            Align::Center => (cross_size - c) / 2.0,
                            _ => 0.0,
                        };
                        (at, c)
                    }
                };
                self.rect(at as f32, cross_at, l as f32, cross_len)
            })
            .collect()
    }
}

fn build(p: &Params) -> Result<Box<dyn Layout>, LayoutError> {
    Ok(Box::new(Flex::from_params(p)?))
}

register_layout!(NAME, build, check_child);

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A child with a preferred size and parameters from a JSON object.
    fn kid(w: f32, h: f32, p: serde_json::Value) -> Child {
        let params = p.as_object().cloned().unwrap_or_default();
        Child::new(Size::new(w, h)).with_params(params)
    }

    fn flex(p: serde_json::Value) -> Flex {
        Flex::from_params(p.as_object().unwrap()).unwrap()
    }

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 0.01
    }

    fn assert_rects(got: &[Rect], want: &[(f32, f32, f32, f32)]) {
        assert_eq!(got.len(), want.len());
        for (g, &(x, y, w, h)) in got.iter().zip(want) {
            assert!(
                close(g.x, x) && close(g.y, y) && close(g.width, w) && close(g.height, h),
                "got {got:?}, want {want:?}"
            );
        }
    }

    #[test]
    fn without_grow_children_keep_their_basis_packed_at_the_start() {
        let kids = [kid(30.0, 10.0, json!({})), kid(50.0, 20.0, json!({}))];
        let rects = Flex::default().arrange(Size::new(200.0, 20.0), &kids, 5.0);
        assert_rects(&rects, &[(0.0, 0.0, 30.0, 20.0), (35.0, 0.0, 50.0, 20.0)]);
    }

    #[test]
    fn free_space_is_shared_by_grow() {
        let kids = [
            kid(10.0, 10.0, json!({"grow": 1})),
            kid(10.0, 10.0, json!({})),
            kid(10.0, 10.0, json!({"grow": 2})),
        ];
        // 100 − 30 basis = 70 free, shared 1:0:2.
        let rects = Flex::default().arrange(Size::new(100.0, 10.0), &kids, 0.0);
        assert!(close(rects[0].width, 10.0 + 70.0 / 3.0), "{rects:?}");
        assert!(close(rects[1].width, 10.0));
        assert!(close(rects[2].width, 10.0 + 140.0 / 3.0));
        assert!(close(rects[2].x + rects[2].width, 100.0));
    }

    #[test]
    fn a_child_at_its_max_freezes_and_the_rest_take_the_space() {
        let kids = [
            kid(10.0, 10.0, json!({"grow": 1, "max": 20})),
            kid(10.0, 10.0, json!({"grow": 1})),
        ];
        let rects = Flex::default().arrange(Size::new(100.0, 10.0), &kids, 0.0);
        assert!(close(rects[0].width, 20.0), "{rects:?}");
        assert!(close(rects[1].width, 80.0), "{rects:?}");
    }

    #[test]
    fn a_shortfall_is_taken_back_by_shrink_weighted_by_basis() {
        let kids = [kid(100.0, 10.0, json!({})), kid(50.0, 10.0, json!({}))];
        // 150 into 120: 30 short, taken 2:1 because the bases are 2:1.
        let rects = Flex::default().arrange(Size::new(120.0, 10.0), &kids, 0.0);
        assert!(close(rects[0].width, 80.0), "{rects:?}");
        assert!(close(rects[1].width, 40.0), "{rects:?}");
    }

    #[test]
    fn shrink_zero_holds_its_size() {
        let kids = [
            kid(100.0, 10.0, json!({"shrink": 0})),
            kid(50.0, 10.0, json!({})),
        ];
        let rects = Flex::default().arrange(Size::new(120.0, 10.0), &kids, 0.0);
        assert!(close(rects[0].width, 100.0), "{rects:?}");
        assert!(close(rects[1].width, 20.0), "{rects:?}");
    }

    #[test]
    fn a_child_at_its_min_freezes_and_the_rest_shrink_more() {
        let kids = [
            kid(100.0, 10.0, json!({"min": 90})),
            kid(100.0, 10.0, json!({})),
        ];
        let rects = Flex::default().arrange(Size::new(150.0, 10.0), &kids, 0.0);
        assert!(close(rects[0].width, 90.0), "{rects:?}");
        assert!(close(rects[1].width, 60.0), "{rects:?}");
    }

    #[test]
    fn mins_that_cannot_fit_overflow_rather_than_break() {
        let kids = [
            kid(100.0, 10.0, json!({"min": 80})),
            kid(100.0, 10.0, json!({"min": 80})),
        ];
        let rects = Flex::default().arrange(Size::new(100.0, 10.0), &kids, 0.0);
        assert!(
            close(rects[0].width, 80.0) && close(rects[1].width, 80.0),
            "{rects:?}"
        );
        assert!(close(rects[1].x, 80.0));
    }

    #[test]
    fn basis_overrides_the_preferred_size() {
        let kids = [kid(10.0, 10.0, json!({"basis": 40}))];
        let rects = Flex::default().arrange(Size::new(100.0, 10.0), &kids, 0.0);
        assert!(close(rects[0].width, 40.0));
    }

    #[test]
    fn justify_places_leftover_space() {
        let kids = || [kid(20.0, 10.0, json!({})), kid(20.0, 10.0, json!({}))];
        let at = |justify: &str| {
            flex(json!({"justify": justify}))
                .arrange(Size::new(100.0, 10.0), &kids(), 10.0)
                .iter()
                .map(|r| r.x)
                .collect::<Vec<_>>()
        };
        let check = |justify: &str, want: [f32; 2]| {
            let got = at(justify);
            assert!(
                close(got[0], want[0]) && close(got[1], want[1]),
                "{justify}: {got:?}"
            );
        };
        check("start", [0.0, 30.0]);
        check("end", [50.0, 80.0]);
        check("center", [25.0, 55.0]);
        check("space-between", [0.0, 80.0]);
        // 50 left over: a unit of 25 between, 12.5 at each edge.
        check("space-around", [12.5, 67.5]);
    }

    #[test]
    fn align_places_children_on_the_cross_axis() {
        let kids = [kid(10.0, 10.0, json!({}))];
        let y = |align: &str| {
            let r = flex(json!({"align": align})).arrange(Size::new(50.0, 40.0), &kids, 0.0)[0];
            (r.y, r.height)
        };
        assert_eq!(y("stretch"), (0.0, 40.0));
        assert_eq!(y("start"), (0.0, 10.0));
        assert_eq!(y("center"), (15.0, 10.0));
        assert_eq!(y("end"), (30.0, 10.0));
    }

    #[test]
    fn column_runs_down() {
        let kids = [
            kid(10.0, 20.0, json!({})),
            kid(30.0, 20.0, json!({"grow": 1})),
        ];
        let rects =
            flex(json!({"direction": "column"})).arrange(Size::new(50.0, 100.0), &kids, 10.0);
        assert_rects(&rects, &[(0.0, 0.0, 50.0, 20.0), (0.0, 30.0, 50.0, 70.0)]);
    }

    #[test]
    fn natural_size_is_the_bases_plus_gaps() {
        let kids = [
            kid(30.0, 10.0, json!({})),
            kid(50.0, 25.0, json!({"basis": 10})),
        ];
        assert_eq!(
            Flex::default().natural_size(&kids, 4.0),
            Size::new(44.0, 25.0)
        );
        assert_eq!(
            flex(json!({"direction": "column"})).natural_size(&kids, 4.0),
            // In a column the basis is a height: 10 + 10 + one gap.
            Size::new(50.0, 24.0)
        );
    }

    #[test]
    fn nothing_to_arrange() {
        assert!(
            Flex::default()
                .arrange(Size::new(10.0, 10.0), &[], 5.0)
                .is_empty()
        );
        assert_eq!(Flex::default().natural_size(&[], 5.0), Size::ZERO);
    }

    #[test]
    fn one_child_with_space_between_sits_at_the_start() {
        let kids = [kid(20.0, 10.0, json!({}))];
        let r =
            flex(json!({"justify": "space-between"})).arrange(Size::new(100.0, 10.0), &kids, 0.0);
        assert!(close(r[0].x, 0.0), "{r:?}");
    }

    #[test]
    fn bad_parameters_are_errors() {
        for bad in [
            json!({"direction": "diagonal"}),
            json!({"justify": 3}),
            json!({"wrap": true}),
        ] {
            assert!(
                Flex::from_params(bad.as_object().unwrap()).is_err(),
                "{bad}"
            );
        }
        for bad in [
            json!({"grow": -1}),
            json!({"gorw": 1}),
            json!({"basis": "auto"}),
        ] {
            assert!(check_child(bad.as_object().unwrap()).is_err(), "{bad}");
        }
    }

    #[test]
    fn registered() {
        assert!(durable_ice_layout::build("flex", &Params::new()).is_ok());
    }
}
