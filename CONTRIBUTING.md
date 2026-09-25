# Contributing

Thanks for helping. This file covers how to get set up, what a change
needs before it is merged, and how components are laid out.

## Setup

The development shell is [devenv](https://devenv.sh): it pins the Rust
toolchain and provides the libraries iced loads at runtime.

```sh
direnv allow        # or: devenv shell
bin/check           # fmt, clippy, tests, docs: what CI runs
```

Without devenv, a recent Rust toolchain works for everything except
running the examples, which also need Wayland or X11 libraries and
fontconfig on `LD_LIBRARY_PATH`.

## Before you open a pull request

- `bin/check` passes.
- New public items have `///` docs, and public functions have an
  `# Examples` section whose code runs as a doctest.
- Bug fixes come with a test that fails without the fix.
- `CHANGELOG.md` has a line under **Unreleased** for anything a user of
  the crates would notice.
- One focused change per pull request.

## Adding a component

A component is two crates. Copy an existing pair (toggle is the
smallest with keyboard handling) and keep the split:

- `durable-ice-component-NAME` holds the model: its value, its rules,
  and what each key means. It depends on `durable-ice-core` and nothing
  that draws.
- `durable-ice-component-NAME-adapter-iced` draws the model and turns
  iced events into the model's `Intent`. It never changes the model.

Rules that decide what an intent does (a disabled control refuses it,
an intent that changes nothing reports nothing) live in the model's
`Component::apply`, so they are tested without a window and shared by
every adapter.

## Style

- `cargo fmt` for formatting; clippy warnings are errors.
- No `unwrap()` or `expect()` outside tests.
- No boolean parameters that switch behavior: give the choice a name
  with an enum (see `durable_ice_core::Ends`).

## Licensing

By contributing, you agree that your work is dual-licensed under the MIT
and Apache-2.0 licenses, as the rest of the project is. Sign off your
commits (`git commit -s`) to certify the
[Developer Certificate of Origin](https://developercertificate.org/).
