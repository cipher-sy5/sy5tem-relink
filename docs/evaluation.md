# Existing projects: evaluation and build-vs-reuse decision

Date: 2026-12-17. Source review only; nothing below has been run on this
machine's RC003 yet. Repos were read at these commits:

| Project | Commit | Lang | License | Activity |
|---|---|---|---|---|
| YangtseSu/atvv-linux | b3fe98e | Rust | GPL-3.0-or-later | ~185 commits since 2026-10-29, 1 author |
| b0o/ATVVoice | 0e8f641 | Rust | MIT | ~87 commits, 24 stars, 19 open issues |
| kehao-playground/omaremote | 36f7d8d | JS/QML/bash | GPL-3.0 | ~206 commits, last push 2026-10-16 |
| fan-tastic-z/sayall-omarchy | 4d10971 | Rust/QML | "MIT" in Cargo.toml, no LICENSE file | ~30 commits over 2 days |
| poppinyunhai/xiaomi-remote-linux | be34d0b | Python | MIT | 3 commits |
| goodtiger/mi-remote-linux | 2ee437d | Python | MIT | ~23 commits |
| HD838A/remote-mic-app (SayAll) | b5fc545 | Swift (macOS) | GPL-3.0 | 3.3k stars, very active |
| peteonrails/voxtype | 2b5eca0 | Rust | MIT | 1.9k stars, v1.3.2 |
| vinput-universe/vinput | 1aa52df | C++ | GPL-3.0 | 686 stars, v3.0.1 |

## 1. Facts about this machine

Verified on 2026-12-18:

- Omarchy 4.6.1-1, kernel 7.3.6-47-omarchy, aarch64. Hyprland 0.57.2 with Lua
  config (`~/.config/hypr/*.lua`). PipeWire 1.6.12, BlueZ 5.88.
- CPU 20 cores (Cortex-X925 + Cortex-A725). 120 GiB RAM visible; at check
  time 84 GiB used, 35 GiB available (other workloads, e.g. local models).
- GPU: RTX Spark N1X, compute capability 12.1, driver 620.85.02, `libcuda.so`
  present. CUDA toolkit is **not installed** (`cuda` 13.5 is in `extra`);
  no CUDA build of onnxruntime is packaged for aarch64. GPU ASR is untested.
- Fcitx5 running (`QT_IM_MODULE=fcitx`, `XMODIFIERS=@im=fcitx`,
  `GTK_IM_MODULE` unset, i.e. GTK uses Wayland text-input).
- Python 3.14.10: Python-based options depend on cp314 aarch64 wheels.
- herdr 0.9.5. Default PipeWire source is a USB headset; it must stay default.

- RC003 `XX:XX:XX:XX:XX:XX` is paired, bonded, trusted, connected; battery 100 %.
- BlueZ modalias `v2717p32B8d00A4`; ATVV service `ab5e0001-5a21-4f05-bc7d-af01f617b664` present.
- The kernel HID node (via uhid) reports **Vendor=0000 Product=0000**, name
  `小米蓝牙语音遥控器`, `Uniq=xx:xx:xx:xx:xx:xx`. Anything that matches the
  evdev node by VID/PID (udev rules, hwdb, keyd `[ids] 2717:32b8`) will miss it.
- `/dev/input/event*` is `root:input 0660`; `/dev/uinput` is `root 0600`; the
  user is not in `input`.
- Omarchy ships a pluggable dictation contract: `omarchy dictation start|stop|toggle`
  dispatches to `omarchy-dictation-<backend>` on `PATH`, and loads optional
  `~/.config/<backend>/shortcuts.lua` (`/usr/share/omarchy/bin/omarchy-dictation`,
  `/usr/share/omarchy/default/hypr/dictation-backend.lua`).
- Available aarch64 packages: `voxtype-bin` 1.3.2 (omarchy repo, CPU only),
  `opencc` 1.4.2, `wtype`, `ydotool`, `cuda` 13.5, `clang`. Not packaged:
  vinput (Arch PKGBUILD is `x86_64` only), sherpa-onnx, whisper.cpp.
- Rust crates exist for every layer: `bluer` 0.17, `pipewire` 0.10, `evdevil` 0.5,
  `sherpa-onnx` 2.0.4 (official k2-fsa), `whisper-rs` 0.16, `ferrous-opencc` 0.4
  (pure Rust). Neither atvv-linux nor ATVVoice is on crates.io.

## 1b. Omarchy's own stack (verified 2026-12-18)

Packages and tooling:
- Channel `rc`; repo `[omarchy]` at `pkgs.omarchy.org/rc/aarch64` (529 pkgs)
  on top of Arch Linux ARM. Install with `omarchy pkg add` (repo) or
  `omarchy pkg aur add`; dev runtimes with `omarchy install dev-env <lang>`
  (mise). Omarchy ships its own `cuda` 13.4.2 (extra has 13.5).
- Native apps follow C++/Qt Quick (`omarchy-make-app`); shell plugins are
  QML in `~/.config/omarchy/plugins/<id>/manifest.json` (kinds `bar-widget`,
  `service`).
- `omarchy bluetooth …` and `omarchy audio input set default …` wrap BlueZ and
  PipeWire.
- `omarchy models` serves local LLMs (text/image/video/music, no speech
  category). Currently running: Qwen4 35B-A3B NVFP4 at
  `http://127.0.0.1:11438/v1` — this is the 84 GiB in use, and is available
  for optional LLM post-processing.

Dictation is a first-class Omarchy feature:
- `omarchy dictation start|stop|toggle` → `omarchy-dictation-<backend>`;
  backends `superwhisper` (current default, **not installed**), `voxtype`,
  `hex`. Selected in `~/.config/omarchy/defaults/dictation`.
- Bindings (`default/hypr/bindings/dictation.lua`): Right Alt held =
  push-to-talk (`o.bind_hold` → start/stop), Alt+Space = toggle. Bound only
  when the backend's program exists.
- Terminal-aware paste: `omarchy-clipboard-paste-text --universal` →
  `hyprctl dispatch o.universal_paste` (Ctrl+Shift+V in terminals, Ctrl+V
  elsewhere). Hex's adapter uses it.

The three packaged backends (aarch64, read from packages, not run):

| | Hex (`hex-bin` 3.8.1) | Superwhisper (`superwhisper-bin` 1.4.1) | Voxtype (`voxtype-bin` 1.3.2) |
|---|---|---|---|
| License | MIT, open source (anomalyco/hex, Rust, 10.9k stars) | proprietary | MIT |
| Models | Whisper, Parakeet, SenseVoice, Qwen3-ASR, Canary, Moonshine, ... | Whisper, Parakeet, SenseVoice, Canary, Moonshine (onnxruntime 1.24) | Whisper, SenseVoice, Paraformer, ... |
| zh-TW output | built in: `chinese_script = TraditionalTw` (ferrous-opencc) | strings mention zh-TW / traditional; unverified | none; needs `post_process` → opencc |
| Mic selection | pactl source descriptions, but only `device.api` alsa/bluez5 sources are pinnable (`src/linux/input/route.rs:179`); a virtual source such as atvv's is not. Workaround: `PIPEWIRE_NODE` on hex.service (verified 2026-12-18) | via WirePlumber (unverified) | ALSA names only |
| GPU on N1X | Vulkan with CPU fallback (`nvidia_icd.json` present) | Vulkan build (`portable-vulkan`) | CPU only on aarch64 |
| Text commit | wtype / paste; Labs: input-method v2 (yields to fcitx) | fcitx5 addon (`libsuperwhisper-fcitx5.so`) + paste | wtype / paste |
| Control | `hex dictation start/stop [--print]`, `hex status --json`, `hex transcribe <file>` | `superwhisper start/stop/record` | `voxtype record start/stop` |

## 2. RC003 behaviour the design must respect

Corroborated by at least two independent projects' hardware notes (atvv-linux
evidence doc, OmaRemote spec, mi-remote-linux, SayAll):

1. **Voice key is not a usable hold signal on HID.** It emits `KEY_F5` (some
   firmware `KEY_F9`) as a ~0 ms press/release pulse, plus spurious
   release/press cycles every ~449 ms. Push-to-talk must be driven by ATVV
   `AUDIO_START` (reason HTT) / `AUDIO_STOP` reason `0x02`, not by evdev.
2. **Host `MIC_OPEN` alone produces no audio.** The mic streams only while the
   physical key is held.
3. **No `AUDIO_SYNC` at stream start.** The ADPCM decoder must be reset on
   every `AUDIO_START`; otherwise every stream after the first decodes as noise
   (OmaRemote patches ATVVoice for exactly this).
4. **Audio-start latency** ~155 ms median from press to first frame;
   `preopen_mic` style arming removes it (atvv-linux measurement, n=25).
5. Frames are bare 120-byte IMA ADPCM, 240 samples = 15 ms at 16 kHz. Treat a
   packet as `AUDIO_SYNC` only by exact length (3 or 7 bytes); a real frame can
   start with `0x0A`.
6. Keepalive `MIC_EXTEND` every 10 s for long holds. `AUDIO_STOP 0x08` means
   transfer timeout / link loss.
7. Key table (evdev): power 116, voice 63 (F5) / 67 (F9), up 103, down 108,
   left 105, right 106, ok 28, back 158, home 102, menu 127 (COMPOSE),
   tv 41 (GRAVE), vol+ 115, vol- 114. Single-key rollover: no chords.
8. AcquireNotify is exclusive: only one bridge can own the remote at a time.

## 3. Per-project verdict

### atvv-linux — best ATVV implementation; heavy for this goal
- Correct on every RC003 point above (decoder reset at stream start,
  `daemon.rs:597`; length-checked sync; HTT stop without `MIC_CLOSE`; keepalive;
  reconnect with link generations). `#![forbid(unsafe_code)]`, ~8 non-test unwraps.
- Device discovery matches by name *and* Bluetooth address via `uniq`, so it
  will find this remote, but its udev rule (VID/PID or `MI RC*`) will not grant
  access; needs an extra name rule or the `input` group.
- No ASR. Hands off to fcitx5-vinput (trigger key or D-Bus) or `exec:` hooks.
- ~32k LOC; only ~28 % is the core (protocol 2.0k, bluez 1.3k, audio 0.8k,
  input 4.7k). GUI 10k, daemon 6k, config/cli/mcp 6k.
- Best used as: the reference implementation, or as-is for hardware validation.
  Reusing code makes the result GPL-3.0-or-later.

### ATVVoice — clean MIT bridge, wrong for RC003 without a patch
- Generic ATVV v0.4/v1.0 bridge to a pipewire-rs source; no buttons, no ASR.
- Does not reset the decoder on `AUDIO_START` (`v10.rs:167`): broken on RC003
  as shipped. RC003 is not in its supported list.
- Binary-only crate (no `lib.rs`). MIT protocol + ADPCM code (~1.1k LOC, ~190
  tests) is the only permissively licensed Rust ATVV code available.

### OmaRemote — best Omarchy UX, fragile stack
- Omarchy shell plugin (service + bar widget) that orchestrates keyd (root) +
  patched ATVVoice + Voxtype + an `~/.asoundrc` PipeWire alias (Voxtype only
  opens ALSA names).
- keyd `[ids] 2717:32b8` likely will not match here (kernel reports 0000:0000).
- README lists an open "mic does nothing, cause unknown" bug.
- Valuable as reference: measured RC003 facts, Hyprland Lua `hl.dsp.*` dispatch
  notes (`send_key_state` instead of wtype, which drops release edges), setup /
  doctor / uninstall-with-backups UX. GPL-3.0.

### sayall-omarchy — closest shape to the goal, do not use
- Single Rust daemon (bluer ATVV, pipewire-rs source, evdev grab + gesture FSM,
  uinput) with a Quickshell widget: architecturally what a rewrite would look like.
- But: decoder resets only on a `0x0A` packet (RC003 never sends one) and
  `parse_sync` treats any >=7-byte `0x0A…` packet as sync; sends host
  `MIC_OPEN` that RC003 ignores; config file contradicts code defaults.
- Contains a reverse-engineered Doubao IME cloud client that registers a fake
  Android device (`crates/sayall-asr/src/lib.rs:1-14`). Conflicts with the
  offline/privacy goal and carries ToS risk.
- Invasive installer: D-Bus policy for org.bluez, `EnableExperimental` in
  `/etc/bluetooth/main.conf`, group changes; uninstall leaves some behind.
- No LICENSE file; reading for ideas only.

### mi-remote-linux — best end-to-end logic, wrong language
- Python, but the only project that does the full chain in one process:
  bleak ATVV -> in-memory PCM -> resident sherpa-onnx Paraformer (~0.04 RTF on
  their machine) -> `wl-copy` + paste. Evdev grab of the RC003 only, matched by
  VID/PID **or** the Chinese name, unmapped keys re-emitted via uinput.
- Good details to port: frame accumulator that probes 120 vs 126-byte frames,
  20–170 ms tail drain after `AUDIO_STOP`, decoder reset per utterance,
  tap/hold/double timings. Their A/B: faster-whisper wrong on Chinese,
  Paraformer right.
- No OpenCC; Paraformer outputs Simplified. Clipboard is clobbered, not restored.

### xiaomi-remote-linux — installer glue only
- Downloads ATVVoice v0.2.0 .deb, wires fcitx5-vinput to `F5` in Hold mode
  (incompatible with the pulse voice key), hwdb + `find_device` by VID/PID
  (both miss here). Useful only for its scancode table and the XKB `+8` note.

### SayAll (remote-mic-app) — UX reference
- macOS bridge to a loopback mic; holds Fn/Globe so a third-party dictation app
  does the ASR. Pre-roll buffer, drain-before-release, ~0.3 s double / ~0.55 s
  long-press timings. No ASR of its own; LLM post-processing is private.

### Voxtype vs Vinput (ASR + text commit layer)

| | Voxtype | Vinput |
|---|---|---|
| Use remote's source | ALSA name only; needs `.asoundrc` alias | Pulse source name, or raw PCM fd via D-Bus `TranscribeStream` |
| External PTT | `voxtype record start/stop` (signals) | D-Bus `StartRecording/StopRecording`, CLI |
| CJK commit | wtype / paste (IME interaction unverified) | fcitx5 `commitString` (best for CJK; IM-aware apps only) |
| Models | Whisper, SenseVoice, Paraformer (own `ort` code) | sherpa-onnx: SenseVoice, Paraformer, FireRed, Qwen3-ASR, ... |
| Traditional zh | `[output.post_process] command` -> `opencc -c s2twp.json` | none; awkward |
| aarch64 | packaged, CPU only | x86_64 PKGBUILD; generic tarball, CPU only |
| Omarchy | native: `omarchy dictation` backend + plugin | none |

## 4. Gaps no existing project fills

- Traditional Chinese (Taiwan) output: nobody runs OpenCC.
- A single process for the RC003: every reuse path stacks 2–4 daemons
  (bridge + Voxtype/vinput + keyd/fcitx), each with its own config and
  failure mode, joined by signals, `exec:` hooks or D-Bus.
- Pre-roll buffering tied to ATVV events: with a PipeWire source in the
  middle, the consumer must already be recording when `AUDIO_START` arrives,
  or the first word is lost.
- Device access on this machine: every packaged udev/hwdb/keyd rule keys on
  VID/PID, which the kernel node does not report.

## 5. Recommendation

Revised 2026-12-18 after reviewing Omarchy's own dictation stack (1b).

**Write a small Rust daemon for the remote only, and plug it into Omarchy's
dictation system instead of building our own ASR and text-insertion layer.**
Hex is the first backend to evaluate.

Omarchy already provides most of what section 4 listed as missing:
- Hex has built-in Traditional (Taiwan) output (ferrous-opencc), accepts a
  PipeWire source by name, runs SenseVoice / Qwen3-ASR / Whisper with Vulkan,
  is MIT-licensed, and is wired into `omarchy dictation`.
- Omarchy owns push-to-talk bindings, backend switching, and terminal-aware
  paste.
- Writing our own ASR, OpenCC and injection would duplicate a packaged,
  actively maintained stack and drift from Omarchy updates.

What no Omarchy component covers, and so is ours:
1. **ATVV bridge**: BlueZ GATT, decoder reset on `AUDIO_START`, length-checked
   sync, keepalive, tail drain, reconnect -> a PipeWire `Audio/Source`
   (e.g. `relink-rc003`) that is never made the default source.
2. **PTT edges**: `AUDIO_START` -> `omarchy dictation start`,
   `AUDIO_STOP` (+ drain) -> `omarchy dictation stop`. The backend stays
   swappable.
3. **Buttons**: evdev grab of the remote's node only (matched by `uniq` /
   name, not VID/PID), gestures with the RC003 latch, actions via Hyprland Lua
   dispatch and herdr.
4. **Packaging the Omarchy way**: systemd user unit, one udev rule by name,
   optional QML bar plugin (connection, battery, recording), uninstallable.

That is roughly the atvv-linux core (protocol + bluez + audio + input) minus
its GUI, MCP and layouts, so the license question remains (see below).

Proposed order:
1. **Milestone 1:** build atvv-linux, record and play back RC003 WAVs.
2. **Backend bake-off with no new code:** install `hex-bin` (and optionally
   `superwhisper-bin`), run `hex transcribe <wav>` on the recordings with
   SenseVoice, Qwen3-ASR and Whisper, Traditional (Taiwan) on. Measure
   accuracy, latency, Vulkan vs CPU on N1X.
3. **End-to-end with glue only:** point Hex's microphone at the atvv-linux
   source, drive `omarchy dictation start/stop` from atvvd's
   `[recording] press/release` `exec:` hooks, and test text insertion with
   Fcitx5+Chewing in foot (Claude Code, Codex), browser and a GTK app.
   Measure first-word loss.
4. **Only then write `relinkd`**, replacing atvv-linux with the single-device
   bridge above, if step 3 shows atvv-linux is too heavy or the glue is
   fragile. If atvv-linux + Hex + glue is good enough, keep it and write only
   the missing pieces.

Open decisions for the owner:
- **License**: copying atvv-linux code makes the project GPL-3.0; ATVVoice
  (MIT) needs RC003 fixes; writing from the spec keeps the choice open.
- **Backend**: Hex (open source) vs Superwhisper (proprietary, current
  Omarchy default, has a fcitx5 addon). Changing the default dictation
  backend affects Right Alt / Alt+Space as well.
- **Microphone sharing**: if the backend's mic is the remote's source,
  keyboard-triggered dictation also listens to the remote (silence unless its
  key is held). Decide whether to switch the mic per session or accept that.

## 6. Not verified

- Anything on this RC003: CAPS, MTU, fragmentation, audio quality, key codes.
- That BlueZ keeps `uniq` stable across reconnects (seen once).
- ASR accuracy for Taiwanese Mandarin and latency on N1X; CUDA for
  onnxruntime / whisper.cpp on N1X.
- wtype / paste behaviour with Fcitx5+Chewing on Hyprland 0.57.
- Whether vinput's fcitx addon commits results from externally started sessions.
- Hex, Superwhisper and Voxtype were inspected from their packages and docs,
  never run here. Hex's Linux build is a beta; its Vulkan path on the N1X
  driver, its Chinese accuracy, and its input-method Labs feature (documented
  as not yet verified on a real compositor) are unknown.
- Superwhisper's zh-TW and fcitx5 support are inferred from binary strings.
- Commit counts are from the GitHub API; clones were shallow.
