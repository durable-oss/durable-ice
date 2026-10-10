//! The example stylesheet is part of the documentation, so it has to keep
//! evaluating as the language and the token set change.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use durable_ice::style::{Color, State, Stylesheet};

#[test]
fn the_gallery_stylesheet_loads_and_resolves() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/examples/gallery.trongo");
    let sheet = Stylesheet::from_trongo_file(path).unwrap();

    // Colors come through `include` and `defn`.
    let idle = sheet.resolve("button", None, State::Idle);
    assert_eq!(idle.background, Some(Color::parse("stone-800").unwrap()));

    let danger = sheet.resolve("button", Some("danger"), State::Hovered);
    assert_eq!(danger.background, Some(Color::parse("red-500").unwrap()));
    assert_eq!(danger.border_width, Some(1.5));

    let pressed = sheet.resolve("button", None, State::Pressed);
    assert_eq!(pressed.text_color, Some(Color::parse("amber-400").unwrap()));
    assert_eq!(pressed.background, Some(Color::parse("stone-700").unwrap()));

    let disabled = sheet.resolve("button", None, State::Disabled);
    assert_eq!(disabled.opacity, Some(0.4));

    // A dragged slider is pressed, over its hover block.
    let dragged = sheet.resolve_states("slider", None, &[State::Pressed]);
    assert_eq!(dragged.accent, Some(Color::parse("amber-500").unwrap()));
    assert_eq!(dragged.background, Some(Color::parse("stone-700").unwrap()));

    // A split pane's divider has its own colors while it is dragged.
    let dragged = sheet.resolve_states("split-pane", None, &[State::Hovered, State::Pressed]);
    assert_eq!(dragged.background, Some(Color::parse("amber-500").unwrap()));

    // A highlighted menu item is its `hover` block.
    let item = sheet.resolve("menu-item", None, State::Hovered);
    assert_eq!(item.background, Some(Color::parse("amber-400").unwrap()));
    assert_eq!(item.padding.top, Some(6.0));

    // Layouts resolve through the registry.
    let flex = sheet.resolve("container", Some("flex-grow"), State::Idle);
    let spec = flex.layout.unwrap();
    assert_eq!(spec.name, "flex");
    assert_eq!(spec.children.len(), 3);
    assert_eq!(flex.gap, Some(8.0));
}
