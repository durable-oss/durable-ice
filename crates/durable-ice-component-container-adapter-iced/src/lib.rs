//! Draws a [`durable_ice_component_container::Container`] with iced.
//!
//! # Examples
//!
//! ```
//! use durable_ice_component_container_adapter_iced::container;
//! use durable_ice_iced::Sheet;
//! let sheet = Sheet::default();
//! let panel: iced::Element<'_, ()> = container(&sheet, iced::widget::text("hi"))
//!     .variant("panel")
//!     .into();
//! ```

#![forbid(unsafe_code)]

use durable_ice_component_container::Container;
use durable_ice_core::Component;
use durable_ice_iced::{Sheet, background, border, color, fade, padding};
use durable_ice_style::{Declarations, State};
use iced::widget::container as iced_container;
use iced::{Element, Length, Theme};

/// A container view, styled by the `container` rule and, optionally, one
/// `container/VARIANT` rule. Build one with [`container`].
///
/// Unlike a button, unset fields fall back to nothing at all (iced's
/// containers are transparent by default), so an unstyled container is
/// invisible.
pub struct ContainerView<'a, Message> {
    sheet: &'a Sheet,
    content: Element<'a, Message>,
    variant: Option<String>,
    width: Length,
    height: Length,
}

/// A container around `content`.
pub fn container<'a, Message>(
    sheet: &'a Sheet,
    content: impl Into<Element<'a, Message>>,
) -> ContainerView<'a, Message> {
    ContainerView {
        sheet,
        content: content.into(),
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

impl<'a, Message: 'a> From<ContainerView<'a, Message>> for Element<'a, Message> {
    fn from(view: ContainerView<'a, Message>) -> Self {
        let d = view
            .sheet
            .resolve(Container::NAME, view.variant.as_deref(), &[State::Idle]);
        iced_container(view.content)
            .padding(padding(&d.padding, iced::Padding::ZERO))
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

    #[test]
    fn an_unstyled_container_is_invisible() {
        let s = style(&Declarations::default(), &Theme::Dark);
        assert_eq!(s.background, None);
        assert_eq!(s.text_color, None);
        assert_eq!(s.border.width, 0.0);
    }

    #[test]
    fn variants_resolve() {
        let sheet = Sheet::new(
            Stylesheet::from_trongo(r#"{:container/panel {:uno [:bg-white :border :op-50]}}"#)
                .unwrap(),
        );
        let d = sheet.resolve(Container::NAME, Some("panel"), &[State::Idle]);
        let s = style(&d, &Theme::Dark);
        assert_eq!(
            s.background,
            Some(iced::Background::Color(iced::Color::WHITE.scale_alpha(0.5)))
        );
        assert_eq!(s.border.width, 1.0);
    }
}
