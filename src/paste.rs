//! Paste text into the focused window and restore the clipboard afterwards.
//!
//! Same keystroke as Omarchy's `omarchy-clipboard-paste-text --universal`
//! (`o.universal_paste`: Ctrl+Shift+V in terminals, Ctrl+V elsewhere), but the
//! previous clipboard is saved and put back. Both copies are marked
//! `--sensitive` so Omarchy's clipboard history records neither.

use std::io::Write;
use std::process::{Command, Stdio};
use std::thread::sleep;
use std::time::Duration;

use anyhow::{Context, Result, bail};

/// Between copying and pasting, as Omarchy's helper waits.
const BEFORE_PASTE: Duration = Duration::from_millis(150);
/// Between pasting and restoring: the target reads the clipboard
/// asynchronously after the keystroke.
pub const BEFORE_RESTORE: Duration = Duration::from_millis(500);

/// Text types in order of preference when the previous clipboard offers several.
const TEXT_TYPES: [&str; 3] = ["text/plain;charset=utf-8", "text/plain", "UTF8_STRING"];

struct Saved {
    mime: String,
    bytes: Vec<u8>,
}

pub fn paste(text: &str) -> Result<()> {
    let saved = save()?;
    copy(text.as_bytes(), Some("text/plain;charset=utf-8"))?;
    sleep(BEFORE_PASTE);
    let status = Command::new("hyprctl")
        .args(["dispatch", "o.universal_paste"])
        .stdout(Stdio::null())
        .status()
        .context("run hyprctl")?;
    if !status.success() {
        bail!("hyprctl dispatch o.universal_paste failed ({status})");
    }
    sleep(BEFORE_RESTORE);
    match saved {
        Some(saved) => copy(&saved.bytes, Some(&saved.mime)),
        None => {
            let status = Command::new("wl-copy").arg("--clear").status()?;
            if !status.success() {
                bail!("wl-copy --clear failed ({status})");
            }
            Ok(())
        }
    }
}

/// The current clipboard in one MIME type (text preferred), or `None` when
/// it is empty. wl-copy serves one type, so other types are not restored.
fn save() -> Result<Option<Saved>> {
    let listed = Command::new("wl-paste").arg("--list-types").output().context("run wl-paste")?;
    if !listed.status.success() {
        return Ok(None); // nothing is copied
    }
    let types: Vec<String> = String::from_utf8_lossy(&listed.stdout).lines().map(str::to_owned).collect();
    let Some(mime) = TEXT_TYPES
        .iter()
        .find(|wanted| types.iter().any(|t| t == *wanted))
        .map(|t| t.to_string())
        .or_else(|| types.first().cloned())
    else {
        return Ok(None);
    };
    let content = Command::new("wl-paste")
        .args(["--no-newline", "--type", &mime])
        .output()
        .context("run wl-paste")?;
    if !content.status.success() {
        bail!("wl-paste --type {mime} failed ({})", content.status);
    }
    Ok(Some(Saved { mime, bytes: content.stdout }))
}

fn copy(bytes: &[u8], mime: Option<&str>) -> Result<()> {
    let mut command = Command::new("wl-copy");
    command.arg("--sensitive");
    if let Some(mime) = mime {
        command.args(["--type", mime]);
    }
    let mut child = command.stdin(Stdio::piped()).spawn().context("run wl-copy")?;
    child.stdin.take().context("wl-copy stdin")?.write_all(bytes)?;
    let status = child.wait()?;
    if !status.success() {
        bail!("wl-copy failed ({status})");
    }
    Ok(())
}
