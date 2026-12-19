//! What the remote's keys do besides the voice key (docs/hardware-log.md, M3d).
//!
//! The remote sends one key at a time (no chords), so each key has one action.
//! Keys run on the worker, after any utterance still being pasted: a press of
//! OK right after speaking submits the pasted text, not an empty line.

use anyhow::{Context, Result};
use evdev::KeyCode;

use crate::{desktop, herdr};

#[derive(Debug, Clone, Copy)]
pub enum Action {
    /// Press a key in the focused window.
    Key(&'static str),
    /// Previous (-1) or next (+1) herdr agent.
    Agent(i32),
}

/// The action for a key event; `value` is 1 for a press and 2 for autorepeat.
pub fn action(code: KeyCode, value: i32) -> Option<Action> {
    let action = match code {
        KeyCode::KEY_BACK => Action::Key("BackSpace"),
        KeyCode::KEY_ENTER => Action::Key("Return"),   // OK
        KeyCode::KEY_UP => Action::Key("Up"),
        KeyCode::KEY_DOWN => Action::Key("Down"),
        KeyCode::KEY_LEFT => Action::Key("Left"),
        KeyCode::KEY_RIGHT => Action::Key("Right"),
        KeyCode::KEY_HOME => Action::Key("Escape"),
        KeyCode::KEY_VOLUMEUP => Action::Agent(-1),
        KeyCode::KEY_VOLUMEDOWN => Action::Agent(1),
        // Voice (F5) is handled through ATVV; Menu, Power and TV do nothing.
        _ => return None,
    };
    let repeats = matches!(action, Action::Key("Up" | "Down" | "Left" | "Right" | "BackSpace"));
    (value == 1 || (value == 2 && repeats)).then_some(action)
}

/// Runs an action; returns a line for the log.
pub fn perform(action: Action) -> Result<String> {
    match action {
        Action::Key(key) => desktop::send_key(key).map(|()| format!("sent {key}")),
        Action::Agent(step) => cycle_agent(step),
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
    show(&agents[next as usize])
}

/// Brings herdr's window forward and shows the agent there.
fn show(agent: &herdr::Agent) -> Result<String> {
    let window = desktop::herdr_window()?.context("herdr is not open in a window")?;
    desktop::focus_window(&window)?;
    herdr::focus(&agent.pane_id)?;
    Ok(format!("agent: {} {} ({})", agent.label, agent.pane_id, agent.status))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_arrows_repeat() {
        assert!(matches!(action(KeyCode::KEY_UP, 2), Some(Action::Key("Up"))));
        assert!(matches!(action(KeyCode::KEY_LEFT, 2), Some(Action::Key("Left"))));
        assert!(matches!(action(KeyCode::KEY_VOLUMEUP, 1), Some(Action::Agent(-1))));
        assert!(action(KeyCode::KEY_VOLUMEDOWN, 2).is_none(), "agent switching does not repeat");
        assert!(matches!(action(KeyCode::KEY_BACK, 2), Some(Action::Key("BackSpace"))));
        assert!(action(KeyCode::KEY_ENTER, 2).is_none());
        assert!(matches!(action(KeyCode::KEY_HOME, 1), Some(Action::Key("Escape"))));
        assert!(action(KeyCode::KEY_COMPOSE, 1).is_none(), "Menu is unassigned");
        assert!(action(KeyCode::KEY_ENTER, 0).is_none(), "releases do nothing");
        assert!(action(KeyCode::KEY_POWER, 1).is_none());
        assert!(action(KeyCode::KEY_F5, 1).is_none(), "voice goes through ATVV");
    }
}
