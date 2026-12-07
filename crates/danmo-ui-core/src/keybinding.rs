//! Keyboard shortcuts shared by menus, tooltips and the command palette.
//!
//! The design system uses one "command" modifier: ⌘ on macOS, Ctrl elsewhere.
//! Parse `Ctrl+K`, `Cmd+K` and `Mod+K` interchangeably; they all mean that
//! platform modifier.

use std::fmt;
use std::str::FromStr;

use egui::{Context, InputState, Key, Modifiers};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Keybinding {
    pub command: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: Key,
}

impl Keybinding {
    pub const fn key(key: Key) -> Self {
        Self {
            command: false,
            alt: false,
            shift: false,
            key,
        }
    }

    pub const fn command(mut self) -> Self {
        self.command = true;
        self
    }

    pub const fn alt(mut self) -> Self {
        self.alt = true;
        self
    }

    pub const fn shift(mut self) -> Self {
        self.shift = true;
        self
    }

    /// egui modifiers for this binding.
    pub fn modifiers(self) -> Modifiers {
        Modifiers {
            command: self.command,
            alt: self.alt,
            shift: self.shift,
            ..Default::default()
        }
    }

    pub fn matches_input(self, input: &InputState) -> bool {
        if !input.key_pressed(self.key) {
            return false;
        }
        input.modifiers.matches_exact(self.modifiers())
    }

    /// Consume the binding from the current input state (so she can win over
    /// text fields and nested widgets).
    pub fn consume(self, ctx: &Context) -> bool {
        ctx.input_mut(|i| i.consume_key(self.modifiers(), self.key))
    }

    pub fn display(self, platform: Platform) -> String {
        let key = key_label(self.key);
        match platform {
            Platform::Mac => {
                let mut out = String::new();
                if self.command {
                    out.push('⌘');
                }
                if self.alt {
                    out.push('⌥');
                }
                if self.shift {
                    out.push('⇧');
                }
                out.push_str(&key);
                out
            }
            Platform::Other => {
                let mut parts = Vec::new();
                if self.command {
                    parts.push("Ctrl");
                }
                if self.alt {
                    parts.push("Alt");
                }
                if self.shift {
                    parts.push("Shift");
                }
                parts.push(&key);
                parts.join("+")
            }
        }
    }

    pub fn current_platform(self) -> String {
        self.display(Platform::current())
    }
}

impl fmt::Display for Keybinding {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.current_platform())
    }
}

impl FromStr for Keybinding {
    type Err = KeybindingError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let text = text.trim();
        if text.is_empty() {
            return Err(KeybindingError::Empty);
        }
        let mut binding = Self {
            command: false,
            alt: false,
            shift: false,
            key: Key::Space,
        };
        let mut saw_key = false;
        for raw in text.split('+') {
            let token = raw.trim();
            if token.is_empty() {
                return Err(KeybindingError::EmptyPart);
            }
            match token.to_ascii_lowercase().as_str() {
                "cmd" | "command" | "ctrl" | "control" | "mod" | "meta" | "super" => {
                    binding.command = true;
                }
                "alt" | "option" | "opt" => binding.alt = true,
                "shift" => binding.shift = true,
                other => {
                    if saw_key {
                        return Err(KeybindingError::MultipleKeys(other.to_owned()));
                    }
                    binding.key = parse_key(other)
                        .ok_or_else(|| KeybindingError::UnknownKey(other.to_owned()))?;
                    saw_key = true;
                }
            }
        }
        if !saw_key {
            return Err(KeybindingError::MissingKey);
        }
        Ok(binding)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeybindingError {
    Empty,
    EmptyPart,
    MissingKey,
    MultipleKeys(String),
    UnknownKey(String),
}

impl fmt::Display for KeybindingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("shortcut is empty"),
            Self::EmptyPart => f.write_str("shortcut contains an empty part"),
            Self::MissingKey => f.write_str("shortcut has modifiers but no key"),
            Self::MultipleKeys(key) => write!(f, "shortcut has more than one key: {key}"),
            Self::UnknownKey(key) => write!(f, "unknown key: {key}"),
        }
    }
}

impl std::error::Error for KeybindingError {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Platform {
    Mac,
    #[default]
    Other,
}

impl Platform {
    pub const fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::Mac
        } else {
            Self::Other
        }
    }
}

fn parse_key(token: &str) -> Option<Key> {
    let upper = token.to_ascii_uppercase();
    let key = match upper.as_str() {
        "ENTER" | "RETURN" => Key::Enter,
        "ESC" | "ESCAPE" => Key::Escape,
        "TAB" => Key::Tab,
        "SPACE" => Key::Space,
        "BACKSPACE" => Key::Backspace,
        "DELETE" | "DEL" => Key::Delete,
        "INSERT" | "INS" => Key::Insert,
        "HOME" => Key::Home,
        "END" => Key::End,
        "PAGEUP" | "PGUP" => Key::PageUp,
        "PAGEDOWN" | "PGDN" => Key::PageDown,
        "UP" | "ARROWUP" => Key::ArrowUp,
        "DOWN" | "ARROWDOWN" => Key::ArrowDown,
        "LEFT" | "ARROWLEFT" => Key::ArrowLeft,
        "RIGHT" | "ARROWRIGHT" => Key::ArrowRight,
        "SLASH" | "/" => Key::Slash,
        "BACKSLASH" | "\\" => Key::Backslash,
        "COMMA" | "," => Key::Comma,
        "PERIOD" | "DOT" | "." => Key::Period,
        "PLUS" => Key::Plus,
        "MINUS" | "DASH" | "-" => Key::Minus,
        "EQUALS" | "EQUAL" | "=" => Key::Equals,
        "SEMICOLON" | ";" => Key::Semicolon,
        "QUOTE" | "'" => Key::Quote,
        "BACKTICK" | "GRAVE" | "`" => Key::Backtick,
        "OPENBRACKET" | "LBRACKET" | "[" => Key::OpenBracket,
        "CLOSEBRACKET" | "RBRACKET" | "]" => Key::CloseBracket,
        _ => {
            if let Some(rest) = upper.strip_prefix('F') {
                if let Ok(n) = rest.parse::<u8>() {
                    return f_key(n);
                }
            }
            let mut chars = upper.chars();
            if let (Some(ch), None) = (chars.next(), chars.next()) {
                if ch.is_ascii_alphabetic() {
                    return letter_key(ch);
                }
                if ch.is_ascii_digit() {
                    return digit_key(ch);
                }
            }
            return None;
        }
    };
    Some(key)
}

fn f_key(n: u8) -> Option<Key> {
    Some(match n {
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
        _ => return None,
    })
}

fn letter_key(ch: char) -> Option<Key> {
    Some(match ch {
        'A' => Key::A,
        'B' => Key::B,
        'C' => Key::C,
        'D' => Key::D,
        'E' => Key::E,
        'F' => Key::F,
        'G' => Key::G,
        'H' => Key::H,
        'I' => Key::I,
        'J' => Key::J,
        'K' => Key::K,
        'L' => Key::L,
        'M' => Key::M,
        'N' => Key::N,
        'O' => Key::O,
        'P' => Key::P,
        'Q' => Key::Q,
        'R' => Key::R,
        'S' => Key::S,
        'T' => Key::T,
        'U' => Key::U,
        'V' => Key::V,
        'W' => Key::W,
        'X' => Key::X,
        'Y' => Key::Y,
        'Z' => Key::Z,
        _ => return None,
    })
}

fn digit_key(ch: char) -> Option<Key> {
    Some(match ch {
        '0' => Key::Num0,
        '1' => Key::Num1,
        '2' => Key::Num2,
        '3' => Key::Num3,
        '4' => Key::Num4,
        '5' => Key::Num5,
        '6' => Key::Num6,
        '7' => Key::Num7,
        '8' => Key::Num8,
        '9' => Key::Num9,
        _ => return None,
    })
}

fn key_label(key: Key) -> String {
    match key {
        Key::Enter => "Enter".into(),
        Key::Escape => "Esc".into(),
        Key::Tab => "Tab".into(),
        Key::Space => "Space".into(),
        Key::Backspace => "Backspace".into(),
        Key::Delete => "Del".into(),
        Key::Insert => "Ins".into(),
        Key::Home => "Home".into(),
        Key::End => "End".into(),
        Key::PageUp => "PgUp".into(),
        Key::PageDown => "PgDn".into(),
        Key::ArrowUp => "↑".into(),
        Key::ArrowDown => "↓".into(),
        Key::ArrowLeft => "←".into(),
        Key::ArrowRight => "→".into(),
        Key::Slash => "/".into(),
        Key::Backslash => "\\".into(),
        Key::Comma => ",".into(),
        Key::Period => ".".into(),
        Key::Plus => "+".into(),
        Key::Minus => "-".into(),
        Key::Equals => "=".into(),
        Key::Semicolon => ";".into(),
        Key::Quote => "'".into(),
        Key::Backtick => "`".into(),
        Key::OpenBracket => "[".into(),
        Key::CloseBracket => "]".into(),
        Key::Num0 => "0".into(),
        Key::Num1 => "1".into(),
        Key::Num2 => "2".into(),
        Key::Num3 => "3".into(),
        Key::Num4 => "4".into(),
        Key::Num5 => "5".into(),
        Key::Num6 => "6".into(),
        Key::Num7 => "7".into(),
        Key::Num8 => "8".into(),
        Key::Num9 => "9".into(),
        Key::A => "A".into(),
        Key::B => "B".into(),
        Key::C => "C".into(),
        Key::D => "D".into(),
        Key::E => "E".into(),
        Key::F => "F".into(),
        Key::G => "G".into(),
        Key::H => "H".into(),
        Key::I => "I".into(),
        Key::J => "J".into(),
        Key::K => "K".into(),
        Key::L => "L".into(),
        Key::M => "M".into(),
        Key::N => "N".into(),
        Key::O => "O".into(),
        Key::P => "P".into(),
        Key::Q => "Q".into(),
        Key::R => "R".into(),
        Key::S => "S".into(),
        Key::T => "T".into(),
        Key::U => "U".into(),
        Key::V => "V".into(),
        Key::W => "W".into(),
        Key::X => "X".into(),
        Key::Y => "Y".into(),
        Key::Z => "Z".into(),
        other => format!("{other:?}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_command_shortcut() {
        let kb: Keybinding = "Cmd+Shift+P".parse().unwrap();
        assert_eq!(kb, Keybinding::key(Key::P).command().shift());
    }

    #[test]
    fn ctrl_and_mod_mean_the_same() {
        let a: Keybinding = "Ctrl+K".parse().unwrap();
        let b: Keybinding = "Mod+K".parse().unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn formats_for_each_platform() {
        let kb: Keybinding = "Cmd+Shift+P".parse().unwrap();
        assert_eq!(kb.display(Platform::Mac), "⌘⇧P");
        assert_eq!(kb.display(Platform::Other), "Ctrl+Shift+P");
    }

    #[test]
    fn rejects_bad_shortcuts() {
        assert_eq!("".parse::<Keybinding>(), Err(KeybindingError::Empty));
        assert_eq!(
            "Cmd+".parse::<Keybinding>(),
            Err(KeybindingError::EmptyPart)
        );
        assert_eq!(
            "Cmd".parse::<Keybinding>(),
            Err(KeybindingError::MissingKey)
        );
        assert!("Cmd+K+J".parse::<Keybinding>().is_err());
        assert!("Cmd+Nope".parse::<Keybinding>().is_err());
    }

    #[test]
    fn parses_function_and_punctuation_keys() {
        assert_eq!("F5".parse::<Keybinding>().unwrap().key, Key::F5);
        assert_eq!("Cmd+/".parse::<Keybinding>().unwrap().key, Key::Slash);
        assert_eq!("Cmd+[".parse::<Keybinding>().unwrap().key, Key::OpenBracket);
    }
}
