//! The coding agents herdr knows about, through its CLI (`herdr agent ...`).

use std::process::Command;

use anyhow::{Context, Result, bail};

pub struct Agent {
    pub pane_id: String,
    /// `idle`, `working`, `blocked`, `done` or `unknown`.
    pub status: String,
    pub focused: bool,
    /// For log lines: name if set, else the agent kind.
    pub label: String,
}

/// All live agents, in herdr's order.
pub fn agents() -> Result<Vec<Agent>> {
    let reply = run(&["agent", "list"])?;
    let list = reply["result"]["agents"].as_array().context("herdr agent list: no agents array")?;
    list.iter()
        .map(|a| {
            let text = |key: &str| a[key].as_str().map(str::to_owned);
            Ok(Agent {
                pane_id: text("pane_id").context("agent without pane_id")?,
                status: text("agent_status").unwrap_or_else(|| "unknown".into()),
                focused: a["focused"].as_bool().unwrap_or(false),
                label: text("name").or_else(|| text("agent")).unwrap_or_else(|| "agent".into()),
            })
        })
        .collect()
}

/// Shows the agent's pane in herdr; herdr also marks a `done` agent as seen.
pub fn focus(pane_id: &str) -> Result<()> {
    run(&["agent", "focus", pane_id]).map(drop)
}

fn run(args: &[&str]) -> Result<serde_json::Value> {
    let output = Command::new("herdr").args(args).output().context("run herdr")?;
    if !output.status.success() {
        bail!(
            "herdr {} failed ({}): {}",
            args.join(" "),
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        );
    }
    serde_json::from_slice(&output.stdout).with_context(|| format!("parse herdr {}", args.join(" ")))
}
