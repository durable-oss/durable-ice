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
//! - `layout-split` (default): the `split-x` and `split-y` layouts.
//! - `layout-flex` (default): the Cassowary-solved `flex` layout.
//!
//! # Layouts
//!
//! Containers place their children with layouts named in the stylesheet
//! (`:layout "split-x"`). Layouts register themselves by name at link
//! time, so a layout exists only if its crate is linked: turning off a
//! `layout-*` feature makes stylesheets that name that layout fail to
//! load, with an error listing what is available. Third-party layouts
//! register the same way; see [`layout`].

#![forbid(unsafe_code)]

pub use durable_ice_core::{Component, Key, Move, Orientation, nav};

/// Stylesheets: tokens, declarations, resolution, Trongoscript loading.
pub mod style {
    pub use durable_ice_style::*;
}

/// Layout algorithms for containers: the trait, the registry, and the
/// built-in layouts.
pub mod layout {
    pub use durable_ice_layout::*;

    /// `split-x` and `split-y`.
    #[cfg(feature = "layout-split")]
    pub mod split {
        pub use durable_ice_layout_split::*;
    }

    /// `flex`, solved with Cassowary.
    #[cfg(feature = "layout-flex")]
    pub mod flex {
        pub use durable_ice_layout_flex::*;
    }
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

/// The slider: [`durable_ice_component_slider`], and its iced adapter under `iced`.
pub mod slider {
    pub use durable_ice_component_slider::*;

    /// Draws the slider with iced.
    #[cfg(feature = "iced")]
    pub mod iced {
        pub use durable_ice_component_slider_adapter_iced::*;
    }
}

/// The split pane: [`durable_ice_component_split_pane`], and its iced adapter under `iced`.
pub mod split_pane {
    pub use durable_ice_component_split_pane::*;

    /// Draws the split pane with iced.
    #[cfg(feature = "iced")]
    pub mod iced {
        pub use durable_ice_component_split_pane_adapter_iced::*;
    }
}

/// The menu button: [`durable_ice_component_menu`], and its iced adapter under `iced`.
pub mod menu {
    pub use durable_ice_component_menu::*;

    /// Draws the menu button with iced.
    #[cfg(feature = "iced")]
    pub mod iced {
        pub use durable_ice_component_menu_adapter_iced::*;
    }
}

/// The docking workspace: [`durable_ice_component_dock`], and its iced adapter under `iced`.
pub mod dock {
    pub use durable_ice_component_dock::*;

    /// Draws the dock with iced.
    #[cfg(feature = "iced")]
    pub mod iced {
        pub use durable_ice_component_dock_adapter_iced::*;
    }
}

/// The board: [`durable_ice_component_board`]. Its iced adapter is still
/// to come.
pub mod board {
    pub use durable_ice_component_board::*;
}

/// The outliner: [`durable_ice_component_outline`]. Its iced adapter is
/// still to come.
pub mod outline {
    pub use durable_ice_component_outline::*;
}
