//! Headless UI components for Rust.
//!
//! Each component is a headless model (its value and its rules) plus an
//! adapter that draws it with a toolkit. Components are styled with
//! stylesheets that mix UnoCSS-style tokens with direct declarations,
//! usually written in Trongoscript; see [`style`].
//!
//! This crate gathers the component crates into one dependency. Each
//! component is a module holding its headless model, with its iced
//! adapter in a nested `iced` module behind the `iced` feature:
//!
//! ```toml
//! durable-ice = { version = "0.1", features = ["iced"] }
//! ```
//!
//! ```ignore
//! use durable_ice::button::iced::button;
//! use durable_ice::iced::Sheet;
//! ```
//!
//! The component crates can also be depended on one by one:
//! `durable-ice-component-tabs` and `durable-ice-component-tabs-adapter-iced`.
//!
//! # Feature flags
//!
//! - `iced`: every component's iced adapter, and [`iced`] (the shared
//!   plumbing: `Sheet`, conversions, key mapping).
//! - `gpu`: `iced` with the wgpu renderer.

#![forbid(unsafe_code)]

pub use durable_ice_core::{Component, Key, Move, Orientation, nav};

/// Stylesheets: tokens, declarations, resolution, Trongoscript loading.
pub mod style {
    pub use durable_ice_style::*;
}

/// Shared plumbing for the iced adapters.
#[cfg(feature = "iced")]
pub mod iced {
    pub use durable_ice_iced::*;
}

/// The button: [`durable_ice_component_button`], and its iced adapter under `iced`.
pub mod button {
    pub use durable_ice_component_button::*;

    /// Draws the button with iced.
    #[cfg(feature = "iced")]
    pub mod iced {
        pub use durable_ice_component_button_adapter_iced::*;
    }
}

/// The container: [`durable_ice_component_container`], and its iced adapter under `iced`.
pub mod container {
    pub use durable_ice_component_container::*;

    /// Draws the container with iced.
    #[cfg(feature = "iced")]
    pub mod iced {
        pub use durable_ice_component_container_adapter_iced::*;
    }
}

/// The checkbox: [`durable_ice_component_checkbox`], and its iced adapter under `iced`.
pub mod checkbox {
    pub use durable_ice_component_checkbox::*;

    /// Draws the checkbox with iced.
    #[cfg(feature = "iced")]
    pub mod iced {
        pub use durable_ice_component_checkbox_adapter_iced::*;
    }
}

/// The toggle: [`durable_ice_component_toggle`], and its iced adapter under `iced`.
pub mod toggle {
    pub use durable_ice_component_toggle::*;

    /// Draws the toggle with iced.
    #[cfg(feature = "iced")]
    pub mod iced {
        pub use durable_ice_component_toggle_adapter_iced::*;
    }
}

/// The text input: [`durable_ice_component_text_input`], and its iced adapter under `iced`.
pub mod text_input {
    pub use durable_ice_component_text_input::*;

    /// Draws the text input with iced.
    #[cfg(feature = "iced")]
    pub mod iced {
        pub use durable_ice_component_text_input_adapter_iced::*;
    }
}

/// The tabs: [`durable_ice_component_tabs`], and its iced adapter under `iced`.
pub mod tabs {
    pub use durable_ice_component_tabs::*;

    /// Draws the tabs with iced.
    #[cfg(feature = "iced")]
    pub mod iced {
        pub use durable_ice_component_tabs_adapter_iced::*;
    }
}

/// The radio group: [`durable_ice_component_radio_group`], and its iced adapter under `iced`.
pub mod radio_group {
    pub use durable_ice_component_radio_group::*;

    /// Draws the radio group with iced.
    #[cfg(feature = "iced")]
    pub mod iced {
        pub use durable_ice_component_radio_group_adapter_iced::*;
    }
}

/// The select: [`durable_ice_component_select`], and its iced adapter under `iced`.
pub mod select {
    pub use durable_ice_component_select::*;

    /// Draws the select with iced.
    #[cfg(feature = "iced")]
    pub mod iced {
        pub use durable_ice_component_select_adapter_iced::*;
    }
}
