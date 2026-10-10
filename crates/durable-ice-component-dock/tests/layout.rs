//! Laying the dock out, and finding drop targets in the layout.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use durable_ice_component_dock::{Dock, EDGE_ZONE, GRIP, Intent, Rect, Side, Target, Tree};
use durable_ice_core::{Component, Orientation};

const AREA: Rect = Rect::new(0.0, 0.0, 1000.0, 600.0);

fn workspace() -> Dock {
    Dock::new(Tree::split(
        Orientation::Horizontal,
        0.25,
        Tree::group(["files"]),
        Tree::split(
            Orientation::Vertical,
            0.7,
            Tree::group(["editor"]),
            Tree::group(["terminal"]),
        ),
    ))
    .divider(0.0)
}

#[test]
fn nested_splits_fill_the_area_without_gaps() {
    let dock = workspace().divider(4.0);
    let layout = dock.layout(AREA);
    let total: f32 = layout
        .groups
        .iter()
        .map(|(_, r)| r.width * r.height)
        .sum::<f32>()
        + layout
            .dividers
            .iter()
            .map(|d| d.rect.width * d.rect.height)
            .sum::<f32>();
    assert!((total - AREA.width * AREA.height).abs() < 1.0, "{total}");
    assert_eq!(layout.dividers.len(), 2);
}

#[test]
fn minimums_hold_while_there_is_room() {
    let dock = Dock::new(Tree::split(
        Orientation::Horizontal,
        0.01,
        Tree::group(["a"]),
        Tree::group(["b"]),
    ))
    .min_pane(120.0)
    .divider(0.0);
    let layout = dock.layout(AREA);
    assert_eq!(layout.groups[0].1.width, 120.0);
}

#[test]
fn floating_panels_stay_grabbable() {
    let dock = workspace()
        .with_floating(["lost"], Rect::new(5000.0, -300.0, 200.0, 100.0))
        .with_floating(["left"], Rect::new(-1000.0, 5000.0, 200.0, 100.0));
    let layout = dock.layout(AREA);
    let lost = layout.floating[0].1;
    assert_eq!((lost.x, lost.y), (AREA.right() - GRIP, 0.0));
    let left = layout.floating[1].1;
    assert_eq!((left.right(), left.y), (GRIP, AREA.bottom() - GRIP));
}

#[test]
fn targets_follow_the_pointer() {
    let mut dock = workspace();
    let layout = dock.layout(AREA);
    assert_eq!(dock.target_at(&layout, 500.0, 200.0), None, "no drag");

    dock.apply(Intent::BeginDrag("terminal".into()));
    let editor = dock.find(&"editor".into()).unwrap().group;
    let files = dock.find(&"files".into()).unwrap().group;
    let r = layout.rect(editor).unwrap();
    let mid = (r.x + r.width / 2.0, r.y + r.height / 2.0);

    let at = |x, y| dock.target_at(&layout, x, y);
    assert_eq!(
        at(mid.0, mid.1),
        Some(Target::Group {
            group: editor,
            side: Side::Center
        })
    );
    assert_eq!(
        at(r.x + 30.0, mid.1),
        Some(Target::Group {
            group: editor,
            side: Side::Left
        })
    );
    assert_eq!(
        at(mid.0, r.y + 30.0),
        Some(Target::Group {
            group: editor,
            side: Side::Top
        })
    );
    assert_eq!(
        at(100.0, 300.0),
        Some(Target::Group {
            group: files,
            side: Side::Center
        })
    );
    assert_eq!(at(EDGE_ZONE / 2.0, 300.0), Some(Target::Edge(Side::Left)));
    assert_eq!(
        at(500.0, AREA.bottom() - 1.0),
        Some(Target::Edge(Side::Bottom))
    );
    assert_eq!(at(-5.0, 300.0), None, "outside");

    // Its own lone group is no target.
    let terminal = dock.find(&"terminal".into()).unwrap().group;
    let t = layout.rect(terminal).unwrap();
    assert_eq!(at(t.x + t.width / 2.0, t.y + t.height / 2.0), None);
}

#[test]
fn floating_panels_cover_what_is_beneath() {
    let mut dock =
        workspace().with_floating(["notes", "log"], Rect::new(400.0, 100.0, 300.0, 200.0));
    let layout = dock.layout(AREA);
    let notes = dock.find(&"notes".into()).unwrap().group;

    dock.apply(Intent::BeginDrag("files".into()));
    assert_eq!(
        dock.target_at(&layout, 410.0, 110.0),
        Some(Target::Group {
            group: notes,
            side: Side::Center
        })
    );
    dock.apply(Intent::CancelDrag);

    // Dragging a tab of that panel: over the panel is no target at all,
    // not the docked group beneath it.
    dock.apply(Intent::BeginDrag("log".into()));
    assert_eq!(dock.target_at(&layout, 410.0, 110.0), None);
}

#[test]
fn previews_show_where_a_drop_lands() {
    let dock = workspace();
    let layout = dock.layout(AREA);
    let editor = dock.find(&"editor".into()).unwrap().group;
    let r = layout.rect(editor).unwrap();
    assert_eq!(
        dock.drop_preview(
            &layout,
            Target::Group {
                group: editor,
                side: Side::Bottom
            }
        ),
        Some(Rect::new(
            r.x,
            r.y + r.height / 2.0,
            r.width,
            r.height / 2.0
        ))
    );
    assert_eq!(
        dock.drop_preview(&layout, Target::Edge(Side::Right)),
        Some(Rect::new(750.0, 0.0, 250.0, 600.0))
    );
}

#[test]
fn a_whole_drag_from_pointer_to_drop() {
    let mut dock = workspace();
    let layout = dock.layout(AREA);
    dock.apply(Intent::BeginDrag("terminal".into()));
    let target = dock.target_at(&layout, 5.0, 300.0);
    dock.apply(Intent::DragOver(target));
    dock.apply(Intent::Drop {
        float_at: Rect::default(),
    });
    let layout = dock.layout(AREA);
    let terminal = dock.find(&"terminal".into()).unwrap().group;
    assert_eq!(
        layout.rect(terminal).unwrap(),
        Rect::new(0.0, 0.0, 250.0, 600.0)
    );
}
