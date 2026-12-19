//! The remote's buttons and the action each one runs.
//!
//! relinkd reads the key map from `~/.config/relink/keys.json` and
//! relink-settings writes it, both through this crate, so they always agree
//! on the format. A button the file leaves out keeps its default action.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

/// The RC003's buttons, in the order they sit on the remote (top to bottom,
/// left to right).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Button {
    Power,
    Voice,
    Up,
    Left,
    Ok,
    Right,
    Down,
    Back,
    VolumeUp,
    Home,
    VolumeDown,
    Menu,
    Tv,
}

impl Button {
    pub const ALL: [Button; 13] = [
        Button::Power,
        Button::Voice,
        Button::Up,
        Button::Left,
        Button::Ok,
        Button::Right,
        Button::Down,
        Button::Back,
        Button::VolumeUp,
        Button::Home,
        Button::VolumeDown,
        Button::Menu,
        Button::Tv,
    ];

    /// The Linux input event code the remote sends (docs/hardware-log.md, M3d).
    pub fn code(self) -> u16 {
        match self {
            Button::Power => 116,
            Button::Voice => 63,
            Button::Up => 103,
            Button::Down => 108,
            Button::Left => 105,
            Button::Right => 106,
            Button::Ok => 28,
            Button::Back => 158,
            Button::Home => 102,
            Button::Menu => 127,
            Button::VolumeUp => 115,
            Button::VolumeDown => 114,
            Button::Tv => 41,
        }
    }

    pub fn from_code(code: u16) -> Option<Button> {
        Button::ALL.into_iter().find(|button| button.code() == code)
    }

    /// The voice key always dictates; every other button can be changed.
    pub fn configurable(self) -> bool {
        self != Button::Voice
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Modifier {
    Ctrl,
    Shift,
    Alt,
    Super,
}

impl Modifier {
    pub const ALL: [Modifier; 4] = [Modifier::Ctrl, Modifier::Shift, Modifier::Alt, Modifier::Super];

    /// The name Hyprland's `send_key_state` expects.
    pub fn hyprland(self) -> &'static str {
        match self {
            Modifier::Ctrl => "CTRL",
            Modifier::Shift => "SHIFT",
            Modifier::Alt => "ALT",
            Modifier::Super => "SUPER",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum Action {
    None,
    /// Press `key` (an XKB key name such as `Return` or `c`) with `mods` held,
    /// in the focused window.
    Key {
        key: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        mods: Vec<Modifier>,
    },
    PreviousAgent,
    NextAgent,
    /// Run with `sh -c`.
    Command { command: String },
    /// Switch between keyboard mode and mouse mode, where the arrows move the
    /// pointer, OK and Back click left and right, and Volume ± scroll.
    MouseMode,
}

/// XKB key names offered for a key action, besides letters and digits.
pub const NAMED_KEYS: &[&str] = &[
    "Return", "Escape", "BackSpace", "Tab", "space", "slash", "Delete", "Up", "Down", "Left", "Right", "Home", "End",
    "Page_Up", "Page_Down", "F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12",
];

/// A key name goes into a Hyprland Lua expression, so only plain names pass.
pub fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    #[serde(flatten)]
    pub action: Action,
    /// Run again while the button is held (the kernel's autorepeat).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub repeat: bool,
}

impl Binding {
    fn new(action: Action, repeat: bool) -> Binding {
        Binding { action, repeat }
    }

    fn key(key: &str, repeat: bool) -> Binding {
        Binding::new(Action::Key { key: key.into(), mods: Vec::new() }, repeat)
    }
}

const VERSION: u32 = 1;

#[derive(Serialize, Deserialize)]
struct File {
    version: u32,
    buttons: BTreeMap<Button, Binding>,
}

/// What every configurable button does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keymap {
    bindings: BTreeMap<Button, Binding>,
}

impl Default for Keymap {
    /// The map relinkd shipped with (docs/relinkd-design.md, decision 2).
    fn default() -> Keymap {
        let bindings = BTreeMap::from([
            (Button::Power, Binding::new(Action::None, false)),
            (Button::Up, Binding::key("Up", true)),
            (Button::Down, Binding::key("Down", true)),
            (Button::Left, Binding::key("Left", true)),
            (Button::Right, Binding::key("Right", true)),
            (Button::Ok, Binding::key("Return", false)),
            (Button::Back, Binding::key("BackSpace", true)),
            (Button::Home, Binding::key("Escape", false)),
            (Button::Menu, Binding::new(Action::None, false)),
            (Button::VolumeUp, Binding::new(Action::PreviousAgent, false)),
            (Button::VolumeDown, Binding::new(Action::NextAgent, false)),
            (Button::Tv, Binding::new(Action::MouseMode, false)),
        ]);
        Keymap { bindings }
    }
}

impl Keymap {
    /// `~/.config/relink/keys.json` (or under `$XDG_CONFIG_HOME`).
    pub fn path() -> PathBuf {
        let config = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".config"));
        config.join("relink/keys.json")
    }

    /// The binding of a configurable button; `None` for the voice key.
    pub fn get(&self, button: Button) -> Option<&Binding> {
        self.bindings.get(&button)
    }

    pub fn set(&mut self, button: Button, binding: Binding) -> Result<()> {
        if !button.configurable() {
            bail!("the voice key always dictates");
        }
        check(button, &binding)?;
        self.bindings.insert(button, binding);
        Ok(())
    }

    /// The defaults when the file does not exist; an error when it is not a
    /// valid key map.
    pub fn load(path: &Path) -> Result<Keymap> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Keymap::default()),
            Err(error) => return Err(error).with_context(|| format!("read {}", path.display())),
        };
        Keymap::parse(&text).with_context(|| format!("{} is not a valid key map", path.display()))
    }

    pub fn parse(text: &str) -> Result<Keymap> {
        let file: File = serde_json::from_str(text)?;
        if file.version != VERSION {
            bail!("version {} is not supported (expected {VERSION})", file.version);
        }
        let mut keymap = Keymap::default();
        for (button, binding) in file.buttons {
            keymap.set(button, binding)?;
        }
        Ok(keymap)
    }

    pub fn to_json(&self) -> String {
        let file = File { version: VERSION, buttons: self.bindings.clone() };
        serde_json::to_string_pretty(&file).expect("a key map always serialises") + "\n"
    }

    /// Writes the whole map, replacing the file in one step so relinkd never
    /// reads half of it.
    pub fn save(&self, path: &Path) -> Result<()> {
        let directory = path.parent().context("key map path has no directory")?;
        std::fs::create_dir_all(directory).with_context(|| format!("create {}", directory.display()))?;
        let temporary = path.with_extension("json.tmp");
        std::fs::write(&temporary, self.to_json()).with_context(|| format!("write {}", temporary.display()))?;
        std::fs::rename(&temporary, path).with_context(|| format!("replace {}", path.display()))
    }
}

fn check(button: Button, binding: &Binding) -> Result<()> {
    match &binding.action {
        Action::Key { key, .. } if !valid_key(key) => {
            bail!("{button:?}: {key:?} is not a key name (letters, digits and _ only)")
        }
        Action::Command { command } if command.trim().is_empty() => bail!("{button:?}: the command is empty"),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_round_trip() {
        let keymap = Keymap::default();
        assert_eq!(Keymap::parse(&keymap.to_json()).unwrap(), keymap);
    }

    #[test]
    fn file_format_is_readable() {
        let json = Keymap::default().to_json();
        assert!(json.contains(r#""back": {
      "action": "key",
      "key": "BackSpace",
      "repeat": true
    }"#), "{json}");
        assert!(json.contains(r#""volume_up": {
      "action": "previous_agent"
    }"#), "{json}");
    }

    #[test]
    fn missing_buttons_keep_defaults() {
        let keymap = Keymap::parse(
            r#"{"version": 1, "buttons": {"tv": {"action": "key", "key": "c", "mods": ["ctrl"]}}}"#,
        )
        .unwrap();
        let tv = keymap.get(Button::Tv).unwrap();
        assert_eq!(tv.action, Action::Key { key: "c".into(), mods: vec![Modifier::Ctrl] });
        assert!(!tv.repeat);
        assert_eq!(keymap.get(Button::Back), Keymap::default().get(Button::Back));
    }

    #[test]
    fn rejects_what_relinkd_cannot_run() {
        let parse = |buttons: &str| Keymap::parse(&format!(r#"{{"version": 1, "buttons": {{{buttons}}}}}"#));
        assert!(parse(r#""voice": {"action": "none"}"#).is_err(), "voice is fixed");
        assert!(parse(r#""tv": {"action": "key", "key": "a\" })"}"#).is_err(), "Lua injection");
        assert!(parse(r#""tv": {"action": "command", "command": " "}"#).is_err());
        assert!(parse(r#""tv": {"action": "launch_rockets"}"#).is_err());
        assert!(Keymap::parse(r#"{"version": 2, "buttons": {}}"#).is_err());
    }

    #[test]
    fn missing_file_means_defaults() {
        let path = std::env::temp_dir().join("relink-keys-test-missing/keys.json");
        assert_eq!(Keymap::load(&path).unwrap(), Keymap::default());
    }

    #[test]
    fn save_then_load() {
        let directory = std::env::temp_dir().join(format!("relink-keys-test-{}", std::process::id()));
        let path = directory.join("keys.json");
        let mut keymap = Keymap::default();
        keymap.set(Button::Menu, Binding::new(Action::Command { command: "omarchy menu".into() }, false)).unwrap();
        keymap.save(&path).unwrap();
        assert_eq!(Keymap::load(&path).unwrap(), keymap);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn named_keys_pass_validation() {
        assert!(NAMED_KEYS.iter().all(|key| valid_key(key)));
        assert!(NAMED_KEYS.contains(&"slash"), "opens the slash command menu of Claude Code and Codex");
    }

    #[test]
    fn codes_are_unique() {
        for button in Button::ALL {
            assert_eq!(Button::from_code(button.code()), Some(button));
        }
    }
}
