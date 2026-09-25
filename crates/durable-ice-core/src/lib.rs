//! The headless core of durable-ice.
//!
//! A durable-ice component is split in two:
//!
//! - a **headless** crate (`durable-ice-component-NAME`) with a model the
//!   app owns: its value, what it may do, and how it reacts to what the
//!   user does. No toolkit, no drawing.
//! - an **adapter** crate (`durable-ice-component-NAME-adapter-iced`) that
//!   draws the model with a toolkit and reports what the user did.
//!
//! The two meet at the [`Component`] trait. The adapter never changes the
//! model. It turns toolkit events into the component's
//! [`Component::Intent`] and hands that to the app as a message; the app
//! calls [`Component::apply`] in its update function and learns from the
//! returned [`Component::Change`] whether anything it cares about
//! happened. That is the same message-passing shape iced uses everywhere,
//! and the reason models stay testable without a window.
//!
//! This crate also holds what several components share: a
//! toolkit-neutral [`Key`], and the roving-index keyboard [`nav`] that
//! tabs, radio groups and selects use.
//!
//! # Examples
//!
//! ```
//! use durable_ice_core::Component;
//!
//! /// A counter that can be bumped, as small as a component gets.
//! #[derive(Default)]
//! struct Counter { count: u32 }
//!
//! enum Intent { Bump }
//!
//! impl Component for Counter {
//!     const NAME: &'static str = "counter";
//!     type Intent = Intent;
//!     type Change = u32;
//!
//!     fn apply(&mut self, intent: Intent) -> Option<u32> {
//!         match intent {
//!             Intent::Bump => {
//!                 self.count += 1;
//!                 Some(self.count)
//!             }
//!         }
//!     }
//! }
//!
//! let mut c = Counter::default();
//! assert_eq!(c.apply(Intent::Bump), Some(1));
//! ```

#![forbid(unsafe_code)]

mod key;
pub mod nav;

pub use crate::key::Key;
pub use crate::nav::{Ends, Move, Orientation};

/// The contract between a headless component and its adapters.
pub trait Component {
    /// The name the component is styled under: `button` reads the
    /// stylesheet's `button` and `button/VARIANT` rules.
    const NAME: &'static str;

    /// Something the user did, in the component's own terms: "toggle",
    /// "select the third tab". Adapters produce these; they never carry
    /// toolkit types.
    type Intent;

    /// Something that happened to the model that the app may want to act
    /// on: "now checked", "tab 2 selected".
    type Change;

    /// Applies an intent to the model.
    ///
    /// Returns `None` when the intent changed nothing: pressing a disabled
    /// button, selecting the tab that is already selected. The model is
    /// the only judge of that, so apps can forward every intent without
    /// checking first.
    fn apply(&mut self, intent: Self::Intent) -> Option<Self::Change>;
}
