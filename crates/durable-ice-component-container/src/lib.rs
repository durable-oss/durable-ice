//! A headless container.
//!
//! A container has no state and nothing to do: it is a styled box around
//! other content. The crate exists so the container has a name to be
//! styled under, `container`, in the same place every other component
//! declares its own.
//!
//! Containers are drawn in the idle state only.
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_container::Container;
//! use durable_ice_core::Component;
//! assert_eq!(Container::NAME, "container");
//! ```

#![forbid(unsafe_code)]

use std::convert::Infallible;

use durable_ice_core::Component;

/// A container's model, which is nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Container;

impl Component for Container {
    const NAME: &'static str = "container";
    type Intent = Infallible;
    type Change = Infallible;

    fn apply(&mut self, intent: Infallible) -> Option<Infallible> {
        match intent {}
    }
}
