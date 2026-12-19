//! relinkd: Xiaomi RC003 push-to-talk dictation for Omarchy.
//!
//! One ATVV session (one hold of the voice key) is one utterance.
//! `relinkd run` transcribes each with Hex, converts it to Taiwan Traditional
//! and pastes it; `relinkd capture` only saves one WAV per session.
//! Design: docs/relinkd-design.md.

mod adpcm;
mod atvv;
mod desktop;
mod herdr;
mod hex;
mod keys;
mod paste;
mod pointer;
mod wav;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::str::FromStr;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use bluer::Address;
use bluer::gatt::WriteOp;
use bluer::gatt::remote::{Characteristic, CharacteristicWriteRequest};
use evdev::EventType;

use atvv::Control;

const USAGE: &str = "usage:
  relinkd run [--device <bt-address>] [--save <dir>]
  relinkd capture [--device <bt-address>] --out <dir> [--grab]
  relinkd find        print the address of each paired remote with ATVV

Without --device, relinkd uses the one paired remote that offers ATVV.";

/// Hex must hold this model and language; a mismatch is reported, not worked around.
const MODEL: &str = "qwen3_asr_1_7b";
const LANGUAGE: &str = "zh";

enum Mode {
    /// Transcribe and paste; optionally keep each utterance as WAV.
    Run { save: Option<PathBuf> },
    /// Only save WAVs.
    Capture { out: PathBuf },
    /// Print paired remotes.
    Find,
}

struct Args {
    mode: Mode,
    /// `None`: the one paired remote with the ATVV service.
    device: Option<Address>,
    grab: bool,
}

fn parse_args() -> Result<Args> {
    let mut args = std::env::args().skip(1);
    let command = args.next();
    let (mut device, mut dir, mut grab) = (None, None, false);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--device" => device = Some(Address::from_str(&args.next().context(USAGE)?)?),
            "--out" | "--save" => dir = Some(PathBuf::from(args.next().context(USAGE)?)),
            "--grab" => grab = true,
            _ => bail!(USAGE),
        }
    }
    match command.as_deref() {
        // Running always grabs: the voice key's F5 must not reach the focused window.
        Some("run") => Ok(Args { mode: Mode::Run { save: dir }, device, grab: true }),
        Some("capture") => Ok(Args { mode: Mode::Capture { out: dir.context(USAGE)? }, device, grab }),
        Some("find") => Ok(Args { mode: Mode::Find, device, grab }),
        _ => bail!(USAGE),
    }
}

/// Milliseconds since start, for log lines that line up with each other.
#[derive(Clone, Copy)]
struct Clock(Instant);

impl Clock {
    fn ms(&self) -> u128 {
        self.0.elapsed().as_millis()
    }
}

macro_rules! log {
    ($clock:expr, $($arg:tt)*) => {
        eprintln!("{:>8} ms  {}", $clock.ms(), format!($($arg)*))
    };
}

struct Utterance {
    number: u32,
    stream_id: u8,
    started: Instant,
    frames: u32,
    decoder: adpcm::Decoder,
    samples: Vec<i16>,
}

/// The first frame of a session can arrive just before its `AUDIO_START`
/// (separate characteristics, no ordering between them). Frames this recent
/// when a session starts belong to it.
const EARLY_FRAME_WINDOW: Duration = Duration::from_millis(100);

/// `MIC_EXTEND` period while a session stays open.
const KEEPALIVE: Duration = Duration::from_secs(10);

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let args = parse_args()?;
    let clock = Clock(Instant::now());
    let (save_dir, worker) = match &args.mode {
        Mode::Find => return find().await,
        Mode::Capture { out } => (Some(out.clone()), None),
        Mode::Run { save } => (save.clone(), Some(spawn_worker(clock)?)),
    };
    if let Some(dir) = &save_dir {
        std::fs::create_dir_all(dir)?;
    }

    let pointer = worker.is_some().then(|| pointer::spawn(clock));
    let result = listen(&args, clock, save_dir.as_deref(), worker.as_ref().map(|(sender, _)| sender), pointer.as_ref()).await;
    // Ends the pointer thread: no arrow left moving while the worker finishes.
    drop(pointer);
    // Paste what is already recorded before exiting, even when the link dropped.
    if let Some((sender, handle)) = worker {
        drop(sender);
        if handle.join().is_err() {
            log!(clock, "worker panicked");
        }
    }
    if let Err(error) = &result {
        // Usually the remote went to sleep; systemd restarts relinkd, which
        // then waits for the remote to reconnect.
        log!(clock, "exiting: {error:#}");
    }
    result
}

/// Serves one connection of the remote until it drops or relinkd is stopped.
async fn listen(
    args: &Args,
    clock: Clock,
    save_dir: Option<&Path>,
    worker: Option<&mpsc::Sender<Job>>,
    pointer: Option<&mpsc::Sender<pointer::Command>>,
) -> Result<()> {
    let (address, tx, audio_char, control_char) = connect(&clock, args.device).await?;
    let keys = open_keys(&clock, &address, args.grab).await?;
    let control = control_char.notify_io().await.context("AcquireNotify on control")?;
    let audio = audio_char.notify_io().await.context("AcquireNotify on audio")?;
    write(&tx, &atvv::GET_CAPS).await?;
    log!(clock, "sent GET_CAPS; hold the voice key to record (Ctrl-C to stop)");

    let mut keys = keys.into_event_stream()?;
    let mut keymap = keys::Keys::new();
    let mut keepalive = tokio::time::interval_at(tokio::time::Instant::now() + KEEPALIVE, KEEPALIVE);
    let mut terminate = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    let mut current: Option<Utterance> = None;
    // Frames seen outside a session: (arrival, bytes).
    let mut early: Vec<(Instant, Vec<u8>)> = Vec::new();
    let mut last_stop: Option<Instant> = None;
    let mut count = 0u32;

    loop {
        tokio::select! {
            packet = control.recv() => {
                let packet = packet.context("control notifications ended")?;
                match Control::parse(&packet) {
                    Control::AudioStart { reason, codec, stream_id } => {
                        count += 1;
                        log!(clock, "AUDIO_START #{count} reason={reason} codec={codec} stream={stream_id:#04x}");
                        if codec != 2 {
                            log!(clock, "warning: codec {codec} is not ADPCM 16 kHz; samples will be wrong");
                        }
                        let mut utterance = Utterance {
                            number: count,
                            stream_id,
                            started: Instant::now(),
                            frames: 0,
                            decoder: adpcm::Decoder::default(),
                            samples: Vec::new(),
                        };
                        for (arrived, frame) in early.drain(..) {
                            if arrived.elapsed() <= EARLY_FRAME_WINDOW {
                                utterance.frames += 1;
                                utterance.decoder.decode(&frame, &mut utterance.samples);
                                log!(clock, "#{count}: prepended a frame that arrived {} ms before AUDIO_START", arrived.elapsed().as_millis());
                            }
                        }
                        current = Some(utterance);
                        keepalive.reset();
                    }
                    Control::AudioStop { reason } => match current.take() {
                        Some(utterance) => {
                            log!(clock, "AUDIO_STOP reason={reason}");
                            last_stop = Some(Instant::now());
                            report(&clock, &utterance, save_dir)?;
                            if let Some(worker) = worker {
                                let done = Done { number: utterance.number, samples: utterance.samples, stopped: Instant::now() };
                                worker.send(Job::Utterance(done))?;
                            }
                        }
                        None => log!(clock, "AUDIO_STOP reason={reason} with no open session"),
                    },
                    Control::Caps { frame_size } => {
                        log!(clock, "CAPS_RESP {packet:02x?} frame_size={frame_size}");
                    }
                    Control::Other(data) => log!(clock, "control {data:02x?}"),
                }
            }
            frame = audio.recv() => {
                let frame = frame.context("audio notifications ended")?;
                if frame.len() != 120 {
                    log!(clock, "warning: {}-byte audio frame", frame.len());
                }
                if let Some(utterance) = current.as_mut() {
                    utterance.frames += 1;
                    utterance.decoder.decode(&frame, &mut utterance.samples);
                } else {
                    let since_stop = last_stop.map(|t| format!("{} ms after the last AUDIO_STOP", t.elapsed().as_millis()));
                    log!(clock, "audio frame with no session ({})", since_stop.as_deref().unwrap_or("no session yet"));
                    early.retain(|(arrived, _)| arrived.elapsed() <= EARLY_FRAME_WINDOW);
                    early.push((Instant::now(), frame));
                }
            }
            event = keys.next_event() => {
                let event = event.context("input events ended")?;
                if event.event_type() != EventType::KEY {
                    continue;
                }
                if event.value() != 2 {
                    let edge = if event.value() == 1 { "down" } else { "up" };
                    log!(clock, "key {} {edge}", event.code());
                }
                if let (Some(worker), Some(pointer)) = (worker, pointer)
                    && let Some(effect) = keymap.effect(event.code(), event.value())
                {
                    match effect {
                        keys::Effect::Action(action) => worker.send(Job::Key(action))?,
                        keys::Effect::Pointer(command) => pointer.send(command)?,
                        keys::Effect::MouseMode(on) => {
                            if !on {
                                pointer.send(pointer::Command::Reset)?;
                            }
                            log!(clock, "mouse mode {}", if on { "on" } else { "off" });
                            desktop::show_mode(on);
                        }
                    }
                }
            }
            _ = keepalive.tick() => {
                if let Some(utterance) = current.as_ref() {
                    write(&tx, &atvv::mic_extend(utterance.stream_id)).await?;
                    log!(clock, "MIC_EXTEND stream={:#04x}", utterance.stream_id);
                }
            }
            _ = tokio::signal::ctrl_c() => break,
            _ = terminate.recv() => break,
        }
    }
    Ok(())
}

fn report(clock: &Clock, u: &Utterance, save_dir: Option<&Path>) -> Result<()> {
    let held_ms = u.started.elapsed().as_millis();
    let audio_ms = u.samples.len() as u128 * 1000 / u128::from(wav::RATE);
    let saved = match save_dir {
        Some(dir) => {
            let path = dir.join(format!("utt-{:02}.wav", u.number));
            wav::write(&path, &u.samples)?;
            format!(", saved {}", path.display())
        }
        None => String::new(),
    };
    log!(
        clock,
        "#{}: {} frames, audio {audio_ms} ms, session {held_ms} ms, {}{saved}",
        u.number,
        u.frames,
        level(&u.samples)
    );
    Ok(())
}

/// Work for the worker, in the order it happened.
enum Job {
    Utterance(Done),
    Key(relink_keys::Action),
}

/// A finished utterance on its way to the worker.
struct Done {
    number: u32,
    samples: Vec<i16>,
    stopped: Instant,
}

/// Transcribes, converts and pastes utterances, and runs key actions, one at
/// a time in order: a press during the previous transcription is pasted after
/// it, and a key pressed after speaking acts after the paste.
fn spawn_worker(clock: Clock) -> Result<(mpsc::Sender<Job>, std::thread::JoinHandle<()>)> {
    let converter = ferrous_opencc::OpenCC::from_config(ferrous_opencc::config::BuiltinConfig::S2twp)
        .context("load OpenCC s2twp")?;
    let hex = hex::Hex::new(MODEL, LANGUAGE);
    let (sender, receiver) = mpsc::channel::<Job>();
    let handle = std::thread::spawn(move || {
        for job in receiver {
            let done = match job {
                Job::Utterance(done) => done,
                Job::Key(action) => {
                    match keys::perform(&action) {
                        Ok(line) => log!(clock, "{line}"),
                        Err(error) => {
                            log!(clock, "{action:?} failed: {error:#}");
                            notify("critical", &format!("{action:?} failed: {error:#}"));
                        }
                    }
                    continue;
                }
            };
            let number = done.number;
            let raw = match hex.transcribe(&done.samples) {
                Ok(raw) => raw,
                Err(error) => {
                    log!(clock, "#{number}: transcription failed: {error:#}");
                    notify("critical", &format!("Dictation failed: {error:#}"));
                    continue;
                }
            };
            let transcribed_ms = done.stopped.elapsed().as_millis();
            if raw.is_empty() {
                log!(clock, "#{number}: no speech ({transcribed_ms} ms after release)");
                continue;
            }
            let text = converter.convert(&raw);
            log!(clock, "#{number}: {text:?} (transcribed {transcribed_ms} ms after release)");
            match paste::paste(&text) {
                Ok(()) => log!(
                    clock,
                    "#{number}: pasted ~{} ms after release; clipboard restored",
                    (done.stopped.elapsed() - paste::BEFORE_RESTORE).as_millis()
                ),
                Err(error) => {
                    log!(clock, "#{number}: paste failed: {error:#}");
                    notify("critical", &format!("Paste failed: {error:#}"));
                }
            }
        }
    });
    Ok((sender, handle))
}

/// A visible desktop notification (`urgency`: low, normal or critical);
/// failures to notify are only logged.
fn notify(urgency: &str, message: &str) {
    if cfg!(test) {
        return;
    }
    let result = Command::new("omarchy")
        .args(["notification", "send", "--app-name", "relinkd", "-u", urgency, "Remote", message])
        .status();
    if let Err(error) = result {
        eprintln!("notification failed: {error}");
    }
}

fn level(samples: &[i16]) -> String {
    if samples.is_empty() {
        return "empty".into();
    }
    let peak = samples.iter().map(|s| i32::from(*s).abs()).max().unwrap_or(0);
    let mean_square = samples.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / samples.len() as f64;
    let rms_db = 10.0 * (mean_square / f64::from(i16::MAX).powi(2)).max(1e-12).log10();
    format!("peak {peak}, rms {rms_db:.1} dBFS")
}

async fn write(tx: &Characteristic, data: &[u8]) -> Result<()> {
    // The remote ignores ATT Write Commands; use Write Requests.
    let request = CharacteristicWriteRequest { op_type: WriteOp::Request, ..Default::default() };
    tx.write_ext(data, &request).await.with_context(|| format!("write {data:02x?}"))
}

/// `relinkd find`: one address per line; an error when there is none.
async fn find() -> Result<()> {
    let session = bluer::Session::new().await?;
    let remotes = paired_remotes(&session.default_adapter().await?).await?;
    if remotes.is_empty() {
        bail!("no paired remote offers the ATVV service; pair the remote first");
    }
    for address in remotes {
        println!("{address}");
    }
    Ok(())
}

/// Paired devices that offer the ATVV service, as BlueZ remembers them.
async fn paired_remotes(adapter: &bluer::Adapter) -> Result<Vec<Address>> {
    let mut found = Vec::new();
    for address in adapter.device_addresses().await? {
        let device = adapter.device(address)?;
        if device.is_paired().await? && device.uuids().await?.is_some_and(|uuids| uuids.contains(&atvv::SERVICE)) {
            found.push(address);
        }
    }
    Ok(found)
}

/// The remote to use: the given one, or the one paired remote with ATVV
/// (waiting until one is paired; several need `--device`).
async fn pick_remote(clock: &Clock, adapter: &bluer::Adapter, given: Option<Address>) -> Result<Address> {
    if let Some(address) = given {
        return Ok(address);
    }
    let mut waited = 0u32;
    loop {
        match paired_remotes(adapter).await?.as_slice() {
            [address] => return Ok(*address),
            [] => {
                if waited % 12 == 0 {
                    log!(clock, "no paired remote with ATVV yet; pair it (omarchy bluetooth pair <MAC>)");
                }
                waited += 1;
                tokio::time::sleep(Duration::from_secs(5)).await;
            }
            several => bail!("several paired remotes offer ATVV ({several:?}); pass --device"),
        }
    }
}

async fn connect(clock: &Clock, given: Option<Address>) -> Result<(Address, Characteristic, Characteristic, Characteristic)> {
    let session = bluer::Session::new().await?;
    let adapter = session.default_adapter().await?;
    let address = pick_remote(clock, &adapter, given).await?;
    let device = adapter.device(address)?;
    let mut waited = 0u32;
    while !(device.is_connected().await? && device.is_services_resolved().await?) {
        if waited % 10 == 0 {
            log!(clock, "waiting for {address} to connect (press any key on the remote)");
        }
        waited += 1;
        tokio::time::sleep(Duration::from_secs(1)).await;
    }
    for service in device.services().await? {
        if service.uuid().await? != atvv::SERVICE {
            continue;
        }
        let (mut tx, mut audio, mut control) = (None, None, None);
        for characteristic in service.characteristics().await? {
            match characteristic.uuid().await? {
                atvv::TX => tx = Some(characteristic),
                atvv::AUDIO => audio = Some(characteristic),
                atvv::CONTROL => control = Some(characteristic),
                _ => {}
            }
        }
        log!(clock, "connected to {address}; ATVV service found");
        return Ok((
            address,
            tx.context("ATVV TX characteristic missing")?,
            audio.context("ATVV audio characteristic missing")?,
            control.context("ATVV control characteristic missing")?,
        ));
    }
    bail!("{address} has no ATVV service")
}

/// The remote's evdev node, found by its Bluetooth address (`uniq`). The
/// node is created a moment after the link comes up, so wait up to 10 s.
async fn open_keys(clock: &Clock, address: &Address, grab: bool) -> Result<evdev::Device> {
    let wanted = address.to_string().to_lowercase();
    for _ in 0..20 {
        for (path, mut device) in evdev::enumerate() {
            if device.unique_name().map(str::to_lowercase).as_deref() != Some(wanted.as_str()) {
                continue;
            }
            if grab {
                device.grab().with_context(|| format!("grab {}", path.display()))?;
            }
            log!(clock, "keys: {} ({}){}", path.display(), device.name().unwrap_or("?"), if grab { ", grabbed" } else { "" });
            return Ok(device);
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
    bail!("no input device with uniq {wanted}; is the udev rule installed?")
}
