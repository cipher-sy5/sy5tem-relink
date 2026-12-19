//! Transcription through the running Hex app's local `/streams` API
//! (docs: anomalyco/hex `docs/streams.md`).

use std::path::PathBuf;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Discovery {
    port: u16,
    token: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Created {
    id: u64,
    owner_token: String,
}

pub struct Hex {
    agent: ureq::Agent,
    model: String,
    language: String,
}

impl Hex {
    pub fn new(model: &str, language: &str) -> Self {
        let agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .timeout_global(Some(Duration::from_secs(130)))
            .build()
            .into();
        Self { agent, model: model.into(), language: language.into() }
    }

    /// Transcribes one utterance (16 kHz mono) and returns Hex's raw text,
    /// empty when Hex heard no speech.
    pub fn transcribe(&self, samples: &[i16]) -> Result<String> {
        // Read discovery every time: the port and token change when Hex restarts.
        let discovery = discovery_path();
        let discovery: Discovery = serde_json::from_str(
            &std::fs::read_to_string(&discovery)
                .with_context(|| format!("Hex is not running ({} missing)", discovery.display()))?,
        )?;
        let base = format!("http://127.0.0.1:{}", discovery.port);
        let auth = format!("Bearer {}", discovery.token);

        let body = json!({
            "sampleFormat": "s16le",
            "sampleRate": 16000,
            "model": self.model,
            "language": self.language,
        });
        let mut response = self
            .agent
            .post(format!("{base}/streams"))
            .header("Authorization", &auth)
            .send_json(&body)
            .context("Hex is not answering")?;
        let created: Created = match response.status().as_u16() {
            201 => response.body_mut().read_json()?,
            status => bail!("Hex refused the stream ({status}): {}", error_text(response.body_mut().read_json().ok())),
        };

        let stream = format!("{base}/streams/{}", created.id);
        let pcm: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        // At most 256 KiB per request.
        for chunk in pcm.chunks(256 * 1024) {
            let response = self
                .agent
                .post(format!("{stream}/audio"))
                .header("Authorization", &auth)
                .header("X-Hex-Stream-Token", &created.owner_token)
                .content_type("application/octet-stream")
                .send(chunk)?;
            if response.status().as_u16() != 204 {
                bail!("Hex refused audio ({})", response.status());
            }
        }

        let mut response = self
            .agent
            .post(format!("{stream}/finish"))
            .header("Authorization", &auth)
            .header("X-Hex-Stream-Token", &created.owner_token)
            .send_empty()?;
        let status = response.status().as_u16();
        let reply: Value = response.body_mut().read_json()?;
        if status != 200 {
            bail!("Hex could not finish ({status}): {}", error_text(Some(reply)));
        }
        Ok(reply["text"].as_str().unwrap_or_default().trim().to_string())
    }
}

fn discovery_path() -> PathBuf {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share"));
    data.join("hex/local-api.json")
}

fn error_text(reply: Option<Value>) -> String {
    match reply {
        Some(reply) => format!(
            "{} {}",
            reply["code"].as_str().unwrap_or("?"),
            reply["message"].as_str().unwrap_or("")
        ),
        None => "no details".into(),
    }
}
