//! Stylesheets for durable-ice.
//!
//! A stylesheet says how each component looks, per variant and per
//! interaction state, without naming a toolkit. It is written in two
//! vocabularies that mix freely:
//!
//! - **Tokens**, a subset of UnoCSS: `px-3 rounded-md bg-neutral-800
//!   hover:bg-neutral-700`. See [`token`] for the list.
//! - **Direct declarations**, for anything the tokens do not say well:
//!   `:radius 5.5`, `:background "#1e1e2e"`. See [`Declarations::set`].
//!
//! Stylesheets are usually written in Trongoscript (see [`trongo`]), but
//! the loader reads any [`serde_json::Value`] of the right shape, so JSON,
//! YAML or a value built in code all work.
//!
//! Resolving a stylesheet gives a [`Declarations`]: plain data an adapter
//! turns into its toolkit's style types. This crate does not depend on
//! any toolkit.
//!
//! # Examples
//!
//! ```
//! use durable_ice_style::{Color, State, Stylesheet};
//! use serde_json::json;
//!
//! let sheet = Stylesheet::from_value(&json!({
//!     "button": {
//!         "uno": "px-3 py-1 rounded bg-neutral-800 hover:bg-neutral-700",
//!         "border-width": 1.5,
//!     },
//!     "button/danger": {"uno": "bg-red-600"},
//! }))?;
//!
//! let hovered = sheet.resolve("button", None, State::Hovered);
//! assert_eq!(hovered.background, Some(Color::parse("neutral-700")?));
//! assert_eq!(hovered.border_width, Some(1.5));
//! # Ok::<(), durable_ice_style::StyleError>(())
//! ```
//!
//! # Feature flags
//!
//! - `trongo` (default): [`Stylesheet::from_trongo`] and
//!   [`Stylesheet::from_trongo_file`].

#![forbid(unsafe_code)]

mod color;
mod decl;
mod error;
mod palette;
mod sheet;
pub mod token;
#[cfg(feature = "trongo")]
pub mod trongo;

pub use crate::color::Color;
pub use crate::decl::{Declarations, Sides};
pub use crate::error::{Result, StyleError};
pub use crate::sheet::{Rule, State, Stylesheet};
