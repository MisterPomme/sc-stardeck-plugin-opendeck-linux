//! What a press does on key types with no press meaning of their own: a game action or a shortcut.

use serde_json::Value;

use crate::style;

pub mod keys {
    pub const PRESS_KIND: &str = "press_kind";
    pub const PRESS_ACTION: &str = "press_action";
    pub const PRESS_KEYS: &str = "press_keys";
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PressSettings {
    pub kind: Option<String>,
    pub action: Option<String>,
    pub keys: Option<String>,
}

impl PressSettings {
    #[must_use]
    pub fn from_settings(settings: &Value) -> Self {
        let owned = |key: &str| style::text(settings, key).map(str::to_owned);
        Self {
            kind: owned(keys::PRESS_KIND),
            action: owned(keys::PRESS_ACTION),
            keys: owned(keys::PRESS_KEYS),
        }
    }

    #[must_use]
    pub fn action(&self) -> PressAction {
        let game = || self.action.clone().map(PressAction::Game);
        let keys = || {
            self.keys
                .as_deref()
                .map(|text| match Shortcut::parse(text) {
                    Ok(shortcut) => PressAction::Keys(shortcut),
                    Err(error) => PressAction::Invalid(error),
                })
        };
        let chosen = match self.kind.as_deref() {
            Some("game") => game(),
            Some("keys") => keys(),
            Some("none") => None,
            _ => game().or_else(keys),
        };
        chosen.unwrap_or(PressAction::Nothing)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PressAction {
    Nothing,
    Game(String),
    Keys(Shortcut),
    Invalid(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stroke {
    Scan(u16),
    Extended(Extended),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extended {
    Up,
    Down,
    Left,
    Right,
    Insert,
    Delete,
    Home,
    End,
    PageUp,
    PageDown,
    RightCtrl,
    RightAlt,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shortcut {
    pub modifiers: Vec<Stroke>,
    pub key: Stroke,
}

impl Shortcut {
    /// `Ctrl+Shift+F5`, `Alt+1`, `F`, `Num7`, `Ctrl+Up`. Case-insensitive; spaces ignored.
    pub fn parse(text: &str) -> Result<Self, String> {
        let parts: Vec<&str> = text
            .split('+')
            .map(str::trim)
            .filter(|part| !part.is_empty())
            .collect();
        // A bare `+` is the plus key; `Ctrl++` is Ctrl and plus.
        let parts: Vec<&str> = if text.trim().ends_with("++") || text.trim() == "+" {
            let mut parts = parts;
            parts.push("+");
            parts
        } else {
            parts
        };
        let Some((last, modifiers)) = parts.split_last() else {
            return Err("the shortcut is empty".to_owned());
        };
        let modifiers = modifiers
            .iter()
            .map(|name| {
                stroke(name)
                    .filter(|_| is_modifier(name))
                    .ok_or_else(|| format!("`{name}` is not a modifier (Ctrl, Shift or Alt)"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        let key = stroke(last).ok_or_else(|| format!("`{last}` is not a key this plugin knows"))?;
        Ok(Self { modifiers, key })
    }
}

fn is_modifier(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "ctrl"
            | "control"
            | "lctrl"
            | "rctrl"
            | "shift"
            | "lshift"
            | "rshift"
            | "alt"
            | "lalt"
            | "ralt"
    )
}

fn stroke(name: &str) -> Option<Stroke> {
    use Stroke::{Extended as X, Scan};
    let lower = name.to_ascii_lowercase();
    let scan = |code: u16| Some(Scan(code));

    if lower.len() == 1 {
        let ch = lower.as_bytes()[0];
        let rows: [(&[u8], u16); 3] = [
            (b"qwertyuiop", 0x10),
            (b"asdfghjkl", 0x1e),
            (b"zxcvbnm", 0x2c),
        ];
        for (row, first) in rows {
            if let Some(index) = row.iter().position(|&c| c == ch) {
                return scan(first + u16::try_from(index).ok()?);
            }
        }
        if ch.is_ascii_digit() {
            return scan(if ch == b'0' {
                0x0b
            } else {
                0x01 + u16::from(ch - b'0')
            });
        }
    }
    if let Some(number) = lower.strip_prefix('f').and_then(|n| n.parse::<u16>().ok()) {
        return match number {
            1..=10 => scan(0x3a + number),
            11 => scan(0x57),
            12 => scan(0x58),
            13..=23 => scan(0x64 + (number - 13)),
            24 => scan(0x76),
            _ => None,
        };
    }
    if let Some(rest) = lower.strip_prefix("num") {
        return match rest {
            "0" => scan(0x52),
            "1" => scan(0x4f),
            "2" => scan(0x50),
            "3" => scan(0x51),
            "4" => scan(0x4b),
            "5" => scan(0x4c),
            "6" => scan(0x4d),
            "7" => scan(0x47),
            "8" => scan(0x48),
            "9" => scan(0x49),
            "add" | "plus" | "+" => scan(0x4e),
            "sub" | "minus" | "-" => scan(0x4a),
            "mul" | "*" => scan(0x37),
            "div" | "/" => scan(0x35),
            "dot" | "decimal" | "." => scan(0x53),
            "lock" => scan(0x45),
            _ => None,
        };
    }
    match lower.as_str() {
        "esc" | "escape" => scan(0x01),
        "-" | "minus" => scan(0x0c),
        "=" | "equals" | "+" | "plus" => scan(0x0d),
        "backspace" => scan(0x0e),
        "tab" => scan(0x0f),
        "[" => scan(0x1a),
        "]" => scan(0x1b),
        "enter" | "return" => scan(0x1c),
        "ctrl" | "control" | "lctrl" => scan(0x1d),
        ";" => scan(0x27),
        "'" => scan(0x28),
        "`" | "grave" => scan(0x29),
        "shift" | "lshift" => scan(0x2a),
        "\\" => scan(0x2b),
        "," => scan(0x33),
        "." => scan(0x34),
        "/" => scan(0x35),
        "rshift" => scan(0x36),
        "alt" | "lalt" => scan(0x38),
        "space" => scan(0x39),
        "capslock" => scan(0x3a),
        "scrolllock" => scan(0x46),
        "up" => Some(X(Extended::Up)),
        "down" => Some(X(Extended::Down)),
        "left" => Some(X(Extended::Left)),
        "right" => Some(X(Extended::Right)),
        "insert" | "ins" => Some(X(Extended::Insert)),
        "delete" | "del" => Some(X(Extended::Delete)),
        "home" => Some(X(Extended::Home)),
        "end" => Some(X(Extended::End)),
        "pageup" | "pgup" => Some(X(Extended::PageUp)),
        "pagedown" | "pgdn" => Some(X(Extended::PageDown)),
        "rctrl" => Some(X(Extended::RightCtrl)),
        "ralt" => Some(X(Extended::RightAlt)),
        _ => None,
    }
}

pub const HOLD_MS: u64 = 60;

/// Send `shortcut`. Blocks for about [`HOLD_MS`]; call it off the event loop.
#[cfg(windows)]
pub fn send(shortcut: &Shortcut) -> Result<(), String> {
    use enigo::{Direction, Enigo, Key, Keyboard, Settings};

    let mut enigo = Enigo::new(&Settings::default()).map_err(|error| error.to_string())?;
    let mut stroke = |stroke: Stroke, direction: Direction| -> Result<(), String> {
        match stroke {
            Stroke::Scan(code) => enigo.raw(code, direction),
            Stroke::Extended(key) => enigo.key(
                match key {
                    Extended::Up => Key::UpArrow,
                    Extended::Down => Key::DownArrow,
                    Extended::Left => Key::LeftArrow,
                    Extended::Right => Key::RightArrow,
                    Extended::Insert => Key::Insert,
                    Extended::Delete => Key::Delete,
                    Extended::Home => Key::Home,
                    Extended::End => Key::End,
                    Extended::PageUp => Key::PageUp,
                    Extended::PageDown => Key::PageDown,
                    Extended::RightCtrl => Key::RControl,
                    Extended::RightAlt => Key::RMenu,
                },
                direction,
            ),
        }
        .map_err(|error| error.to_string())
    };

    for &modifier in &shortcut.modifiers {
        stroke(modifier, Direction::Press)?;
    }
    let result = stroke(shortcut.key, Direction::Press).and_then(|()| {
        std::thread::sleep(std::time::Duration::from_millis(HOLD_MS));
        stroke(shortcut.key, Direction::Release)
    });
    // Modifiers come up whatever happened to the key, or they would stay held down.
    for &modifier in shortcut.modifiers.iter().rev() {
        let _ = stroke(modifier, Direction::Release);
    }
    result
}

/// Translates a parsed shortcut stroke to an X11 key on Linux.
///
/// `Shortcut` stores Windows Set 1 scan codes (the layout-independent form Windows raw input
/// takes). Linux takes keysyms through enigo; letters, digits and symbols go through
/// `Key::Unicode`, which resolves them in the active X11 keymap (so held Shift applies normally).
#[cfg(target_os = "linux")]
fn linux_key(stroke: Stroke) -> Result<enigo::Key, String> {
    use enigo::Key;

    let f_key = |number: u16| -> Option<Key> {
        Some(match number {
            1 => Key::F1,
            2 => Key::F2,
            3 => Key::F3,
            4 => Key::F4,
            5 => Key::F5,
            6 => Key::F6,
            7 => Key::F7,
            8 => Key::F8,
            9 => Key::F9,
            10 => Key::F10,
            11 => Key::F11,
            12 => Key::F12,
            13 => Key::F13,
            14 => Key::F14,
            15 => Key::F15,
            16 => Key::F16,
            17 => Key::F17,
            18 => Key::F18,
            19 => Key::F19,
            20 => Key::F20,
            21 => Key::F21,
            22 => Key::F22,
            23 => Key::F23,
            24 => Key::F24,
            _ => return None,
        })
    };

    let key = match stroke {
        Stroke::Extended(extended) => match extended {
            Extended::Up => Key::UpArrow,
            Extended::Down => Key::DownArrow,
            Extended::Left => Key::LeftArrow,
            Extended::Right => Key::RightArrow,
            Extended::Insert => Key::Insert,
            Extended::Delete => Key::Delete,
            Extended::Home => Key::Home,
            Extended::End => Key::End,
            Extended::PageUp => Key::PageUp,
            Extended::PageDown => Key::PageDown,
            Extended::RightCtrl => Key::RControl,
            // X11 keysym XK_Alt_R; enigo has no portable right-Alt variant.
            Extended::RightAlt => Key::Other(0xffea),
        },
        Stroke::Scan(code) => match code {
            0x01 => Key::Escape,
            0x02..=0x0a => Key::Unicode((b'1' + u8::try_from(code - 0x02).unwrap()) as char),
            0x0b => Key::Unicode('0'),
            0x0c => Key::Unicode('-'),
            0x0d => Key::Unicode('='),
            0x0e => Key::Backspace,
            0x0f => Key::Tab,
            0x10..=0x19 => Key::Unicode(b"qwertyuiop"[usize::from(code - 0x10)] as char),
            0x1a => Key::Unicode('['),
            0x1b => Key::Unicode(']'),
            0x1c => Key::Return,
            0x1d => Key::Control,
            0x1e..=0x26 => Key::Unicode(b"asdfghjkl"[usize::from(code - 0x1e)] as char),
            0x27 => Key::Unicode(';'),
            0x28 => Key::Unicode('\''),
            0x29 => Key::Unicode('`'),
            0x2a => Key::Shift,
            0x2b => Key::Other(0x5c), // backslash: enigo's Unicode path drops it on X11; the keysym lands
            0x2c..=0x32 => Key::Unicode(b"zxcvbnm"[usize::from(code - 0x2c)] as char),
            0x33 => Key::Unicode(','),
            0x34 => Key::Unicode('.'),
            0x35 => Key::Unicode('/'),
            0x36 => Key::RShift,
            0x37 => Key::Multiply,
            0x38 => Key::Alt,
            0x39 => Key::Space,
            0x3a => Key::CapsLock,
            0x3b..=0x44 => f_key(code - 0x3a).ok_or_else(|| unsupported(code))?,
            0x45 => Key::Numlock,
            0x46 => Key::ScrollLock,
            0x47 => Key::Numpad7,
            0x48 => Key::Numpad8,
            0x49 => Key::Numpad9,
            0x4a => Key::Subtract,
            0x4b => Key::Numpad4,
            0x4c => Key::Numpad5,
            0x4d => Key::Numpad6,
            0x4e => Key::Add,
            0x4f => Key::Numpad1,
            0x50 => Key::Numpad2,
            0x51 => Key::Numpad3,
            0x52 => Key::Numpad0,
            0x53 => Key::Decimal,
            0x57 => Key::F11,
            0x58 => Key::F12,
            0x64..=0x6e => f_key(13 + (code - 0x64)).ok_or_else(|| unsupported(code))?,
            0x76 => Key::F24,
            _ => return Err(unsupported(code)),
        },
    };
    Ok(key)
}

#[cfg(target_os = "linux")]
fn unsupported(code: u16) -> String {
    format!("scan code 0x{code:02x} is not supported on Linux")
}

/// Send `shortcut`. Blocks for about [`HOLD_MS`]; call it off the event loop.
///
/// Linux uses enigo's X11/XTest backend (which also reaches XWayland apps); the game must have
/// focus for the shortcut to land, exactly as on Windows.
#[cfg(target_os = "linux")]
pub fn send(shortcut: &Shortcut) -> Result<(), String> {
    use enigo::{Direction, Enigo, Keyboard, Settings};

    let mut enigo = Enigo::new(&Settings::default()).map_err(|error| error.to_string())?;
    let mut stroke = |stroke: Stroke, direction: Direction| -> Result<(), String> {
        enigo
            .key(linux_key(stroke)?, direction)
            .map_err(|error| error.to_string())
    };

    for &modifier in &shortcut.modifiers {
        stroke(modifier, Direction::Press)?;
    }
    let result = stroke(shortcut.key, Direction::Press).and_then(|()| {
        std::thread::sleep(std::time::Duration::from_millis(HOLD_MS));
        stroke(shortcut.key, Direction::Release)
    });
    // Modifiers come up whatever happened to the key, or they would stay held down.
    for &modifier in shortcut.modifiers.iter().rev() {
        let _ = stroke(modifier, Direction::Release);
    }
    result
}

#[cfg(not(any(windows, target_os = "linux")))]
pub fn send(_shortcut: &Shortcut) -> Result<(), String> {
    Err("keyboard shortcuts are only sent on Windows and Linux".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn shortcuts_parse_to_scan_codes() {
        let shortcut = Shortcut::parse("Ctrl+Shift+F5").expect("parses");
        assert_eq!(shortcut.modifiers, [Stroke::Scan(0x1d), Stroke::Scan(0x2a)]);
        assert_eq!(shortcut.key, Stroke::Scan(0x3f));

        for (text, key) in [
            ("a", Stroke::Scan(0x1e)),
            ("Q", Stroke::Scan(0x10)),
            ("m", Stroke::Scan(0x32)),
            ("1", Stroke::Scan(0x02)),
            ("0", Stroke::Scan(0x0b)),
            ("F11", Stroke::Scan(0x57)),
            ("F13", Stroke::Scan(0x64)),
            ("Num7", Stroke::Scan(0x47)),
            ("space", Stroke::Scan(0x39)),
            ("Up", Stroke::Extended(Extended::Up)),
            ("PgDn", Stroke::Extended(Extended::PageDown)),
        ] {
            assert_eq!(Shortcut::parse(text).expect(text).key, key, "{text}");
        }
        assert_eq!(
            Shortcut::parse(" alt + 1 ")
                .expect("spaces are fine")
                .modifiers,
            [Stroke::Scan(0x38)]
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn every_parsed_shortcut_maps_to_a_linux_key() {
        for text in [
            "Ctrl+Shift+F5",
            "Alt+1",
            "F",
            "Num7",
            "Ctrl+Up",
            "Ctrl++",
            "Ctrl+Alt+Delete",
            "F24",
            "Num0",
            "PgDn",
            "RAlt+Space",
        ] {
            let shortcut = Shortcut::parse(text).unwrap_or_else(|error| panic!("{text}: {error}"));
            linux_key(shortcut.key).unwrap_or_else(|error| panic!("{text}: {error}"));
            for modifier in shortcut.modifiers {
                linux_key(modifier).unwrap_or_else(|error| panic!("{text}: {error}"));
            }
        }
    }

    #[test]
    fn nonsense_is_refused_with_a_reason() {
        assert!(Shortcut::parse("").is_err());
        assert!(Shortcut::parse("Ctrl+Banana").is_err());
        assert!(Shortcut::parse("F+G").is_err(), "F is not a modifier");
        assert!(Shortcut::parse("F25").is_err());
    }

    #[test]
    fn the_kind_picks_and_absent_kind_infers() {
        let action = |settings| PressSettings::from_settings(&settings).action();
        assert_eq!(action(json!({})), PressAction::Nothing);
        assert_eq!(
            action(json!({ "press_action": "v_lights" })),
            PressAction::Game("v_lights".to_owned())
        );
        assert!(matches!(
            action(json!({ "press_keys": "F5" })),
            PressAction::Keys(_)
        ));
        assert!(matches!(
            action(json!({ "press_kind": "keys", "press_action": "v_lights", "press_keys": "F5" })),
            PressAction::Keys(_)
        ));
        assert_eq!(
            action(json!({ "press_kind": "none", "press_action": "v_lights" })),
            PressAction::Nothing
        );
        assert!(matches!(
            action(json!({ "press_kind": "keys", "press_keys": "Ctrl+Banana" })),
            PressAction::Invalid(_)
        ));
    }
}

#[cfg(test)]
mod debug_tests {
    use super::*;

    #[test]
    fn backslash_parse_and_send() {
        let s = Shortcut::parse("\\").expect("parse");
        #[cfg(target_os = "linux")]
        {
            send(&s).expect("send");
        }
    }
}
