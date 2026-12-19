//! What the remote's keys do besides the voice key: the key map in
//! `~/.config/relink/keys.json` (crate relink-keys, edited with
//! relink-settings), reloaded whenever the file changes.
//!
//! The remote sends one key at a time (no chords), so each key has one action.
//! Keys run on the worker, after any utterance still being pasted: a press of
//! OK right after speaking submits the pasted text, not an empty line.

use std::path::PathBuf;
use std::process::Command;
use std::time::SystemTime;

use anyhow::{Context, Result};
use relink_keys::{Action, Button, Keymap};

use crate::{desktop, herdr};

pub struct Keys {
    path: PathBuf,
    keymap: Keymap,
    /// The file's modification time when it was last read; `None` when it
    /// did not exist.
    loaded: Option<SystemTime>,
}

impl Keys {
    pub fn new() -> Keys {
        Keys::at(Keymap::path())
    }

    fn at(path: PathBuf) -> Keys {
        let mut keys = Keys { path, keymap: Keymap::default(), loaded: None };
        keys.reload(std::fs::metadata(&keys.path).and_then(|m| m.modified()).ok());
        keys
    }

    /// The action for a key event (`value` 1 = press, 2 = autorepeat), from
    /// the key map as the file is now.
    pub fn action(&mut self, code: u16, value: i32) -> Option<Action> {
        let button = Button::from_code(code)?;
        let modified = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        if modified != self.loaded {
            self.reload(modified);
        }
        let binding = self.keymap.get(button)?; // the voice key goes through ATVV
        let wanted = value == 1 || (value == 2 && binding.repeat);
        (wanted && binding.action != Action::None).then(|| binding.action.clone())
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

/// Runs an action; returns a line for the log.
pub fn perform(action: &Action) -> Result<String> {
    match action {
        Action::None => Ok("nothing".into()),
        Action::Key { key, mods } => {
            let mods: Vec<&str> = mods.iter().map(|m| m.hyprland()).collect();
            desktop::send_key(key, &mods.join(" "))?;
            Ok(format!("sent {}{key}", mods.iter().map(|m| format!("{m}+")).collect::<String>()))
        }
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

    fn key(name: &str) -> Option<Action> {
        Some(Action::Key { key: name.into(), mods: Vec::new() })
    }

    #[test]
    fn defaults_and_reload() {
        let directory = std::env::temp_dir().join(format!("relinkd-keys-test-{}", std::process::id()));
        let path = directory.join("keys.json");
        let mut keys = Keys::at(path.clone());

        assert_eq!(keys.action(103, 2), key("Up"), "arrows repeat");
        assert_eq!(keys.action(28, 1), key("Return"));
        assert_eq!(keys.action(28, 2), None, "OK does not repeat");
        assert_eq!(keys.action(28, 0), None, "releases do nothing");
        assert_eq!(keys.action(115, 1), Some(Action::PreviousAgent));
        assert_eq!(keys.action(127, 1), None, "Menu is free");
        assert_eq!(keys.action(63, 1), None, "voice goes through ATVV");

        let mut keymap = Keymap::default();
        keymap
            .set(Button::Menu, relink_keys::Binding { action: Action::Command { command: "true".into() }, repeat: false })
            .unwrap();
        keymap.save(&path).unwrap();
        assert_eq!(keys.action(127, 1), Some(Action::Command { command: "true".into() }), "picked up without restart");

        std::fs::write(&path, "{ broken").unwrap();
        assert_eq!(keys.action(127, 1), Some(Action::Command { command: "true".into() }), "broken file keeps the map");
        std::fs::remove_dir_all(directory).unwrap();
    }
}
