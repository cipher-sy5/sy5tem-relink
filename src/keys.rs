//! What the remote's keys do besides the voice key: the key map in
//! `~/.config/relink/keys.json` (crate relink-keys, edited with
//! relink-settings), reloaded whenever the file changes.
//!
//! The remote sends one key at a time (no chords), so each key has one action.
//! Keys run on the worker, after any utterance still being pasted: a press of
//! OK right after speaking submits the pasted text, not an empty line.
//!
//! The key bound to `mouse_mode` (TV by default) switches to mouse mode, where
//! a fixed set of buttons drive the pointer instead (`mouse`).

use std::path::PathBuf;
use std::process::Command;
use std::time::SystemTime;

use anyhow::{Context, Result};
use relink_keys::{Action, Button, Keymap};

use crate::pointer::{self, BTN_LEFT, BTN_RIGHT};
use crate::{desktop, herdr};

/// What a key event asks for.
#[derive(Debug, PartialEq)]
pub enum Effect {
    /// For the worker.
    Action(Action),
    /// Straight to the pointer, so it does not wait behind a paste.
    Pointer(pointer::Command),
    /// Mouse mode turned on (`true`) or off.
    MouseMode(bool),
}

pub struct Keys {
    path: PathBuf,
    keymap: Keymap,
    /// The file's modification time when it was last read; `None` when it
    /// did not exist.
    loaded: Option<SystemTime>,
    mouse: bool,
}

impl Keys {
    pub fn new() -> Keys {
        Keys::at(Keymap::path())
    }

    fn at(path: PathBuf) -> Keys {
        let mut keys = Keys { path, keymap: Keymap::default(), loaded: None, mouse: false };
        keys.reload(std::fs::metadata(&keys.path).and_then(|m| m.modified()).ok());
        keys
    }

    /// What a key event (`value` 0 = release, 1 = press, 2 = autorepeat)
    /// does, from the key map as the file is now and the current mode.
    pub fn effect(&mut self, code: u16, value: i32) -> Option<Effect> {
        let button = Button::from_code(code)?;
        let modified = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        if modified != self.loaded {
            self.reload(modified);
        }
        let binding = self.keymap.get(button)?; // the voice key goes through ATVV
        if binding.action == Action::MouseMode {
            if value != 1 {
                return None;
            }
            self.mouse = !self.mouse;
            return Some(Effect::MouseMode(self.mouse));
        }
        if self.mouse
            && let Some(command) = mouse(button, value)
        {
            return command.map(Effect::Pointer);
        }
        let wanted = value == 1 || (value == 2 && binding.repeat);
        (wanted && binding.action != Action::None).then(|| Effect::Action(binding.action.clone()))
    }

    /// A broken file keeps the previous map and says why, once per change.
    fn reload(&mut self, modified: Option<SystemTime>) {
        self.loaded = modified;
        match Keymap::load(&self.path) {
            Ok(keymap) => {
                self.keymap = keymap;
                let source = if modified.is_some() { self.path.display().to_string() } else { "defaults".into() };
                eprintln!("key map: {source}");
            }
            Err(error) => {
                eprintln!("key map not loaded, keeping the previous one: {error:#}");
                crate::notify("critical", &format!("Key map not loaded: {error:#}"));
            }
        }
    }
}

/// Mouse mode's buttons (docs/relinkd-design.md, M5): `None` for a button it
/// leaves to the key map, `Some(None)` for an event of its own it ignores.
fn mouse(button: Button, value: i32) -> Option<Option<pointer::Command>> {
    use pointer::Command::{Move, Scroll, Stop};
    let (press, release) = (value == 1, value == 0);
    let arrow = |x, y| if press { Some(Move(x, y)) } else { release.then_some(Stop) };
    let click = |code| (value != 2).then_some(pointer::Command::Button { code, pressed: press });
    Some(match button {
        Button::Up => arrow(0, -1),
        Button::Down => arrow(0, 1),
        Button::Left => arrow(-1, 0),
        Button::Right => arrow(1, 0),
        Button::Ok => click(BTN_LEFT),
        Button::Back => click(BTN_RIGHT),
        // Autorepeat keeps scrolling.
        Button::VolumeUp => (!release).then_some(Scroll(-1)),
        Button::VolumeDown => (!release).then_some(Scroll(1)),
        _ => return None,
    })
}

/// Runs an action; returns a line for the log.
pub fn perform(action: &Action) -> Result<String> {
    match action {
        Action::None => Ok("nothing".into()),
        Action::Key { key, mods } => {
            let mods: Vec<&str> = mods.iter().map(|m| m.hyprland()).collect();
            desktop::send_key(key, &mods.join(" "))?;
            Ok(format!("sent {}{key}", mods.iter().map(|m| format!("{m}+")).collect::<String>()))
        }
        Action::MouseMode => unreachable!("Keys::effect turns mouse_mode into Effect::MouseMode"),
        Action::PreviousAgent => cycle_agent(-1),
        Action::NextAgent => cycle_agent(1),
        Action::Command { command } => {
            let mut child = Command::new("sh").args(["-c", command]).spawn().context("run sh")?;
            let shown = command.clone();
            // Do not hold up the next key or utterance; report a failure later.
            std::thread::spawn(move || match child.wait() {
                Ok(status) if !status.success() => {
                    crate::notify("critical", &format!("Command failed ({status}): {shown}"));
                }
                Err(error) => eprintln!("command {shown:?}: {error}"),
                Ok(_) => {}
            });
            Ok(format!("ran {command:?}"))
        }
    }
}

fn cycle_agent(step: i32) -> Result<String> {
    let agents = herdr::agents()?;
    if agents.is_empty() {
        crate::notify("normal", "No herdr agents are running");
        return Ok("agent: none running".into());
    }
    let n = agents.len() as i32;
    let next = match agents.iter().position(|a| a.focused) {
        Some(i) => (i as i32 + step).rem_euclid(n),
        None if step > 0 => 0,
        None => n - 1,
    };
    let agent = &agents[next as usize];
    let window = desktop::herdr_window()?.context("herdr is not open in a window")?;
    desktop::focus_window(&window)?;
    herdr::focus(&agent.pane_id)?;
    Ok(format!("agent: {} {} ({})", agent.label, agent.pane_id, agent.status))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(name: &str) -> Option<Effect> {
        Some(Effect::Action(Action::Key { key: name.into(), mods: Vec::new() }))
    }

    fn keys(name: &str) -> (Keys, PathBuf) {
        let directory = std::env::temp_dir().join(format!("relinkd-{name}-{}", std::process::id()));
        let path = directory.join("keys.json");
        (Keys::at(path.clone()), directory)
    }

    #[test]
    fn defaults_and_reload() {
        let (mut keys, directory) = keys("reload");
        let path = keys.path.clone();

        assert_eq!(keys.effect(103, 2), key("Up"), "arrows repeat");
        assert_eq!(keys.effect(28, 1), key("Return"));
        assert_eq!(keys.effect(28, 2), None, "OK does not repeat");
        assert_eq!(keys.effect(28, 0), None, "releases do nothing");
        assert_eq!(keys.effect(115, 1), Some(Effect::Action(Action::PreviousAgent)));
        assert_eq!(keys.effect(127, 1), None, "Menu is free");
        assert_eq!(keys.effect(63, 1), None, "voice goes through ATVV");

        let mut keymap = Keymap::default();
        keymap
            .set(Button::Menu, relink_keys::Binding { action: Action::Command { command: "true".into() }, repeat: false })
            .unwrap();
        keymap.save(&path).unwrap();
        assert_eq!(keys.effect(127, 1), Some(Effect::Action(Action::Command { command: "true".into() })), "picked up without restart");

        std::fs::write(&path, "{ broken").unwrap();
        assert_eq!(keys.effect(127, 1), Some(Effect::Action(Action::Command { command: "true".into() })), "broken file keeps the map");
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn mouse_mode() {
        use pointer::Command::*;
        let (mut keys, directory) = keys("mouse");
        assert_eq!(keys.effect(41, 1), Some(Effect::MouseMode(true)), "TV switches");
        assert_eq!(keys.effect(41, 0), None);
        assert_eq!(keys.effect(103, 1), Some(Effect::Pointer(Move(0, -1))));
        assert_eq!(keys.effect(103, 2), None, "the pointer thread keeps moving");
        assert_eq!(keys.effect(103, 0), Some(Effect::Pointer(Stop)));
        assert_eq!(keys.effect(28, 1), Some(Effect::Pointer(Button { code: BTN_LEFT, pressed: true })));
        assert_eq!(keys.effect(28, 0), Some(Effect::Pointer(Button { code: BTN_LEFT, pressed: false })));
        assert_eq!(keys.effect(158, 1), Some(Effect::Pointer(Button { code: BTN_RIGHT, pressed: true })));
        assert_eq!(keys.effect(114, 2), Some(Effect::Pointer(Scroll(1))), "Volume - scrolls down, repeating");
        assert_eq!(keys.effect(102, 1), key("Escape"), "Home keeps its action");
        assert_eq!(keys.effect(41, 1), Some(Effect::MouseMode(false)));
        assert_eq!(keys.effect(103, 1), key("Up"), "back to keyboard mode");
        assert!(!directory.exists());
    }
}
