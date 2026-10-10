//! A gallery of every durable-ice component, drawn with iced.
//!
//! ```sh
//! cargo run -p durable-ice --features iced --example gallery
//! ```
//!
//! The stylesheet is `examples/gallery.trongo`. It is read at startup and
//! again whenever "Reload stylesheet" is pressed, so it can be edited
//! while the example runs.
//!
//! Every model lives in `Gallery`; views only report intents, and
//! `update` applies them. The arrow keys drive the tabs, the way an app
//! feeds keys to whichever component it considers focused.

use std::path::PathBuf;

use durable_ice::Component;
use durable_ice::button::iced::button;
use durable_ice::checkbox::{self, Checkbox, iced::checkbox};
use durable_ice::container::iced::container;
use durable_ice::iced::Sheet;
use durable_ice::menu::{self, Menu, MenuItem, iced::menu};
use durable_ice::radio_group::{self, RadioGroup, iced::radio_group};
use durable_ice::select::{self, Select, iced::select};
use durable_ice::slider::{self, Slider, iced::slider};
use durable_ice::split_pane::{self, SplitPane, iced::split_pane};
use durable_ice::style::Stylesheet;
use durable_ice::tabs::{self, Tab, Tabs, iced::tabs};
use durable_ice::text_input::{self, TextInput, iced::text_input};
use durable_ice::toggle::{self, Toggle, iced::toggle};
use iced::widget::{column, row, text};
use iced::{Element, Length, Subscription, Theme, keyboard};

fn main() -> iced::Result {
    iced::application(Gallery::new, Gallery::update, Gallery::view)
        .title("durable-ice gallery")
        .theme(|_: &Gallery| Theme::Dark)
        .subscription(Gallery::subscription)
        .run()
}

#[derive(Debug, Clone)]
enum Message {
    Increment,
    Reset,
    Reload,
    Key(durable_ice::Key),
    Tabs(tabs::Intent),
    Checkbox(checkbox::Intent),
    Toggle(toggle::Intent),
    Name(text_input::Intent),
    Radio(radio_group::Intent),
    Select(select::Intent),
    Menu(menu::Intent),
    Volume(slider::Intent),
    Split(split_pane::Intent),
}

struct Gallery {
    path: PathBuf,
    sheet: Sheet,
    error: Option<String>,
    count: u32,
    tabs: Tabs,
    checkbox: Checkbox,
    toggle: Toggle,
    name: TextInput,
    radio: RadioGroup,
    select: Select,
    menu: Menu,
    volume: Slider,
    split: SplitPane,
    log: String,
}

impl Gallery {
    fn new() -> Self {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/gallery.trongo");
        let mut gallery = Self {
            path,
            sheet: Sheet::default(),
            error: None,
            count: 0,
            tabs: Tabs::new([
                Tab::new("Buttons"),
                Tab::new("Inputs"),
                Tab::new("Archived").disabled(true),
                Tab::new("Choices"),
                Tab::new("Layouts"),
            ]),
            checkbox: Checkbox::new("Send me updates").indeterminate(),
            toggle: Toggle::new("Dark mode").on(true),
            name: TextInput::new("Your name").max_len(24),
            radio: RadioGroup::new(["Email", "Phone", "Carrier pigeon"]).selected(0),
            select: Select::new(["Small", "Medium", "Large"]).placeholder("Pick a size"),
            menu: Menu::new(
                "Actions",
                [
                    MenuItem::new("Rename"),
                    MenuItem::new("Duplicate"),
                    MenuItem::new("Share").disabled(true),
                    MenuItem::new("Delete").separated(true),
                ],
            ),
            volume: Slider::new(0.0..=100.0).step(5.0).value(40.0),
            split: SplitPane::new()
                .ratio(0.35)
                .min_first(80.0)
                .min_second(120.0),
            log: String::from("Nothing yet"),
        };
        gallery.reload();
        gallery
    }

    /// Keeps the last good stylesheet if the new one fails, so a typo
    /// while editing does not blank the window.
    fn reload(&mut self) {
        match Stylesheet::from_trongo_file(&self.path) {
            Ok(sheet) => {
                self.sheet = sheet.into();
                self.error = None;
            }
            Err(e) => self.error = Some(e.to_string()),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        keyboard::listen().filter_map(|event| match event {
            keyboard::Event::KeyPressed { key, .. } => {
                durable_ice::iced::key(&key).map(Message::Key)
            }
            _ => None,
        })
    }

    fn update(&mut self, message: Message) {
        let change = match message {
            Message::Increment => {
                self.count += 1;
                return;
            }
            Message::Reset => {
                self.count = 0;
                return;
            }
            Message::Reload => return self.reload(),
            Message::Key(key) => match self.tabs.on_key(key) {
                Some(intent) => self.tabs.apply(intent).map(|c| format!("{c:?}")),
                None => None,
            },
            Message::Tabs(i) => self.tabs.apply(i).map(|c| format!("tabs: {c:?}")),
            Message::Checkbox(i) => self.checkbox.apply(i).map(|c| format!("checkbox: {c:?}")),
            Message::Toggle(i) => self.toggle.apply(i).map(|c| format!("toggle: {c:?}")),
            Message::Name(i) => self.name.apply(i).map(|c| format!("name: {c:?}")),
            Message::Radio(i) => self.radio.apply(i).map(|c| format!("radio: {c:?}")),
            Message::Select(i) => self.select.apply(i).map(|c| format!("select: {c:?}")),
            Message::Menu(i) => self.menu.apply(i).map(|c| match c {
                menu::Change::Activated(i) => format!("menu: {}", self.menu.items[i].label),
                c => format!("menu: {c:?}"),
            }),
            Message::Volume(i) => self.volume.apply(i).map(|c| format!("volume: {c:?}")),
            Message::Split(i) => self.split.apply(i).map(|c| format!("split: {c:?}")),
        };
        if let Some(change) = change {
            self.log = change;
        }
    }

    /// Every layout, each driven entirely by the stylesheet: the
    /// containers below name only a variant, and `gallery.trongo` says how
    /// that variant arranges its children.
    fn layouts(&self) -> Element<'_, Message> {
        let s = &self.sheet;
        let cell = |label: &'static str| container(s, text(label)).variant("cell");

        column![
            text("split-x: equal columns"),
            container(s, cell("One"))
                .push(cell("Two"))
                .push(cell("Three"))
                .variant("split-x")
                .width(Length::Fill),
            text("split-y: equal rows"),
            container(s, cell("Top"))
                .push(cell("Middle"))
                .push(cell("Bottom"))
                .variant("split-y")
                .width(Length::Fill)
                .height(150),
            text("flex: space-between, centered"),
            container(s, text("Toolbar"))
                .push(
                    button(s, "Save")
                        .variant("primary")
                        .on_press(Message::Increment)
                )
                .variant("toolbar")
                .width(Length::Fill),
            text("flex: grow 0, 1 and 2"),
            container(s, cell("fixed"))
                .push(cell("grow 1"))
                .push(cell("grow 2"))
                .variant("flex-grow")
                .width(Length::Fill),
            text("split pane: drag the divider, or click it and use the arrows"),
            split_pane(s, &self.split, cell("Sidebar"), cell("Editor"))
                .on_intent(Message::Split)
                .height(80),
        ]
        .spacing(10)
        .into()
    }

    fn view(&self) -> Element<'_, Message> {
        let s = &self.sheet;

        let panel: Element<'_, Message> = match self.tabs.selected {
            0 => column![
                row![
                    button(s, "Increment").on_press(Message::Increment),
                    button(s, "Save")
                        .variant("primary")
                        .on_press(Message::Increment),
                    button(s, "Reset")
                        .variant("danger")
                        .on_press_maybe((self.count > 0).then_some(Message::Reset)),
                    button(s, "Ghost")
                        .variant("ghost")
                        .on_press(Message::Increment),
                    button(s, "Disabled"),
                ]
                .spacing(8),
                text(format!("Pressed {} times", self.count)),
            ]
            .spacing(16)
            .into(),
            1 => column![
                text_input(s, &self.name).on_intent(Message::Name),
                checkbox(s, &self.checkbox).on_intent(Message::Checkbox),
                toggle(s, &self.toggle).on_intent(Message::Toggle),
                row![
                    text("Volume"),
                    slider(s, &self.volume).on_intent(Message::Volume),
                    text(format!("{:.0}", self.volume.value)).width(32),
                ]
                .spacing(12)
                .align_y(iced::Center),
            ]
            .spacing(16)
            .into(),
            3 => column![
                radio_group(s, &self.radio).on_intent(Message::Radio),
                select(s, &self.select).on_intent(Message::Select),
                menu(s, &self.menu)
                    .min_width(160.0)
                    .on_intent(Message::Menu),
            ]
            .spacing(16)
            .into(),
            _ => self.layouts(),
        };

        let status = match &self.error {
            Some(e) => text(format!("Stylesheet error: {e}")),
            None => text(format!("Last change: {}", self.log)),
        };

        let page = column![
            text("durable-ice").size(24),
            tabs(s, &self.tabs).on_intent(Message::Tabs),
            container(s, panel).variant("panel").width(520),
            status,
            button(s, "Reload stylesheet")
                .variant("ghost")
                .on_press(Message::Reload),
        ]
        .spacing(16);

        container(s, page)
            .variant("page")
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }
}
