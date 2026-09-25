# Changelog

All notable changes to this project are recorded here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the crates
follow [Semantic Versioning](https://semver.org/). Every crate in the
workspace shares one version.

## [Unreleased]

### Added

- Slider (`durable-ice-component-slider` and its iced adapter): a
  number picked from a range in steps, with WAI-ARIA keyboard intents.
- `durable_ice_core::Ends`, which says whether keyboard movement wraps
  round the ends of a list (`Ends::Wrap`) or stops at them
  (`Ends::Stop`).
- `#[must_use]` on builder methods and pure queries, so a dropped
  `Button::new("Save").disabled(true)` is a warning, not a silent no-op.
- Doc examples on every builder method of the headless components.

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
