# Changelog

All notable changes to this project are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crates
follow [Semantic Versioning](https://semver.org/). Every crate in the
workspace shares one version.

## [Unreleased]

### Added

- Board (`durable-ice-component-board`): columns of keyed items moved
  between and within columns. A column may name the columns its items
  can move to, and reordering within a column is opt-in; refused drops
  are refused while the drag is still in the air. The pointer drags with
  `BeginDrag`, then `DragOver` (a slot) or `DragOverGap` (a gap between
  items as drawn, which the model turns into a slot), then `Drop`; the
  keyboard moves focus with the arrows, picks an item up with Space,
  moves it with the arrows and drops it with Space or Enter (Escape puts
  it back). A drop moves the item in the model and reports `Moved`;
  `set_columns` replaces the columns while keeping focus and a drag on
  the same items, and `accepts_drag` says which columns to draw as live
  targets. Styled under `board`, `board-column` and `board-item`. No
  iced adapter yet.
- Outline (`durable-ice-component-outline`): an editable tree of text
  nodes with optional checkboxes. Intents indent, outdent, move up,
  down or anywhere (by drag too), split at the caret, merge into the row
  above, insert, delete, check and collapse; every content edit reports
  `Edited` so an app knows when to save. A drag targets a `Place`, or a
  `Zone` of a row (`DragOverRow`, resolved by `place_at`); rows carry
  their parent and index. Depth is capped for the whole moved subtree,
  new ids are generated from a prefix, carets count `char`s, and arrow
  keys follow the WAI-ARIA tree view. Styled under `outline` and
  `outline-row`. No iced adapter yet.
- Dock (`durable-ice-component-dock`): a docking workspace model. Panes
  sit as tabs in groups; docked groups fill the area as a tree of
  splits, each a `SplitPane`; floating groups sit over it as panels in
  z-order. Intents dock a pane into or beside a group or against an
  edge of the area, float it, move, resize and raise panels, reorder
  and cycle tabs, and drag a tab with drop targets and previews
  computed by the model. Moves that would change nothing are refused,
  and emptied groups and one-sided splits are tidied away. The model
  also runs the pointer gestures (`PressTab`, `GrabPanel`,
  `GrabDivider`, then `PointerMoved` and `PointerReleased` carrying the
  area): it tells a click from a drag, keeps a grabbed panel's offset,
  and turns positions into drop targets and divider moves, so adapters
  only report the pointer.
- Dock iced adapter (`durable-ice-component-dock-adapter-iced`): tab
  strips, splits, floating panels with move and resize grips, and the
  drop preview, built from iced's `stack`, `pin`, `button` and
  `mouse_area`, inside a wrapper that reports the pointer to the model.
  Styled under `dock`, `dock-tab`, `dock-group`, `dock-float`,
  `dock-target` and `split-pane`.
- Menu button (`durable-ice-component-menu` and its iced adapter): a
  trigger that opens a list of commands, following the WAI-ARIA menu
  button pattern, with disabled items, separators, a highlight that
  wraps and is shared by pointer and keyboard, and a list that flips
  above or aligns right to stay in the window. Styled under `menu`,
  `menu-list`, `menu-item` and `menu-separator`.
- Slider (`durable-ice-component-slider` and its iced adapter): a
  number picked from a range in steps, with WAI-ARIA keyboard intents.
- Split pane (`durable-ice-component-split-pane` and its iced adapter):
  two panes with a divider dragged to resize them, kept as a ratio so
  the split survives window resizes, with per-pane pixel minimums,
  Escape to cancel a drag, and WAI-ARIA window-splitter keys once the
  divider is clicked.
- `durable_ice_core::Ends`, which says whether keyboard movement wraps
  round the ends of a list (`Ends::Wrap`) or stops at them
  (`Ends::Stop`).
- `#[must_use]` on builder methods and pure queries, so a dropped
  `Button::new("Save").disabled(true)` is a warning, not a silent no-op.
- Doc examples on every builder method of the headless components.
- Button adapter: `on_intent`, which sends `Intent::Press` for an app
  that keeps the `Button` model, as every other adapter does.
- `durable_ice_iced::text_color` and `durable_ice_iced::container_style`,
  shared by the adapters that each had their own copy.

### Internal

- Adapters look up a widget's resolved style by an exhaustive `match`
  on iced's status instead of searching a table and falling back to the
  idle style. A status a future iced adds is now a compile error rather
  than a widget silently drawn idle.

### Changed

- `nav::step` takes an `Ends` in place of a `wrap: bool`.
- `Tabs` and `RadioGroup`: the `wrap: bool` field and `wrap(bool)`
  builder are now `ends: Ends` and `ends(Ends)`. Replace `.wrap(false)`
  with `.ends(Ends::Stop)`.
- `Move::from_key` no longer maps Page Up and Page Down. Tabs and radio
  groups ignore them, as their docs always said; an open select still
  jumps to its first and last option.
- Select: Up while closed opens the list at the first option, the same
  as `Intent::Move(Move::Prev)` does. Down still opens it at the choice.

### Fixed

- Button adapter: whether a press counts is now decided by
  `Button::apply`, not by the adapter reading `disabled` itself, so the
  rule lives in the button crate alone as its docs promise.

- Select: a select disabled while its list was open could never close
  it. `Intent::Close`, and Escape, are now accepted while disabled.
- Select: from a highlight past the end of the list, Next jumped to the
  first option. It now goes nowhere, and Prev to the last option.
- `nav::step` overflowed on a current index of `usize::MAX`.
- Radio group adapter: a disabled option under the pointer picked up
  the `hover` styles.
- Radio group adapter: with no `on_intent`, the chosen option was drawn
  like the rest. It is now drawn `checked` as well.

## 0.1.0

Initial development release: headless button, container, checkbox,
toggle, text input, tabs, radio group and select, each with an iced
adapter, and Trongoscript stylesheets.
