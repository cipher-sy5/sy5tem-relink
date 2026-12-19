//! Hyprland (Omarchy) actions: keys sent to the focused window, window focus.
//!
//! Keys go through `hl.dsp.send_key_state`, as Omarchy's own universal
//! clipboard bindings do, so they reach the focused window or panel without a
//! virtual keyboard or uinput.

use std::collections::HashMap;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};

fn dispatch(expression: &str) -> Result<()> {
    let output = Command::new("hyprctl")
        .args(["dispatch", expression])
        .stderr(Stdio::inherit())
        .output()
        .context("run hyprctl")?;
    let reply = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() || reply.trim() != "ok" {
        bail!("hyprctl dispatch {expression}: {}", reply.trim());
    }
    Ok(())
}

/// Presses and releases `key`, an XKB key name such as `Return`, with
/// `mods` (Hyprland names such as `CTRL SHIFT`) held.
pub fn send_key(key: &str, mods: &str) -> Result<()> {
    // Both go into a Lua string literal.
    anyhow::ensure!(relink_keys::valid_key(key), "{key:?} is not a key name");
    anyhow::ensure!(mods.bytes().all(|b| b.is_ascii_uppercase() || b == b' '), "{mods:?} are not modifiers");
    for state in ["down", "up"] {
        dispatch(&format!(r#"hl.dsp.send_key_state({{ mods = "{mods}", key = "{key}", state = "{state}" }})"#))?;
    }
    Ok(())
}

pub fn focus_window(address: &str) -> Result<()> {
    dispatch(&format!(r#"hl.dsp.focus({{ window = "address:{address}" }})"#))
}

/// The window running the herdr client: a `herdr` process (not `herdr
/// server`) whose ancestor is a Hyprland client.
pub fn herdr_window() -> Result<Option<String>> {
    let clients = hyprctl_json(&["clients", "-j"])?;
    let windows: HashMap<u32, String> = clients
        .as_array()
        .context("hyprctl clients: not a list")?
        .iter()
        .filter_map(|c| Some((c["pid"].as_u64()? as u32, c["address"].as_str()?.to_owned())))
        .collect();
    for entry in std::fs::read_dir("/proc")? {
        let Ok(pid) = entry?.file_name().to_string_lossy().parse::<u32>() else { continue };
        let Ok(cmdline) = std::fs::read(format!("/proc/{pid}/cmdline")) else { continue };
        let args: Vec<&[u8]> = cmdline.split(|b| *b == 0).filter(|a| !a.is_empty()).collect();
        let is_client = args.first().is_some_and(|a| a.ends_with(b"herdr")) && !args.iter().any(|a| *a == b"server");
        if !is_client {
            continue;
        }
        let mut current = pid;
        while let Some(parent) = parent_of(current) {
            if let Some(address) = windows.get(&parent) {
                return Ok(Some(address.clone()));
            }
            current = parent;
        }
    }
    Ok(None)
}

fn parent_of(pid: u32) -> Option<u32> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    // The command name is parenthesised and may contain spaces.
    let parent = stat.rsplit_once(')')?.1.split_whitespace().nth(1)?.parse().ok()?;
    (parent > 1).then_some(parent)
}

fn hyprctl_json(args: &[&str]) -> Result<serde_json::Value> {
    let output = Command::new("hyprctl").args(args).output().context("run hyprctl")?;
    if !output.status.success() {
        bail!("hyprctl {} failed ({})", args.join(" "), output.status);
    }
    serde_json::from_slice(&output.stdout).with_context(|| format!("parse hyprctl {}", args.join(" ")))
}

/// Shows the mode on the Omarchy OSD, as the volume keys show the volume;
/// does not wait for it.
pub fn show_mode(mouse: bool) {
    // 󰍽 is a Nerd Font mouse; `keyboard` is one of the OSD's own icons.
    let (icon, message) = if mouse { ("󰍽", "Mouse mode") } else { ("keyboard", "Keyboard mode") };
    std::thread::spawn(move || {
        match Command::new("omarchy").args(["osd", "-i", icon, "-m", message]).status() {
            Ok(status) if !status.success() => eprintln!("omarchy osd: {status}"),
            Err(error) => eprintln!("omarchy osd: {error}"),
            Ok(_) => {}
        }
    });
}
