//! Draws a [`durable_ice_component_radio_group::RadioGroup`] with iced.
//!
//! The group is an iced container styled under `radio-group`, holding a
//! column of iced radios (a row, for a horizontal group), each styled
//! under `radio`. A radio's stylesheet state comes from iced's radio
//! status: idle or hovered, plus `checked:` when it is the chosen one,
//! plus `disabled` when it or the group is disabled.
//!
//! How declarations reach an iced radio:
//!
//! | Declaration         | iced radio                                |
//! | ------------------- | ----------------------------------------- |
//! | accent              | the dot                                   |
//! | background          | inside the circle                         |
//! | border color, width | the circle's outline                      |
//! | text color          | the label                                 |
//! | font size           | the label, from the idle state            |
//! | padding             | around each radio, from the idle state    |
//! | radius              | nothing: an iced radio is always a circle |
//!
//! iced's radio has no disabled status of its own and always reports a
//! click, so a disabled option is drawn `disabled` and the click reaches
//! the app as an [`Intent::Select`] that [`Component::apply`] refuses.
//! It is never drawn `hover`: iced still reports the pointer over it, but
//! a disabled option should not look live.
//!
//! # Keyboard
//!
//! iced radios cannot take keyboard focus, so this adapter never sees an
//! arrow key and cannot move the choice by itself. The app decides when
//! the group has the keyboard, and feeds it keys from a subscription:
//! [`durable_ice_iced::key`] turns an iced key into a
//! [`durable_ice_core::Key`], and [`RadioGroup::on_key`] turns that into
//! an [`Intent`] to apply like any other.
//!
//! ```no_run
//! use durable_ice_component_radio_group::{Intent, RadioGroup};
//! use durable_ice_core::Component;
//! use iced::{Subscription, keyboard};
//!
//! #[derive(Debug, Clone)]
//! enum Message { Size(Intent), Key(keyboard::Key) }
//!
//! struct App { size: RadioGroup }
//!
//! impl App {
//!     fn subscription(&self) -> Subscription<Message> {
//!         keyboard::listen().filter_map(|event| match event {
//!             keyboard::Event::KeyPressed { key, .. } => Some(Message::Key(key)),
//!             _ => None,
//!         })
//!     }
//!
//!     fn update(&mut self, message: Message) {
//!         let intent = match message {
//!             Message::Size(intent) => Some(intent),
//!             Message::Key(key) => durable_ice_iced::key(&key).and_then(|k| self.size.on_key(k)),
//!         };
//!         if let Some(intent) = intent {
//!             self.size.apply(intent);
//!         }
//!     }
//! }
//! ```
//!
//! # Examples
//!
//! ```no_run
//! use durable_ice_component_radio_group::{Intent, RadioGroup};
//! use durable_ice_component_radio_group_adapter_iced::radio_group;
//! use durable_ice_iced::Sheet;
//!
//! #[derive(Debug, Clone)]
//! enum Message { Size(Intent) }
//!
//! fn view<'a>(sheet: &'a Sheet, model: &'a RadioGroup) -> iced::Element<'a, Message> {
//!     radio_group(sheet, model).variant("compact").on_intent(Message::Size).into()
//! }
//! ```

#![forbid(unsafe_code)]

use durable_ice_component_radio_group::{Intent, RADIO, RadioGroup};
use durable_ice_core::{Component, Orientation};
use durable_ice_iced::{Sheet, background, border, color, fade, padding};
use durable_ice_style::{Declarations, State};
use iced::widget::radio::{self as iced_radio, Status};
use iced::widget::{Column, Row, container as iced_container, radio, text};
use iced::{Element, Theme};

/// The default gap between radios, in pixels: the same as iced's gap
/// between a radio's circle and its label, so a group reads as one list.
pub const DEFAULT_SPACING: f32 = 8.0;

/// A radio group view: the group styled by the `radio-group` rule, each
/// option by the `radio` rule, and both, optionally, by their
/// `/VARIANT` rules. Build one with [`radio_group`].
///
/// An iced radio cannot be built without the message it sends, so
/// without [`RadioGroupView::on_intent`] the options are drawn as their
/// labels only, in the `radio` rule's disabled text color; the chosen one
/// is drawn `checked` too, so a read-only group still shows the choice.
pub struct RadioGroupView<'a, Message> {
    sheet: &'a Sheet,
    model: &'a RadioGroup,
    variant: Option<String>,
    spacing: f32,
    on_intent: Option<Box<dyn Fn(Intent) -> Message + 'a>>,
}

/// A view of `model`.
///
/// # Examples
///
/// ```
/// use durable_ice_component_radio_group::{Intent, RadioGroup};
/// use durable_ice_component_radio_group_adapter_iced::radio_group;
/// use durable_ice_iced::Sheet;
/// # #[derive(Clone)] enum Message { Size(Intent) }
/// let sheet = Sheet::default();
/// let model = RadioGroup::new(["Small", "Large"]).selected(0);
/// let group: iced::Element<'_, Message> = radio_group(&sheet, &model)
///     .on_intent(Message::Size)
///     .into();
/// ```
#[must_use]
pub fn radio_group<'a, Message>(
    sheet: &'a Sheet,
    model: &'a RadioGroup,
) -> RadioGroupView<'a, Message> {
    RadioGroupView {
        sheet,
        model,
        variant: None,
        spacing: DEFAULT_SPACING,
        on_intent: None,
    }
}

impl<'a, Message> RadioGroupView<'a, Message> {
    /// Styles the group with `radio-group/VARIANT` over `radio-group`, and
    /// each radio with `radio/VARIANT` over `radio`.
    #[must_use]
    pub fn variant(mut self, variant: impl Into<String>) -> Self {
        self.variant = Some(variant.into());
        self
    }

    /// The gap between radios, in pixels; [`DEFAULT_SPACING`] unless set.
    /// It is layout rather than style, so it is set here.
    #[must_use]
    pub fn spacing(mut self, spacing: f32) -> Self {
        self.spacing = spacing;
        self
    }

    /// How a click on an option becomes the app's message. The adapter
    /// only ever produces [`Intent::Select`]; pass the intent to
    /// [`Component::apply`], which refuses disabled options, a disabled
    /// group, and the option already chosen.
    #[must_use]
    pub fn on_intent(mut self, on_intent: impl Fn(Intent) -> Message + 'a) -> Self {
        self.on_intent = Some(Box::new(on_intent));
        self
    }

    /// The declarations for option `index` in each iced status, in
    /// [`STATUSES`] order.
    fn resolve(&self, index: usize) -> [Declarations; 4] {
        let variant = self.variant.as_deref();
        STATUSES.map(|(_, state, checked)| {
            self.sheet
                .resolve(RADIO, variant, &self.states(index, state, checked))
        })
    }

    /// The label-only declarations for option `index`, when there is no
    /// handler to build an iced radio with.
    fn resolve_inert(&self, index: usize) -> Declarations {
        let checked = self.model.selected == Some(index);
        let mut states = self.states(index, State::Idle, checked);
        if !states.contains(&State::Disabled) {
            states.push(State::Disabled);
        }
        self.sheet.resolve(RADIO, self.variant.as_deref(), &states)
    }

    /// The stylesheet states option `index` is drawn in when iced reports
    /// `state`: a disabled option is never hovered, whatever the pointer
    /// does.
    fn states(&self, index: usize, state: State, checked: bool) -> Vec<State> {
        let disabled = !self.model.is_enabled(index);
        let mut states = vec![if disabled { State::Idle } else { state }];
        if checked {
            states.push(State::Checked);
        }
        if disabled {
            states.push(State::Disabled);
        }
        states
    }
}

/// iced's radio statuses, paired with the stylesheet state each draws and
/// whether it is also drawn `Checked`.
const STATUSES: [(Status, State, bool); 4] = [
    (Status::Active { is_selected: false }, State::Idle, false),
    (Status::Active { is_selected: true }, State::Idle, true),
    (
        Status::Hovered { is_selected: false },
        State::Hovered,
        false,
    ),
    (Status::Hovered { is_selected: true }, State::Hovered, true),
];

/// The iced style for one status, over iced's own radio.
fn style(d: &Declarations, theme: &Theme, status: Status) -> iced_radio::Style {
    let fallback = iced_radio::default(theme, status);
    let edge = border(
        d,
        iced::Border {
            color: fallback.border_color,
            width: fallback.border_width,
            ..iced::Border::default()
        },
    );
    iced_radio::Style {
        background: background(d, Some(fallback.background)).unwrap_or(fallback.background),
        dot_color: fade(d.accent.map_or(fallback.dot_color, color), d),
        border_width: edge.width,
        border_color: edge.color,
        text_color: d
            .text_color
            .map(color)
            .or(fallback.text_color)
            .map(|c| fade(c, d)),
    }
}

/// The iced style for the group: like a container, transparent unless
/// the stylesheet says otherwise.
fn group_style(d: &Declarations) -> iced_container::Style {
    iced_container::Style {
        background: background(d, None),
        text_color: d.text_color.map(|c| fade(color(c), d)),
        border: border(d, iced::Border::default()),
        ..iced_container::Style::default()
    }
}

impl<'a, Message: Clone + 'a> From<RadioGroupView<'a, Message>> for Element<'a, Message> {
    fn from(view: RadioGroupView<'a, Message>) -> Self {
        let model = view.model;
        let options: Vec<Element<'a, Message>> = model
            .options
            .iter()
            .enumerate()
            .map(|(i, option)| {
                let resolved = view.resolve(i);
                let idle = &resolved[0];
                let pad = padding(&idle.padding, iced::Padding::ZERO);

                let content: Element<'a, Message> = match &view.on_intent {
                    Some(f) => {
                        let mut r = radio(option.label.as_str(), i, model.selected, |i| {
                            f(Intent::Select(i))
                        });
                        if let Some(size) = idle.font_size {
                            r = r.text_size(size);
                        }
                        r.style(move |theme, status| {
                            let s = STATUSES
                                .iter()
                                .position(|(s, ..)| *s == status)
                                .unwrap_or(0);
                            style(&resolved[s], theme, status)
                        })
                        .into()
                    }
                    None => {
                        let d = view.resolve_inert(i);
                        let mut label = text(option.label.as_str());
                        if let Some(size) = idle.font_size {
                            label = label.size(size);
                        }
                        if let Some(c) = d.text_color {
                            label = label.color(fade(color(c), &d));
                        }
                        label.into()
                    }
                };
                iced_container(content).padding(pad).into()
            })
            .collect();

        let content: Element<'a, Message> = match model.orientation {
            Orientation::Vertical => Column::with_children(options).spacing(view.spacing).into(),
            Orientation::Horizontal => Row::with_children(options).spacing(view.spacing).into(),
        };

        let group = view
            .sheet
            .resolve(RadioGroup::NAME, view.variant.as_deref(), &[State::Idle]);
        iced_container(content)
            .padding(padding(&group.padding, iced::Padding::ZERO))
            .style(move |_theme| group_style(&group))
            .into()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use durable_ice_component_radio_group::RadioOption;
    use durable_ice_style::Stylesheet;
    use iced::Background;

    fn sheet(src: &str) -> Sheet {
        Sheet::new(Stylesheet::from_trongo(src).unwrap())
    }

    fn model() -> RadioGroup {
        RadioGroup::new(["a", "b"])
            .with_option(RadioOption::new("c").disabled(true))
            .selected(0)
    }

    fn styled(
        sheet: &Sheet,
        model: &RadioGroup,
        variant: Option<&str>,
        index: usize,
        status: Status,
    ) -> iced_radio::Style {
        let mut v = radio_group::<()>(sheet, model);
        if let Some(variant) = variant {
            v = v.variant(variant);
        }
        let resolved = v.resolve(index);
        let i = STATUSES.iter().position(|(s, ..)| *s == status).unwrap();
        style(&resolved[i], &Theme::Dark, status)
    }

    fn bg(c: iced::Color) -> Background {
        Background::Color(c)
    }

    const IDLE: Status = Status::Active { is_selected: false };
    const HOVER: Status = Status::Hovered { is_selected: false };
    const CHECKED: Status = Status::Active { is_selected: true };
    const CHECKED_HOVER: Status = Status::Hovered { is_selected: true };

    #[test]
    fn every_status_resolves_to_its_own_states() {
        let s = sheet(
            r#"{:radio {:uno [:bg-black (hover :bg-red-500) (checked :bg-white) (checked :border-4)]}}"#,
        );
        let m = model();
        assert_eq!(
            styled(&s, &m, None, 1, IDLE).background,
            bg(iced::Color::BLACK)
        );
        assert_eq!(
            styled(&s, &m, None, 1, HOVER).background,
            bg(color(durable_ice_style::Color::parse("red-500").unwrap()))
        );
        let checked = styled(&s, &m, None, 0, CHECKED);
        assert_eq!(checked.background, bg(iced::Color::WHITE));
        assert_eq!(checked.border_width, 4.0);
        // Checked beats hover.
        assert_eq!(
            styled(&s, &m, None, 0, CHECKED_HOVER).background,
            bg(iced::Color::WHITE)
        );
    }

    #[test]
    fn accent_colors_the_dot() {
        let s = sheet(r#"{:radio {:uno [:accent-white]}}"#);
        let d = styled(&s, &model(), None, 0, CHECKED);
        assert_eq!(d.dot_color, iced::Color::WHITE);
    }

    #[test]
    fn disabled_options_and_groups_are_drawn_disabled() {
        let s = sheet(r#"{:radio {:uno [:bg-black (hover :bg-red-500) (disabled :bg-white)]}}"#);
        let m = model();
        assert_eq!(
            styled(&s, &m, None, 2, HOVER).background,
            bg(iced::Color::WHITE)
        );
        let off = m.disabled(true);
        assert_eq!(
            styled(&s, &off, None, 0, CHECKED).background,
            bg(iced::Color::WHITE)
        );
    }

    #[test]
    fn a_disabled_option_under_the_pointer_is_not_hovered() {
        let s =
            sheet(r#"{:radio {:uno [:border-black (hover :border-white) (disabled :bg-black)]}}"#);
        let m = model();
        assert_eq!(
            styled(&s, &m, None, 2, HOVER).border_color,
            iced::Color::BLACK
        );
        let off = m.disabled(true);
        assert_eq!(
            styled(&s, &off, None, 0, CHECKED_HOVER).border_color,
            iced::Color::BLACK
        );
        // An enabled option still is.
        assert_eq!(
            styled(&s, &model(), None, 1, HOVER).border_color,
            iced::Color::WHITE
        );
    }

    #[test]
    fn a_read_only_group_still_shows_the_choice() {
        // Disabled is applied last, so the choice shows only through what
        // the disabled block leaves alone: here it fades, and checked sets
        // the color.
        let s = sheet(r#"{:radio {:uno [:text-black (checked :text-white) (disabled :op-50)]}}"#);
        let m = model();
        let view = radio_group::<()>(&s, &m);
        assert_eq!(
            view.resolve_inert(0).text_color,
            Some(durable_ice_style::Color::parse("white").unwrap())
        );
        assert_eq!(
            view.resolve_inert(1).text_color,
            Some(durable_ice_style::Color::parse("black").unwrap())
        );
    }

    #[test]
    fn unset_fields_fall_back_to_iced() {
        let s = Sheet::default();
        let m = model();
        for status in [IDLE, HOVER, CHECKED, CHECKED_HOVER] {
            let ours = styled(&s, &m, None, 0, status);
            assert_eq!(ours, iced_radio::default(&Theme::Dark, status));
        }
    }

    #[test]
    fn opacity_fades_every_color() {
        let s = sheet(
            r#"{:radio {:uno [:accent-white :bg-white :text-white :border-white (disabled :op-50)]}}"#,
        );
        let d = styled(&s, &model(), None, 2, IDLE);
        assert_eq!(d.background, bg(iced::Color::WHITE.scale_alpha(0.5)));
        assert_eq!(d.dot_color.a, 0.5);
        assert_eq!(d.border_color.a, 0.5);
        assert_eq!(d.text_color.map(|c| c.a), Some(0.5));
    }

    #[test]
    fn variants_layer_over_the_component() {
        let s = sheet(r#"{:radio {:uno [:bg-black :text-white]} :radio/big {:uno [:bg-red-600]}}"#);
        let d = styled(&s, &model(), Some("big"), 1, IDLE);
        assert_eq!(d.text_color, Some(iced::Color::WHITE));
        assert_ne!(d.background, bg(iced::Color::BLACK));
    }

    #[test]
    fn the_group_is_styled_under_radio_group_and_invisible_unstyled() {
        let unstyled = group_style(&Declarations::default());
        assert_eq!(unstyled.background, None);
        assert_eq!(unstyled.border.width, 0.0);

        let s = sheet(r#"{:radio-group {:uno [:bg-white :border]}}"#);
        let d = s.resolve(RadioGroup::NAME, None, &[State::Idle]);
        let styled = group_style(&d);
        assert_eq!(styled.background, Some(bg(iced::Color::WHITE)));
        assert_eq!(styled.border.width, 1.0);
    }

    #[test]
    fn views_build_with_and_without_a_handler_in_both_orientations() {
        let s = Sheet::default();
        let m = model();
        let _: Element<'_, Intent> = radio_group(&s, &m).on_intent(|i| i).into();
        let m = m.orientation(Orientation::Horizontal);
        let _: Element<'_, Intent> = radio_group(&s, &m).spacing(16.0).into();
    }
}
