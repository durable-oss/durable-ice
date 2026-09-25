//! Stylesheets: rules keyed by component and variant, resolved per state.

use std::collections::BTreeMap;

use serde_json::{Map, Value};

use crate::decl::Declarations;
use crate::error::{Result, StyleError};
use crate::token;

/// A state a widget can be drawn in.
///
/// These are the states a stylesheet can target. Adapters map their
/// toolkit's status enums onto them. A widget can be in several at once
/// (a checked checkbox under the pointer is [`State::Checked`] and
/// [`State::Hovered`]); see [`Stylesheet::resolve_states`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum State {
    /// At rest: in none of the other states.
    Idle,
    /// The pointer is over the widget.
    Hovered,
    /// The widget is being pressed. Written `active:` in tokens and
    /// `:pressed` as a rule key.
    Pressed,
    /// The widget has keyboard focus.
    Focused,
    /// The widget is on: a checked checkbox or radio, a toggle that is on,
    /// the selected tab or option. Written `checked:` or `selected:` in
    /// tokens, and `:checked` or `:selected` as a rule key.
    Checked,
    /// The widget cannot be interacted with.
    Disabled,
}

impl State {
    /// The order state blocks are applied in when a widget is in several
    /// states: later blocks win.
    ///
    /// `Checked` comes after the pointer states so a checked box keeps its
    /// checked color under the pointer, and `Disabled` comes last so
    /// nothing a disabled widget happens to be can make it look live.
    pub const PRECEDENCE: [State; 5] = [
        State::Hovered,
        State::Pressed,
        State::Focused,
        State::Checked,
        State::Disabled,
    ];

    /// The rule key a state block is written under.
    pub fn key(self) -> &'static str {
        match self {
            State::Idle => "idle",
            State::Hovered => "hover",
            State::Pressed => "pressed",
            State::Focused => "focus",
            State::Checked => "checked",
            State::Disabled => "disabled",
        }
    }

    fn from_key(key: &str) -> Option<State> {
        if key == "selected" {
            return Some(State::Checked);
        }
        State::PRECEDENCE.into_iter().find(|s| s.key() == key)
    }

    /// Whether drawing `self` should also apply `other`'s block.
    ///
    /// A pressed widget is also a hovered one, so `Pressed` brings the
    /// hover block with it: a stylesheet that only changes the background
    /// on hover keeps that background while the button is held.
    fn implies(self, other: State) -> bool {
        self == other || (self == State::Pressed && other == State::Hovered)
    }
}

/// One rule: a base declaration set and one per state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Rule {
    /// Applies in every state.
    pub base: Declarations,
    /// Applies in one state, over [`Rule::base`].
    pub states: BTreeMap<State, Declarations>,
}

impl Rule {
    /// Reads a rule from its evaluated form: a map of `uno`, state blocks,
    /// and direct declarations.
    ///
    /// Within one block, tokens are applied first and direct declarations
    /// after, so a declaration always beats a token it disagrees with.
    /// State-prefixed tokens (`hover:bg-red-600`) land in the same state
    /// block that `:hover {...}` writes to.
    ///
    /// # Errors
    ///
    /// Returns a [`StyleError`] for an unknown key or token, or a value of
    /// the wrong shape. `path` is used in the message.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_style::{Rule, State};
    /// use serde_json::json;
    /// let rule = Rule::from_value("button", &json!({
    ///     "uno": "px-3 hover:bg-red-500",
    ///     "radius": 3,
    /// }))?;
    /// assert_eq!(rule.base.radius, Some(3.0));
    /// assert!(rule.states[&State::Hovered].background.is_some());
    /// # Ok::<(), durable_ice_style::StyleError>(())
    /// ```
    pub fn from_value(path: &str, value: &Value) -> Result<Self> {
        let map = as_map(path, value)?;
        let mut rule = Rule::default();

        if let Some(uno) = map.get("uno") {
            for t in tokens(path, uno)? {
                let (state, t) = token::split_state(t)?;
                let target = match state {
                    Some(s) => rule.states.entry(s).or_default(),
                    None => &mut rule.base,
                };
                token::apply(t, target)?;
            }
        }
        for (key, value) in map {
            if key == "uno" {
                continue;
            }
            if let Some(state) = State::from_key(key) {
                let block_path = format!("{path}.{key}");
                let target = rule.states.entry(state).or_default();
                read_state_block(&block_path, value, target)?;
            } else if !rule.base.set(key, value)? {
                return Err(StyleError::UnknownKey {
                    rule: path.to_owned(),
                    key: key.clone(),
                });
            }
        }
        Ok(rule)
    }

    /// Overlays `other` on this rule, block by block.
    pub fn merge(&mut self, other: &Rule) {
        self.base.merge(&other.base);
        for (state, decl) in &other.states {
            self.states.entry(*state).or_default().merge(decl);
        }
    }

    fn apply_to(&self, out: &mut Declarations, states: &[State]) {
        out.merge(&self.base);
        for block in State::PRECEDENCE {
            if states.iter().any(|s| s.implies(block))
                && let Some(decl) = self.states.get(&block)
            {
                out.merge(decl);
            }
        }
    }
}

/// A state block holds tokens and declarations, but no nested states and
/// no prefixed tokens: `:hover {:uno "active:..."}` has no sensible reading.
fn read_state_block(path: &str, value: &Value, target: &mut Declarations) -> Result<()> {
    let map = as_map(path, value)?;
    if let Some(uno) = map.get("uno") {
        for t in tokens(path, uno)? {
            match token::split_state(t)? {
                (None, t) => token::apply(t, target)?,
                (Some(_), _) => {
                    return Err(StyleError::invalid(
                        t,
                        "state prefixes are not allowed inside a state block",
                    ));
                }
            }
        }
    }
    for (key, value) in map {
        if key != "uno" && !target.set(key, value)? {
            return Err(StyleError::UnknownKey {
                rule: path.to_owned(),
                key: key.clone(),
            });
        }
    }
    Ok(())
}

/// `uno` is a space-separated string, or a list of them, nested to any
/// depth. Lists exist so a stylesheet can build token sets with `def`,
/// `concat` or `map`, and nesting so one named set can be dropped into
/// another without flattening it by hand. In Trongoscript, keywords and
/// quoted symbols evaluate to strings, so `[:px-3 :rounded]` and
/// `'[px-3 rounded]` are both lists of strings by the time they get here.
fn tokens<'a>(path: &str, uno: &'a Value) -> Result<Vec<&'a str>> {
    fn walk<'a>(value: &'a Value, out: &mut Vec<&'a str>) -> bool {
        match value {
            Value::String(s) => {
                out.extend(s.split_whitespace());
                true
            }
            Value::Array(items) => items.iter().all(|item| walk(item, out)),
            _ => false,
        }
    }
    let mut out = Vec::new();
    if walk(uno, &mut out) {
        Ok(out)
    } else {
        Err(StyleError::Shape {
            path: format!("{path}.uno"),
            expected: "a string or a list of strings",
        })
    }
}

fn as_map<'a>(path: &str, value: &'a Value) -> Result<&'a Map<String, Value>> {
    value.as_object().ok_or_else(|| StyleError::Shape {
        path: path.to_owned(),
        expected: "a map",
    })
}

/// A set of rules, one per component and one per component variant.
///
/// Selectors are `component` or `component/variant`: `button`,
/// `button/danger`. There is no deeper nesting and no combinators; a
/// widget asks for exactly one component and at most one variant.
///
/// # Resolution
///
/// [`Stylesheet::resolve`] applies, in order:
///
/// 1. the component rule's base, then its state blocks;
/// 2. the variant rule's base, then its state blocks.
///
/// The variant rule goes entirely after the component rule, so a variant
/// that sets a background keeps it on hover unless the variant says
/// otherwise. The alternative ordering (all bases, then all state blocks)
/// would let `button`'s hover color paint over `button/danger`'s red,
/// which is the surprise this order exists to prevent.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stylesheet {
    rules: BTreeMap<String, Rule>,
}

impl Stylesheet {
    /// An empty stylesheet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds a stylesheet from its evaluated form: a map from selector to
    /// rule.
    ///
    /// # Errors
    ///
    /// Returns a [`StyleError`] if `value` is not a map of maps, or any
    /// rule fails to read. The error carries the selector.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_style::{Stylesheet, State, Color};
    /// use serde_json::json;
    /// let sheet = Stylesheet::from_value(&json!({
    ///     "button":        {"uno": "bg-neutral-800 hover:bg-neutral-700"},
    ///     "button/danger": {"uno": "bg-red-600"},
    /// }))?;
    /// let d = sheet.resolve("button", Some("danger"), State::Hovered);
    /// assert_eq!(d.background, Some(Color::parse("red-600")?));
    /// # Ok::<(), durable_ice_style::StyleError>(())
    /// ```
    pub fn from_value(value: &Value) -> Result<Self> {
        let map = as_map("stylesheet", value)?;
        let mut rules = BTreeMap::new();
        for (selector, rule) in map {
            validate_selector(selector)?;
            let rule = Rule::from_value(selector, rule).map_err(|e| match e {
                // Already names its location.
                e @ (StyleError::UnknownKey { .. } | StyleError::Shape { .. }) => e,
                e => e.in_rule(selector),
            })?;
            rules.insert(selector.clone(), rule);
        }
        Ok(Self { rules })
    }

    /// The rule for a selector, if there is one.
    pub fn rule(&self, selector: &str) -> Option<&Rule> {
        self.rules.get(selector)
    }

    /// Every selector, in sorted order.
    pub fn selectors(&self) -> impl Iterator<Item = &str> {
        self.rules.keys().map(String::as_str)
    }

    /// Overlays `other` on this stylesheet, rule by rule: an app's theme
    /// over a library's defaults, say.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_style::{Stylesheet, State};
    /// use serde_json::json;
    /// let mut base = Stylesheet::from_value(&json!({"button": {"uno": "p-2 rounded"}}))?;
    /// let theme = Stylesheet::from_value(&json!({"button": {"uno": "rounded-lg"}}))?;
    /// base.merge(&theme);
    /// let d = base.resolve("button", None, State::Idle);
    /// assert_eq!((d.padding.top, d.radius), (Some(8.0), Some(8.0)));
    /// # Ok::<(), durable_ice_style::StyleError>(())
    /// ```
    pub fn merge(&mut self, other: &Stylesheet) {
        for (selector, rule) in &other.rules {
            self.rules.entry(selector.clone()).or_default().merge(rule);
        }
    }

    /// The declarations for `component`, optionally in `variant`, in
    /// `state`. See the type docs for the order rules are applied in.
    ///
    /// A component or variant with no rule contributes nothing; the result
    /// is then whatever the rules that do exist set, possibly nothing.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_style::{Stylesheet, State};
    /// use serde_json::json;
    /// let sheet = Stylesheet::from_value(&json!({
    ///     "button": {"uno": "op-100 disabled:op-50"},
    /// }))?;
    /// assert_eq!(sheet.resolve("button", None, State::Disabled).opacity, Some(0.5));
    /// assert_eq!(sheet.resolve("button", Some("nope"), State::Idle).opacity, Some(1.0));
    /// # Ok::<(), durable_ice_style::StyleError>(())
    /// ```
    pub fn resolve(&self, component: &str, variant: Option<&str>, state: State) -> Declarations {
        self.resolve_states(component, variant, &[state])
    }

    /// Like [`Stylesheet::resolve`], for a widget in several states at
    /// once. State blocks are applied in [`State::PRECEDENCE`] order,
    /// whatever order `states` lists them in.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_style::{Color, Stylesheet, State};
    /// use serde_json::json;
    /// let sheet = Stylesheet::from_value(&json!({
    ///     "checkbox": {"uno": "hover:bg-stone-700 checked:bg-amber-400"},
    /// }))?;
    /// let d = sheet.resolve_states("checkbox", None, &[State::Hovered, State::Checked]);
    /// assert_eq!(d.background, Some(Color::parse("amber-400")?));
    /// # Ok::<(), durable_ice_style::StyleError>(())
    /// ```
    pub fn resolve_states(
        &self,
        component: &str,
        variant: Option<&str>,
        states: &[State],
    ) -> Declarations {
        let mut out = Declarations::default();
        if let Some(rule) = self.rules.get(component) {
            rule.apply_to(&mut out, states);
        }
        if let Some(variant) = variant
            && let Some(rule) = self.rules.get(&format!("{component}/{variant}"))
        {
            rule.apply_to(&mut out, states);
        }
        out
    }
}

fn validate_selector(selector: &str) -> Result<()> {
    let part_ok = |p: &str| {
        !p.is_empty()
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    let ok = match selector.split_once('/') {
        Some((component, variant)) => part_ok(component) && part_ok(variant),
        None => part_ok(selector),
    };
    if ok {
        Ok(())
    } else {
        Err(StyleError::invalid(
            selector,
            "selectors are `component` or `component/variant`",
        ))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::Color;
    use serde_json::json;

    fn sheet(v: Value) -> Stylesheet {
        Stylesheet::from_value(&v).unwrap()
    }

    #[test]
    fn declarations_beat_tokens_in_the_same_block() {
        let s = sheet(json!({"button": {"uno": "rounded-lg", "radius": 3}}));
        assert_eq!(s.resolve("button", None, State::Idle).radius, Some(3.0));
    }

    #[test]
    fn prefixed_tokens_and_state_blocks_share_a_block() {
        let s = sheet(json!({"button": {
            "uno": "hover:bg-red-500",
            "hover": {"radius": 2},
        }}));
        let d = s.resolve("button", None, State::Hovered);
        assert_eq!(d.background, Some(Color::parse("red-500").unwrap()));
        assert_eq!(d.radius, Some(2.0));
    }

    #[test]
    fn pressed_inherits_hover() {
        let s = sheet(json!({"button": {
            "uno": "hover:bg-neutral-700 active:text-amber-400",
        }}));
        let d = s.resolve("button", None, State::Pressed);
        assert_eq!(d.background, Some(Color::parse("neutral-700").unwrap()));
        assert_eq!(d.text_color, Some(Color::parse("amber-400").unwrap()));
    }

    #[test]
    fn a_variant_background_survives_component_hover() {
        let s = sheet(json!({
            "button": {"uno": "bg-neutral-800 hover:bg-neutral-700 text-white"},
            "button/danger": {"uno": "bg-red-600"},
        }));
        let d = s.resolve("button", Some("danger"), State::Hovered);
        assert_eq!(d.background, Some(Color::parse("red-600").unwrap()));
        // Everything the variant does not mention still comes through.
        assert_eq!(d.text_color, Some(Color::WHITE));
    }

    #[test]
    fn checked_beats_hover_and_disabled_beats_everything() {
        let s = sheet(json!({"checkbox": {
            "uno": "hover:bg-stone-700 checked:bg-amber-400 disabled:bg-stone-900",
        }}));
        let bg = |states: &[State]| s.resolve_states("checkbox", None, states).background;
        let amber = Some(Color::parse("amber-400").unwrap());
        // Order of the argument does not matter; precedence does.
        assert_eq!(bg(&[State::Checked, State::Hovered]), amber);
        assert_eq!(bg(&[State::Hovered, State::Checked]), amber);
        assert_eq!(
            bg(&[State::Checked, State::Disabled]),
            Some(Color::parse("stone-900").unwrap())
        );
    }

    #[test]
    fn selected_is_an_alias_for_checked() {
        let s = sheet(json!({"tab": {"selected": {"uno": "bg-white"}}}));
        assert_eq!(
            s.resolve("tab", None, State::Checked).background,
            Some(Color::WHITE)
        );
    }

    #[test]
    fn pressed_and_checked_still_bring_hover() {
        let s = sheet(json!({"radio": {"uno": "hover:border-2 checked:bg-white"}}));
        let d = s.resolve_states("radio", None, &[State::Pressed, State::Checked]);
        assert_eq!(d.border_width, Some(2.0));
        assert_eq!(d.background, Some(Color::WHITE));
    }

    /// A layout registered for these tests only: the style crate links
    /// no real layouts.
    #[derive(Debug)]
    struct Nothing;

    impl durable_ice_layout::Layout for Nothing {
        fn natural_size(
            &self,
            _: &[durable_ice_layout::Child],
            _: f32,
        ) -> durable_ice_layout::Size {
            durable_ice_layout::Size::ZERO
        }
        fn arrange(
            &self,
            _: durable_ice_layout::Size,
            children: &[durable_ice_layout::Child],
            _: f32,
        ) -> Vec<durable_ice_layout::Rect> {
            vec![durable_ice_layout::Rect::default(); children.len()]
        }
    }

    fn nothing(
        _: &durable_ice_layout::Params,
    ) -> std::result::Result<Box<dyn durable_ice_layout::Layout>, durable_ice_layout::LayoutError>
    {
        Ok(Box::new(Nothing))
    }

    durable_ice_layout::register_layout!("style-test-nothing", nothing);

    #[test]
    fn layouts_are_read_and_checked_at_load() {
        let s = sheet(json!({"container/bar": {"uno": "gap-2", "layout": "style-test-nothing"}}));
        let d = s.resolve("container", Some("bar"), State::Idle);
        assert_eq!(d.gap, Some(8.0));
        assert_eq!(
            d.layout.map(|l| l.name),
            Some("style-test-nothing".to_owned())
        );

        let err = Stylesheet::from_value(&json!({"container": {"layout": "no-such-layout"}}))
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("no-such-layout") && err.contains("style-test-nothing"),
            "{err}"
        );

        assert!(
            Stylesheet::from_value(&json!({"container": {
                "layout": {"kind": "style-test-nothing", "children": [{"grow": 1}]},
            }}))
            .is_err()
        );
    }

    #[test]
    fn a_variant_layout_replaces_the_component_layout() {
        let s = sheet(json!({
            "container": {"layout": {"kind": "style-test-nothing", "children": [{}]}},
            "container/bar": {"layout": "style-test-nothing"},
        }));
        let d = s.resolve("container", Some("bar"), State::Idle);
        assert!(d.layout.unwrap().children.is_empty());
    }

    #[test]
    fn idle_ignores_state_blocks() {
        let s = sheet(json!({"button": {"uno": "p-1 hover:p-2"}}));
        assert_eq!(
            s.resolve("button", None, State::Idle).padding.top,
            Some(4.0)
        );
    }

    #[test]
    fn uno_may_be_a_list() {
        let s = sheet(json!({"button": {"uno": ["p-1 rounded", "bg-white"]}}));
        let d = s.resolve("button", None, State::Idle);
        assert_eq!(d.radius, Some(4.0));
        assert_eq!(d.background, Some(Color::WHITE));
    }

    #[test]
    fn nested_lists_are_flattened() {
        let s = sheet(json!({"button": {
            "uno": ["p-1", ["rounded", ["border hover:bg-white"]]],
            "hover": {"uno": [["text-black"]]},
        }}));
        let d = s.resolve("button", None, State::Hovered);
        assert_eq!(d.radius, Some(4.0));
        assert_eq!(d.border_width, Some(1.0));
        assert_eq!(d.background, Some(Color::WHITE));
        assert_eq!(d.text_color, Some(Color::BLACK));
    }

    #[test]
    fn a_non_string_anywhere_in_the_list_is_rejected() {
        let err = Stylesheet::from_value(&json!({"button": {"uno": ["p-1", [3]]}})).unwrap_err();
        assert!(err.to_string().contains("button.uno"), "{err}");
    }

    #[test]
    fn errors_name_the_rule() {
        let err =
            Stylesheet::from_value(&json!({"button/danger": {"uno": "bg-nope-500"}})).unwrap_err();
        assert!(err.to_string().contains("button/danger"), "{err}");
        assert!(err.to_string().contains("bg-nope-500"), "{err}");

        let err = Stylesheet::from_value(&json!({"button": {"hover": {"margin": 3}}})).unwrap_err();
        assert!(err.to_string().contains("button.hover"), "{err}");
    }

    #[test]
    fn rejects_malformed_sheets() {
        for bad in [
            json!([]),
            json!({"button": []}),
            json!({"button": {"uno": 3}}),
            json!({"button/a/b": {}}),
            json!({"": {}}),
            json!({"button": {"hover": {"uno": "hover:p-1"}}}),
            json!({"button": {"hover": {"hover": {}}}}),
        ] {
            assert!(Stylesheet::from_value(&bad).is_err(), "{bad} should fail");
        }
    }
}
