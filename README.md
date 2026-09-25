# durable-ice

Headless UI components for Rust, styled with Trongoscript stylesheets that
mix UnoCSS-style (or Tailwind-style, if you prefer) tokens with direct declarations. 
The first adapter is for [iced](https://iced.rs).

```clojure
(def accent "amber-400")

{:button        {:uno [:px-4 :py-2 :rounded-md :bg-stone-800 :text-stone-100
                       (hover :bg-stone-700)
                       (disabled :op-40)]
                 :pressed {:uno (str "text-" accent)}}
 :button/danger {:uno "bg-red-600 hover:bg-red-500"
                 :border-width 1.5}}
```

```rust
use durable_ice::button::iced::button;
use durable_ice::iced::Sheet;
use durable_ice::style::Stylesheet;

let sheet: Sheet = Stylesheet::from_trongo_file("theme.trongo")?.into();
// in `view`:
button(&sheet, "Delete").variant("danger").on_press(Message::Delete)
```

## How a component is built

Every component is two crates:

- `durable-ice-component-NAME` — the **headless** model the app owns: its
  value, its rules, and its keyboard behavior. No toolkit.
- `durable-ice-component-NAME-adapter-iced` — draws the model with iced
  and reports what the user did.

They meet at `durable_ice_core::Component`. The adapter never changes the
model; it turns iced events into the component's `Intent`, the app sends
that through its own `update`, and `model.apply(intent)` returns a
`Change` when something happened. Models are testable without a window,
and a second toolkit adapter never touches the component crates.


## Stylesheets

A stylesheet is a map from selector to rule. Selectors are `component` or
`component/variant`. A rule holds:

- `:uno` — tokens: a space-separated string, or a list, nested to any
  depth, of strings, keywords (`:px-3`) and quoted symbols (`'(px-3 p-1)`).
  Tokens may carry one state prefix: `hover:`, `active:` (pressed),
  `focus:`, `disabled:`. In Trongoscript, write those with the state
  functions, `(hover :bg-red-500 :text-white)`, since `:` ends a symbol.
  Arbitrary values (`p-[10px]`) have to be strings.

- `:hover`, `:pressed`, `:focus`, `:checked` (alias `:selected`), `:disabled` — state blocks, each with its
  own `:uno` and declarations.
- Direct declarations: `:background`, `:color`, `:border-color`,
  `:border-width`, `:radius`, `:padding` (1, 2 or 4 values),
  `:padding-x`/`-y`/`-top`/`-right`/`-bottom`/`-left`, `:font-size`,
  `:opacity`.

Within a block, declarations beat tokens. A pressed widget also gets its
hover block. A variant rule is applied entirely after its component rule,
so a variant's background survives the component's hover color.

Unknown tokens and keys are errors, not silently ignored. The supported
token set is documented in `durable_ice_style::token`.

## Layouts

A container's children are placed by a layout named in the stylesheet.
Padding (`p-N`) and gap (`gap-N`) are ordinary tokens; the layout works in
what is left.

```clojure
{:container/toolbar {:uno [:p-2 :gap-2] :layout "split-x"}
 :container/body    {:uno [:gap-4]
                     :layout {:kind "flex" :direction "column" :justify "space-between"
                              :children [{} {:grow 1} {}]}}}
```

- `split-x`, `split-y`: equal cells, the full cross size each.
- `flex`: `direction` (`row`, `column`), `justify` (`start`, `end`,
  `center`, `space-between`, `space-around`), `align` (`start`, `end`,
  `center`, `stretch`); per child `grow`, `shrink`, `basis`, `min`, `max`.
  Solved with Cassowary, re-solving with any child frozen at its `min` or
  `max` the way CSS flexbox does.

Layouts register themselves by name with `durable_ice_layout::register_layout!`,
from any crate; a stylesheet naming an unregistered layout, or giving one a
parameter it does not take, fails to load. Per-child parameters can also be
given in code with `container(..).push_with(child, params)`.

## Development

```sh
direnv allow                  # devenv shell: nightly Rust, GUI runtime libs
cargo test --workspace --all-features
cargo clippy --workspace --all-features --all-targets -- -D warnings
cargo run -p durable-ice --features iced --example gallery
```

## License

MIT OR Apache-2.0.
