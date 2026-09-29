//! Shared plumbing for durable-ice's iced adapters.
//!
//! Each component's iced adapter lives in its own crate,
//! `durable-ice-component-NAME-adapter-iced`. What they all need lives
//! here: the [`Sheet`] handle widgets resolve against, conversions from
//! stylesheet values to iced types, and the mapping from iced key events
//! to [`durable_ice_core::Key`].
//!
//! # How declarations map onto iced
//!
//! | Declaration          | iced                                           |
//! | -------------------- | ---------------------------------------------- |
//! | background           | the widget style's background                  |
//! | text color           | its text color                                 |
//! | border color, width  | its border                                     |
//! | radius               | its border radius, all corners                 |
//! | accent               | checkmark, toggle knob, radio dot, selection   |
//! | placeholder          | placeholder text color                         |
//! | opacity              | multiplied into every color's alpha ([`fade`]) |
//! | padding, font size   | the widget itself, from the idle state only    |
//!
//! Padding and font size are layout, and iced lays a widget out before it
//! knows the widget's status, so a `hover:p-4` has nothing to change.
//! Adapters read them from the idle state and ignore state blocks that set
//! them. Anything a stylesheet leaves unset falls back to iced's built-in
//! look for that widget.

#![forbid(unsafe_code)]

mod convert;
mod key;
pub mod layout;

use std::sync::Arc;

use durable_ice_style::{Declarations, State, Stylesheet};

pub use crate::convert::{background, border, color, container_style, fade, padding, text_color};
pub use crate::key::key;
pub use crate::layout::Arranged;

/// A shared, cheaply cloned handle to a stylesheet.
///
/// Widgets resolve against it during `view`; the app keeps one and swaps
/// it wholesale to change theme.
#[derive(Debug, Clone, Default)]
pub struct Sheet(Arc<Stylesheet>);

impl Sheet {
    /// Wraps a stylesheet.
    pub fn new(stylesheet: Stylesheet) -> Self {
        Self(Arc::new(stylesheet))
    }

    /// The stylesheet itself.
    pub fn stylesheet(&self) -> &Stylesheet {
        &self.0
    }

    /// Resolves `component`, in `variant` if given, in all of `states`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_iced::Sheet;
    /// use durable_ice_style::{State, Stylesheet};
    /// let sheet = Sheet::new(Stylesheet::from_trongo(r#"{:tab {:uno [(selected :bg-white)]}}"#)?);
    /// assert!(sheet.resolve("tab", None, &[State::Checked]).background.is_some());
    /// # Ok::<(), durable_ice_style::StyleError>(())
    /// ```
    pub fn resolve(
        &self,
        component: &str,
        variant: Option<&str>,
        states: &[State],
    ) -> Declarations {
        self.0.resolve_states(component, variant, states)
    }
}

impl From<Stylesheet> for Sheet {
    fn from(stylesheet: Stylesheet) -> Self {
        Self::new(stylesheet)
    }
}
