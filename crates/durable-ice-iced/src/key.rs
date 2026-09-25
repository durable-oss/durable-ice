//! iced key events to [`durable_ice_core::Key`].

use durable_ice_core::Key;
use iced::keyboard::{self, key::Named};

/// The [`Key`] an iced key is, if it is one headless components use.
///
/// Apps feed this from a keyboard subscription and hand the result to the
/// focused component's key handler.
///
/// # Examples
///
/// ```
/// use iced::keyboard::{Key as IcedKey, key::Named};
/// use durable_ice_core::Key;
/// assert_eq!(durable_ice_iced::key(&IcedKey::Named(Named::ArrowLeft)), Some(Key::ArrowLeft));
/// assert_eq!(durable_ice_iced::key(&IcedKey::Character(" ".into())), Some(Key::Space));
/// assert_eq!(durable_ice_iced::key(&IcedKey::Character("a".into())), None);
/// ```
pub fn key(key: &keyboard::Key) -> Option<Key> {
    match key {
        keyboard::Key::Named(named) => Some(match named {
            Named::ArrowUp => Key::ArrowUp,
            Named::ArrowDown => Key::ArrowDown,
            Named::ArrowLeft => Key::ArrowLeft,
            Named::ArrowRight => Key::ArrowRight,
            Named::Home => Key::Home,
            Named::End => Key::End,
            Named::PageUp => Key::PageUp,
            Named::PageDown => Key::PageDown,
            Named::Enter => Key::Enter,
            Named::Space => Key::Space,
            Named::Escape => Key::Escape,
            _ => return None,
        }),
        // Some platforms report the space bar as a character.
        keyboard::Key::Character(c) if c.as_str() == " " => Some(Key::Space),
        _ => None,
    }
}
