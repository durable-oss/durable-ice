//! A layout as a stylesheet writes it.

use serde_json::Value;

use crate::{Layout, LayoutError, Params, build, check_child};

/// A layout named in a stylesheet: which one, its parameters, and
/// optionally parameters for each child by position.
///
/// A stylesheet writes either the bare name or a map with a `kind`:
///
/// ```clojure
/// :layout "split-x"
/// :layout {:kind "flex" :justify "center" :children [{} {:grow 1}]}
/// ```
///
/// A spec is only ever built by [`LayoutSpec::from_value`], which checks
/// it against the registry, so a spec that exists names a layout that
/// exists with parameters it accepts.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LayoutSpec {
    /// The registered layout name.
    pub name: String,
    /// The layout's parameters: everything in the map but `kind` and
    /// `children`.
    pub params: Params,
    /// Per-child parameters, by position. Children past the end of the
    /// list get none.
    pub children: Vec<Params>,
}

impl LayoutSpec {
    /// Reads and validates a layout spec.
    ///
    /// # Errors
    ///
    /// Returns [`LayoutError::InvalidParam`] if the value is neither a
    /// string nor a map with a string `kind`, or `children` is not a list
    /// of maps; [`LayoutError::Unknown`] if the layout is not registered;
    /// or whatever the layout reports for its own or its children's
    /// parameters.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_layout::LayoutSpec;
    /// // Nothing is registered in this doctest's binary, so the name is
    /// // checked and refused.
    /// assert!(LayoutSpec::from_value(&serde_json::json!("split-x")).is_err());
    /// assert!(LayoutSpec::from_value(&serde_json::json!(3)).is_err());
    /// ```
    pub fn from_value(value: &Value) -> Result<Self, LayoutError> {
        let shape = |reason: &str| LayoutError::InvalidParam {
            layout: "layout".to_owned(),
            param: "layout".to_owned(),
            reason: reason.to_owned(),
        };
        let spec = match value {
            Value::String(name) => LayoutSpec {
                name: name.clone(),
                ..LayoutSpec::default()
            },
            Value::Object(map) => {
                let name = map
                    .get("kind")
                    .and_then(Value::as_str)
                    .ok_or_else(|| shape("a layout map needs a `kind` naming the layout"))?
                    .to_owned();
                let children = match map.get("children") {
                    None => Vec::new(),
                    Some(Value::Array(items)) => items
                        .iter()
                        .map(|c| {
                            c.as_object()
                                .cloned()
                                .ok_or_else(|| shape("`children` must be a list of maps"))
                        })
                        .collect::<Result<_, _>>()?,
                    Some(_) => return Err(shape("`children` must be a list of maps")),
                };
                let params = map
                    .iter()
                    .filter(|(k, _)| *k != "kind" && *k != "children")
                    .map(|(k, v)| (k.clone(), v.clone()))
                    .collect();
                LayoutSpec {
                    name,
                    params,
                    children,
                }
            }
            _ => return Err(shape("expected a layout name or a map with a `kind`")),
        };
        spec.build()?;
        for child in &spec.children {
            check_child(&spec.name, child)?;
        }
        Ok(spec)
    }

    /// Builds the layout this spec names.
    ///
    /// # Errors
    ///
    /// Returns [`LayoutError::Unknown`] if the layout is no longer
    /// registered (it always is for a spec made by
    /// [`LayoutSpec::from_value`] in the same binary), or its constructor's
    /// error.
    pub fn build(&self) -> Result<Box<dyn Layout>, LayoutError> {
        build(&self.name, &self.params)
    }

    /// The stylesheet's parameters for child `index`, if it gave any.
    pub fn child(&self, index: usize) -> Option<&Params> {
        self.children.get(index)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use serde_json::json;

    // `fixed-test` is registered by the crate's own tests.

    #[test]
    fn a_bare_name_is_a_spec_with_no_parameters() {
        let spec = LayoutSpec::from_value(&json!("fixed-test")).unwrap();
        assert_eq!(spec.name, "fixed-test");
        assert!(spec.params.is_empty() && spec.children.is_empty());
    }

    #[test]
    fn a_map_splits_into_kind_params_and_children() {
        let spec =
            LayoutSpec::from_value(&json!({"kind": "fixed-test", "side": 4, "children": [{}, {}]}))
                .unwrap();
        assert_eq!(spec.params.get("side"), Some(&json!(4)));
        assert_eq!(spec.children.len(), 2);
        assert!(spec.child(5).is_none());
    }

    #[test]
    fn everything_is_checked() {
        for bad in [
            json!({"side": 4}),
            json!({"kind": 3}),
            json!({"kind": "nope"}),
            json!({"kind": "fixed-test", "side": "big"}),
            json!({"kind": "fixed-test", "children": {}}),
            json!({"kind": "fixed-test", "children": [3]}),
            json!({"kind": "fixed-test", "children": [{"grow": 1}]}),
        ] {
            assert!(LayoutSpec::from_value(&bad).is_err(), "{bad}");
        }
    }
}
