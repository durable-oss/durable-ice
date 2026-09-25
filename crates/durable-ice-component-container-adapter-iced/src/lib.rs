//! Draws a [`durable_ice_component_container::Container`] with iced.
//!
//! A container is a styled box around one or more children. How the
//! children are placed is up to the stylesheet:
//!
//! - with a `:layout`, the named [layout](durable_ice_layout) places them
//!   in the content box, with the container's padding around it and its
//!   `gap-N` between children;
//! - without one, a single child sits in the content box as iced's own
//!   container would place it, and several are stacked top to bottom with
//!   the gap between them.
//!
//! ```clojure
//! {:container/toolbar {:uno [:p-2 :gap-2 :bg-stone-800] :layout "split-x"}
//!  :container/body    {:uno [:gap-4]
//!                      :layout {:kind "flex" :direction "column"
//!                               :children [{} {:grow 1} {}]}}}
//! ```
//!
//! Per-child layout parameters come from the stylesheet's `:children`, by
//! position, and from code with [`ContainerView::push_with`]; where both
//! give the same key, code wins. Parameters from code are not checked
//! when the stylesheet loads, so a bad one is ignored by the layout
//! rather than reported.
//!
//! Layouts must be linked into the binary to be found; depending on
//! `durable-ice` (the facade) links the built-in ones.
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_container_adapter_iced::container;
//! use durable_ice_iced::Sheet;
//! let sheet = Sheet::default();
//! let panel: iced::Element<'_, ()> = container(&sheet, iced::widget::text("hi"))
//!     .push(iced::widget::text("there"))
//!     .variant("panel")
//!     .into();
//! ```

#![forbid(unsafe_code)]

use durable_ice_component_container::Container;
use durable_ice_core::Component;
use durable_ice_iced::{Arranged, Sheet, background, border, color, fade, padding};
use durable_ice_layout::Params;
use durable_ice_style::{Declarations, State};
use iced::widget::{Column, container as iced_container};
use iced::{Element, Length, Theme};

/// A container view, styled by the `container` rule and, optionally, one
/// `container/VARIANT` rule. Build one with [`container`].
///
/// Unlike a button, unset fields fall back to nothing at all (iced's
/// containers are transparent by default), so an unstyled container is
/// invisible.
pub struct ContainerView<'a, Message> {
    sheet: &'a Sheet,
    children: Vec<(Element<'a, Message>, Params)>,
    variant: Option<String>,
    width: Length,
    height: Length,
}

/// A container around `content`. Add more children with
/// [`ContainerView::push`].
pub fn container<'a, Message>(
    sheet: &'a Sheet,
    content: impl Into<Element<'a, Message>>,
) -> ContainerView<'a, Message> {
    ContainerView {
        sheet,
        children: vec![(content.into(), Params::new())],
        variant: None,
        width: Length::Shrink,
        height: Length::Shrink,
    }
}

impl<'a, Message> ContainerView<'a, Message> {
    /// Styles the container with `container/VARIANT` over `container`.
    pub fn variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into());
        self
    }

    /// Adds a child.
    pub fn push(self, child: impl Into<Element<'a, Message>>) -> Self {
        self.push_with(child, Params::new())
    }

    /// Adds a child with layout parameters, such as a flex item's `grow`.
    ///
    /// # Examples
    ///
    /// ```
    /// use durable_ice_component_container_adapter_iced::container;
    /// use durable_ice_iced::Sheet;
    /// use durable_ice_layout::Params;
    ///
    /// let mut grow = Params::new();
    /// grow.insert("grow".into(), 1.into());
    /// let sheet = Sheet::default();
    /// let bar: iced::Element<'_, ()> = container(&sheet, iced::widget::text("title"))
    ///     .push_with(iced::widget::text("stretches"), grow)
    ///     .into();
    /// ```
    pub fn push_with(mut self, child: impl Into<Element<'a, Message>>, params: Params) -> Self {
        self.children.push((child.into(), params));
        self
    }

    /// The container's width. Sizing is layout, not style, so it is set
    /// here rather than in the stylesheet.
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    /// The container's height. See [`ContainerView::width`].
    pub fn height(mut self, height: impl Into<Length>) -> Self {
        self.height = height.into();
        self
    }
}

fn style(d: &Declarations, _theme: &Theme) -> iced_container::Style {
    iced_container::Style {
        background: background(d, None),
        text_color: d.text_color.map(|c| fade(color(c), d)),
        border: border(d, iced::Border::default()),
        ..iced_container::Style::default()
    }
}

/// Stylesheet child parameters with code's laid over them, key by key.
fn merged_params(d: &Declarations, index: usize, from_code: Params) -> Params {
    let mut params = d
        .layout
        .as_ref()
        .and_then(|spec| spec.child(index))
        .cloned()
        .unwrap_or_default();
    params.extend(from_code);
    params
}

impl<'a, Message: 'a> From<ContainerView<'a, Message>> for Element<'a, Message> {
    fn from(view: ContainerView<'a, Message>) -> Self {
        let d = view
            .sheet
            .resolve(Container::NAME, view.variant.as_deref(), &[State::Idle]);
        let pad = padding(&d.padding, iced::Padding::ZERO);
        let gap = d.gap.unwrap_or(0.0);

        // A spec that loaded always builds; the fallback below covers a
        // layout crate that registered at load time and is somehow gone at
        // draw time, which would be a linking bug, not a user error.
        let algorithm = d.layout.as_ref().and_then(|spec| spec.build().ok());

        let content: Element<'a, Message> = match algorithm {
            Some(algorithm) => {
                let children = view
                    .children
                    .into_iter()
                    .enumerate()
                    .map(|(i, (child, params))| (child, merged_params(&d, i, params)))
                    .collect();
                Arranged::new(algorithm, children)
                    .gap(gap)
                    .padding(pad)
                    .width(view.width)
                    .height(view.height)
                    .into()
            }
            None if view.children.len() == 1 => {
                let mut children = view.children;
                match children.pop() {
                    Some((only, _)) => iced_container(only)
                        .padding(pad)
                        .width(view.width)
                        .height(view.height)
                        .into(),
                    None => Column::new().into(),
                }
            }
            None => Column::with_children(view.children.into_iter().map(|(child, _)| child))
                .spacing(gap)
                .padding(pad)
                .width(view.width)
                .height(view.height)
                .into(),
        };

        // The styled box itself adds no padding and no sizing of its own:
        // both belong to the content above, so the box is exactly the
        // content's size.
        iced_container(content)
            .width(view.width)
            .height(view.height)
            .style(move |theme| style(&d, theme))
            .into()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use durable_ice_style::Stylesheet;
    use serde_json::json;

    // Linked for their registrations.
    use durable_ice_layout_flex as _;
    use durable_ice_layout_split as _;

    fn sheet(src: &str) -> Sheet {
        Sheet::new(Stylesheet::from_trongo(src).unwrap())
    }

    #[test]
    fn an_unstyled_container_is_invisible() {
        let s = style(&Declarations::default(), &Theme::Dark);
        assert_eq!(s.background, None);
        assert_eq!(s.text_color, None);
        assert_eq!(s.border.width, 0.0);
    }

    #[test]
    fn variants_resolve() {
        let sheet = sheet(r#"{:container/panel {:uno [:bg-white :border :op-50]}}"#);
        let d = sheet.resolve(Container::NAME, Some("panel"), &[State::Idle]);
        let s = style(&d, &Theme::Dark);
        assert_eq!(
            s.background,
            Some(iced::Background::Color(iced::Color::WHITE.scale_alpha(0.5)))
        );
        assert_eq!(s.border.width, 1.0);
    }

    #[test]
    fn stylesheet_layouts_load_through_the_registry() {
        let sheet = sheet(
            r#"{:container/bar {:uno [:gap-2] :layout "split-x"}
                :container/body {:layout {:kind "flex" :direction "column"
                                          :children [{} {:grow 1}]}}}"#,
        );
        let bar = sheet.resolve(Container::NAME, Some("bar"), &[State::Idle]);
        assert_eq!(bar.layout.map(|l| l.name), Some("split-x".to_owned()));
        let body = sheet.resolve(Container::NAME, Some("body"), &[State::Idle]);
        assert!(body.layout.unwrap().build().is_ok());
    }

    #[test]
    fn code_params_override_stylesheet_params_by_key() {
        let sheet = sheet(r#"{:container {:layout {:kind "flex" :children [{:grow 1 :min 10}]}}}"#);
        let d = sheet.resolve(Container::NAME, None, &[State::Idle]);
        let from_code = json!({"grow": 3}).as_object().cloned().unwrap();
        let p = merged_params(&d, 0, from_code);
        assert_eq!(p.get("grow"), Some(&json!(3)));
        assert_eq!(p.get("min"), Some(&json!(10)));
        assert!(merged_params(&d, 1, Params::new()).is_empty());
    }

    #[test]
    fn every_shape_builds() {
        let sheet = sheet(r#"{:container/split {:layout "split-y"}}"#);
        let one: Element<'_, ()> = container(&sheet, iced::widget::text("a")).into();
        let many: Element<'_, ()> = container(&sheet, iced::widget::text("a"))
            .push(iced::widget::text("b"))
            .into();
        let laid: Element<'_, ()> = container(&sheet, iced::widget::text("a"))
            .push(iced::widget::text("b"))
            .variant("split")
            .into();
        drop((one, many, laid));
    }
}
