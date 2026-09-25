//! Pluggable layout algorithms for durable-ice containers.
//!
//! A layout decides where a container's children go. It is headless: it
//! sees sizes, not widgets, so the same algorithm serves every toolkit
//! adapter and can be tested with plain numbers.
//!
//! # The contract
//!
//! An adapter lays a container out in three steps:
//!
//! 1. It measures each child's preferred size and hands the layout a
//!    [`Child`] per child: that size, plus the child's own parameters
//!    (a flex item's `grow`, say).
//! 2. It asks [`Layout::natural_size`] how big the layout would like to
//!    be, and settles the container's actual size against its own limits
//!    and sizing rules (fill the parent, shrink to fit).
//! 3. It calls [`Layout::arrange`] with that size and places each child
//!    in the [`Rect`] it gets back.
//!
//! Sizes are the content box: the container's padding is already taken
//! off before a layout sees them, so layouts never deal with it. The gap
//! between children comes from the stylesheet (`gap-N`) and is passed in.
//!
//! # Plugins
//!
//! Layouts are registered by name with [`register_layout!`], from any
//! crate, through [`inventory`]; there is no central list to edit. A
//! stylesheet then names one:
//!
//! ```clojure
//! {:container/toolbar {:uno [:p-2 :gap-2] :layout "split-x"}
//!  :container/body    {:layout {:kind "flex" :direction "column"}}}
//! ```
//!
//! [`build`] finds a registered layout and constructs it from its
//! parameters; [`names`] lists what is registered.
//!
//! # Examples
//!
//! A layout that stacks every child in the top-left corner:
//!
//! ```
//! use durable_ice_layout::{Child, Layout, LayoutError, Params, Rect, Size, build, register_layout};
//!
//! #[derive(Debug)]
//! struct Pile;
//!
//! impl Layout for Pile {
//!     fn natural_size(&self, children: &[Child], _gap: f32) -> Size {
//!         children.iter().fold(Size::ZERO, |s, c| s.max(c.preferred))
//!     }
//!     fn arrange(&self, _size: Size, children: &[Child], _gap: f32) -> Vec<Rect> {
//!         children.iter().map(|c| Rect::new(0.0, 0.0, c.preferred.width, c.preferred.height)).collect()
//!     }
//! }
//!
//! fn pile(_params: &Params) -> Result<Box<dyn Layout>, LayoutError> {
//!     Ok(Box::new(Pile))
//! }
//!
//! register_layout!("pile", pile);
//!
//! let layout = build("pile", &Params::new())?;
//! let child = durable_ice_layout::Child::new(Size::new(10.0, 20.0));
//! assert_eq!(layout.natural_size(&[child.clone(), child], 0.0), Size::new(10.0, 20.0));
//! # Ok::<(), LayoutError>(())
//! ```

#![forbid(unsafe_code)]

mod geometry;
pub mod params;
mod spec;

use std::fmt::Debug;

use thiserror::Error;

pub use crate::geometry::{Rect, Size};
pub use crate::params::Params;
pub use crate::spec::LayoutSpec;

/// Re-exported so [`register_layout!`] expands without the calling crate
/// needing its own dependency on the registry.
#[doc(hidden)]
pub use inventory;

/// What a layout knows about one child.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Child {
    /// The size the child would take if nothing constrained it.
    pub preferred: Size,
    /// The child's own layout parameters: `grow`, `basis` and so on for a
    /// flex item. Layouts ignore keys they do not use.
    pub params: Params,
}

impl Child {
    /// A child with a preferred size and no parameters.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_layout::{Child, Size};
    /// let c = Child::new(Size::new(40.0, 20.0));
    /// assert!(c.params.is_empty());
    /// ```
    pub fn new(preferred: Size) -> Self {
        Self {
            preferred,
            params: Params::new(),
        }
    }

    /// The same child with parameters.
    pub fn with_params(mut self, params: Params) -> Self {
        self.params = params;
        self
    }
}

/// A layout algorithm.
///
/// Implementations are pure functions of their inputs: the same sizes
/// always produce the same rectangles. Adapters may call them several
/// times per frame.
pub trait Layout: Debug + Send + Sync {
    /// The size the layout would take for these children if the
    /// container shrank to fit them.
    fn natural_size(&self, children: &[Child], gap: f32) -> Size;

    /// One rectangle per child, in order, relative to the content box's
    /// top-left corner, for a content box of `size`.
    ///
    /// A layout may return rectangles that overflow `size` when the
    /// children cannot fit; clipping is the adapter's business.
    fn arrange(&self, size: Size, children: &[Child], gap: f32) -> Vec<Rect>;
}

/// Why a layout could not be built.
#[derive(Debug, Error, Clone, PartialEq)]
pub enum LayoutError {
    /// No layout is registered under this name.
    #[error("unknown layout `{name}` (registered: {known})")]
    Unknown {
        /// The name asked for.
        name: String,
        /// The registered names, comma-separated.
        known: String,
    },
    /// A parameter was missing, of the wrong type, or out of range.
    #[error("layout `{layout}`: invalid `{param}`: {reason}")]
    InvalidParam {
        /// The layout.
        layout: String,
        /// The parameter.
        param: String,
        /// What was wrong with it.
        reason: String,
    },
}

/// Builds a layout from its parameters.
pub type BuildFn = fn(&Params) -> Result<Box<dyn Layout>, LayoutError>;

/// Checks one child's parameters.
pub type CheckChildFn = fn(&Params) -> Result<(), LayoutError>;

/// A registered layout. Create these with [`register_layout!`].
pub struct LayoutFactory {
    /// The name stylesheets use.
    pub name: &'static str,
    /// The constructor.
    pub build: BuildFn,
    /// Validates a child's parameters, for layouts that read any. `None`
    /// means children take no parameters, and any given are an error.
    pub check_child: Option<CheckChildFn>,
}

inventory::collect!(LayoutFactory);

/// Registers a layout under a name.
///
/// The second argument is a [`BuildFn`]: it gets the layout's parameters
/// from the stylesheet and returns the layout, or an error naming the bad
/// parameter. An optional third, a [`CheckChildFn`], validates each
/// child's parameters; leave it out for layouts whose children take none. Registration happens at link time; a crate that registers
/// layouts must be linked into the final binary for them to exist, which
/// a plain `use some_layout_crate as _;` guarantees.
///
/// # Examples
///
/// See the [crate docs](crate).
#[macro_export]
macro_rules! register_layout {
    ($name:expr, $build:expr) => {
        $crate::inventory::submit! {
            $crate::LayoutFactory { name: $name, build: $build, check_child: None }
        }
    };
    ($name:expr, $build:expr, $check_child:expr) => {
        $crate::inventory::submit! {
            $crate::LayoutFactory { name: $name, build: $build, check_child: Some($check_child) }
        }
    };
}

/// Builds the layout registered as `name`.
///
/// If two crates register the same name, which one wins is unspecified;
/// don't.
///
/// # Errors
///
/// Returns [`LayoutError::Unknown`] if nothing is registered as `name`,
/// or whatever the layout's constructor returns for bad parameters.
///
/// # Examples
///
/// ```
/// let err = durable_ice_layout::build("no-such-layout", &Default::default()).unwrap_err();
/// assert!(err.to_string().contains("no-such-layout"));
/// ```
pub fn build(name: &str, params: &Params) -> Result<Box<dyn Layout>, LayoutError> {
    (factory(name)?.build)(params)
}

/// Checks one child's parameters against the layout registered as `name`.
///
/// # Errors
///
/// Returns [`LayoutError::Unknown`] if nothing is registered as `name`,
/// or [`LayoutError::InvalidParam`] if the parameters are wrong for it;
/// for a layout whose children take no parameters, any at all.
///
/// # Examples
///
/// ```
/// let err = durable_ice_layout::check_child("no-such-layout", &Default::default()).unwrap_err();
/// assert!(matches!(err, durable_ice_layout::LayoutError::Unknown { .. }));
/// ```
pub fn check_child(name: &str, params: &Params) -> Result<(), LayoutError> {
    match factory(name)?.check_child {
        Some(check) => check(params),
        None => params::only(params, name, &[]),
    }
}

fn factory(name: &str) -> Result<&'static LayoutFactory, LayoutError> {
    inventory::iter::<LayoutFactory>
        .into_iter()
        .find(|f| f.name == name)
        .ok_or_else(|| LayoutError::Unknown {
            name: name.to_owned(),
            known: names().join(", "),
        })
}

/// Every registered layout name, sorted.
///
/// # Examples
///
/// ```
/// // Nothing is registered in this doctest's binary.
/// assert!(durable_ice_layout::names().iter().all(|n| !n.is_empty()));
/// ```
pub fn names() -> Vec<&'static str> {
    let mut names: Vec<_> = inventory::iter::<LayoutFactory>
        .into_iter()
        .map(|f| f.name)
        .collect();
    names.sort_unstable();
    names.dedup();
    names
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct Fixed(f32);

    impl Layout for Fixed {
        fn natural_size(&self, _children: &[Child], _gap: f32) -> Size {
            Size::new(self.0, self.0)
        }
        fn arrange(&self, _size: Size, children: &[Child], _gap: f32) -> Vec<Rect> {
            vec![Rect::new(0.0, 0.0, self.0, self.0); children.len()]
        }
    }

    fn fixed(params: &Params) -> Result<Box<dyn Layout>, LayoutError> {
        let side = params::number(params, "fixed-test", "side")?.unwrap_or(1.0);
        Ok(Box::new(Fixed(side)))
    }

    register_layout!("fixed-test", fixed);

    #[test]
    fn registered_layouts_are_found_by_name() {
        assert!(names().contains(&"fixed-test"));
        let mut params = Params::new();
        params.insert("side".into(), 7.into());
        let layout = build("fixed-test", &params).unwrap();
        assert_eq!(layout.natural_size(&[], 0.0), Size::new(7.0, 7.0));
    }

    #[test]
    fn unknown_names_list_what_exists() {
        let err = build("nope", &Params::new()).unwrap_err().to_string();
        assert!(err.contains("nope") && err.contains("fixed-test"), "{err}");
    }

    #[test]
    fn children_of_a_layout_without_a_checker_take_no_parameters() {
        assert!(check_child("fixed-test", &Params::new()).is_ok());
        let mut p = Params::new();
        p.insert("grow".into(), 1.into());
        assert!(check_child("fixed-test", &p).is_err());
    }

    #[test]
    fn constructor_errors_come_through() {
        let mut params = Params::new();
        params.insert("side".into(), "big".into());
        let err = build("fixed-test", &params).unwrap_err();
        assert!(matches!(err, LayoutError::InvalidParam { .. }), "{err:?}");
    }
}
