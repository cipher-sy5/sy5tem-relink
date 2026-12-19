# Hardware log

## 2026-12-18 — Milestone 1: RC003 -> atvv-linux -> PipeWire -> WAV

Setup:
- atvv-linux `b3fe98e`, built locally (`cargo build --release -p atvv-daemon -p atvv-cli`,
  Rust 1.100.1 via mise, clang 23.1.5). Nothing installed system-wide; no
  udev rule, no systemd unit, no `~/.config/atvv`.
- `atvvd --device XX:XX:XX:XX:XX:XX --verbose` in the foreground.
- Remote: RC003, modalias `v2717p32B8d00A4`, already paired and bonded.

Observed:
- Notifications via AcquireNotify. CAPS_RESP
  `0b 01 00 00 03 00 78 00 00` -> v1.0, codec mask `0x03` (8 k + 16 k),
  hold-to-talk, 120-byte frames. Upstream's RC003 reported mask `0x02`
  (`0b 01 00 02 03 00 78 00 00`); this unit's firmware differs. The daemon
  selected ADPCM 16 kHz.
- PipeWire node `atvv-miremote-rc003` (`Audio/Source`, description
  "Xiaomi Bluetooth Remote 2 Pro (RC003)"). Default source unchanged.
- Input layer not active: `/dev/input/event28` is `root:input 0660` and the
  user is not in `input`, so the daemon logs `input node not ready` and the
  voice key's `KEY_F5` reaches the focused window.
- Three hold-to-talk presses: `AUDIO_START 04 03 02 0{1,2,3}` (stream id
  increments), each ended by `AUDIO_STOP 00 02`. No timeouts or link loss.

Recording `recordings/rc003-01.wav` (`atvvctl record --seconds 30`;
`pw-cat` exits 1 after a full write, which atvvctl tolerates by design):

| Utterance | Span | Length | RMS | Peak | Clipped |
|---|---|---|---|---|---|
| 1 (zh) | 4.6–9.1 s | ~4.5 s | -34.6 dBFS | 3881 | 0 % |
| 2 (zh/en) | 10.8–16.8 s | ~6.1 s | -35.0 dBFS | 6368 | 0 % |
| 3 (zh/en) | 18.4–23.0 s | ~4.5 s | -35.8 dBFS | 7986 | 0 % |

- All three utterances have speech-like statistics (zero-crossing rate
  1.2–1.5 k/s, frame-energy CV 0.65–0.91). No noise burst on the 2nd/3rd
  stream, so the per-stream decoder reset works on this firmware.
- Level is low (peak <= -12 dBFS) at `gain_db = 0`; upstream's unit hit full
  scale. Consider +10–12 dB gain or normalisation before ASR.
- Played back with `pw-play`: owner judged all three utterances clearly intelligible.

## Milestone 2 setup — RC003 → Hex via Omarchy dictation (2026-12-18)

System changes (all user-level, all reversible):

| Change | Revert |
|---|---|
| `systemctl --user enable hex.service` (symlink in `~/.config/systemd/user/graphical-session.target.wants/`) | `systemctl --user disable --now hex.service` |
| `omarchy-dictation-use hex` (`~/.config/omarchy/defaults/dictation`: `superwhisper` → `hex`) | `omarchy-dictation-use superwhisper` (not `omarchy default dictation …`, which runs the installer) |
| Hex `chinese_script`: `simplified` → `traditional_tw` | `hex settings set chinese_script simplified` |
| ~~`~/.config/systemd/user/hex.service.d/relink-mic.conf`: `PIPEWIRE_NODE=atvv-miremote-rc003`~~ (removed 2026-12-19, M3c) | — |
| `/etc/udev/rules.d/70-sy5tem-relink.rules` (root, via pkexec): `ATTRS{uniq}=="xx:xx:xx:xx:xx:xx"` → `TAG+="uaccess"`, so atvvd can grab the remote's evdev node (upstream rule matches VID/PID, which is 0000:0000 here) | delete it, `udevadm control --reload`, reconnect the remote |
| ~~`~/.config/atvv/daemon.toml`: `vinput = "off"`, `trigger_key = "none"`, `allow_exec = true`, `[recording] press/release = exec:omarchy dictation start/stop`~~ (removed 2026-12-19, M3c) | — |
| `~/.config/systemd/user/relinkd.service`, `~/.local/bin/relinkd`, and the udev rule above rewritten for the paired remote — all by `scripts/install.sh` (M4, 2026-12-20) | `scripts/uninstall.sh` |

Hex settings before the change: `backups/hex-settings.before.json`.

Notes:
- `omarchy install dictation hex` was not used: it runs `hex model install`
  without arguments, which can reset the selected model.
- Hex's `microphone` setting cannot select the atvv source (it pins only
  `device.api` alsa/bluez5 sources) and silently records from the system
  default instead. `PIPEWIRE_NODE` on the unit moves Hex's pipewire-alsa
  capture stream to `atvv-miremote-rc003` without touching the system default
  source. Side effect: keyboard dictation (Right Alt, Alt+Space) also records
  from the remote.
- With Hex's stream attached the source shows RUNNING, but atvvd keeps the
  BLE microphone closed (`streaming: false`) until the voice key is held.
- `hex transcribe` skips output steps, so it prints Simplified even with
  `traditional_tw`; dictation output is what matters.
- Smoke test without speech: `omarchy dictation start` → stop returns 0,
  Hex logs `discarded`.
- Recording-key actions (`[recording]` press/release) are dispatched from the
  HID voice-key edges, not from ATVV `AUDIO_START`/`STOP`
  (`daemon.rs` `on_voice_key`). Without evdev access they never run, F5 leaks
  to the focused window as `~`, and the remote sends only 0.1–0.5 s of audio
  per press (five presses logged 2026-12-19 21:20–21:21).
- `udevadm trigger --attr-match=uniq=…` matches only the parent `inputN`; the
  ACL appeared after triggering `/dev/input/event28` itself. atvvd then logged
  `input attached`; uinput stays unavailable, so other remote keys are grabbed
  and not re-emitted.

## Milestone 2 run — end to end (2026-12-19 21:28)

Hold voice key → atvvd `[recording]` exec → `omarchy dictation start/stop` →
Hex (Qwen3-ASR 1.7B, Vulkan, `traditional_tw`) → universal paste into foot.

| # | Hold (key edges) | Audio | Hex finish | stop exec (transcribe + paste) | Text (Hex history) | CER |
|---|---|---|---|---|---|---|
| 1 | 5.3 s | 6.33 s | 279 ms | 1.27 s | 今天天氣很好，我們來測試遙控器的語音輸入。 | 0 |
| 2 | 5.9 s | 6.47 s | 279 ms | 0.89 s | 幫我 review 一下這個 pull request，順便跑一下 unit test。 | 0 |
| 3 | 5.0 s | 6.07 s | 283 ms | 1.27 s | 把 config 裡的 timeout 改成三十秒，然後 commit。 | 0 |

- With evdev grabbed, each press is one ATVV session: `AUDIO_START` and the
  HID press arrive within 10 ms, `00 02` and the release likewise; no short
  spurious sessions.
- Audio is ~1 s longer than the hold: Hex's 450 ms pre-press buffer plus its
  release tail.
- `start` exec returns in ~65 ms. Release-to-paste is about 0.9–1.3 s,
  measured to the end of `omarchy dictation stop`.
- Hex applied `traditional_tw` in dictation; all three outputs are Taiwan
  Traditional and match the references exactly.
- Owner confirmed: text appeared correctly in the terminal with no stray `~`,
  and Hex's start/stop sounds play on the speakers (the `PIPEWIRE_NODE`
  drop-in does not affect playback).

## Edge cases (2026-12-19 21:32–21:36)

- Short utterance 「好。」: transcribed (audio 1.7 s, finish 120 ms).
- Tap without speech: discarded by Hex, nothing pasted.
- Two quick presses 「測試一」→「測試二」: in two of two tries at 21:32–21:33 the
  first press was **discarded by Hex's VAD** (`discarded dictation without
  detected speech`, level -21/-38 dBFS, audio ~2 s); the second transcribed.
  Not an overwrite. A retry at 21:35–21:36 (four presses, normal and slow)
  transcribed all four.
- A parallel `pw-record` of the atvv source showed that on some presses the
  source outputs ~0.7 s of underrun (exact zeros) after the first frame and
  then plays the utterance late, ~0.6 s past the key release, although atvvd
  received the frames in real time (frame counter steady). Hex stops ~0.55 s
  after `dictation stop`, so a short utterance can lose its end and fall under
  the VAD threshold. The stall's root cause in atvvd/PipeWire is not found.
- Workaround: `[recording] release` now runs `scripts/relink-dictation-stop`,
  which waits until atvvd's PCM queue (`audio.queued_samples`) is empty,
  capped at 1.5 s, logs the wait with `logger -t relink-dictation`, then runs
  `omarchy dictation stop`. Unverified whether the lag sits in that queue.

## Patched atvv-linux source callback (2026-12-19 22:15)

- Local patch: `crates/atvv-audio/src/source.rs` fills only
  `Buffer::requested()` frames per cycle (pipewire-rs feature `v0_3_49`)
  instead of the whole allocation. Before: atvv node ERR counter 3073 in
  `pw-top`; after: 0.
- Six quick presses (測試一/測試二 ×3) with `relink-dictation-stop`: waits
  1.08/1.49/1.54(cap)/1.10/0.87/1.52 s; the queue now drains, but ~1 s of
  backlog is still present at each release, formed at stream start (cause
  unknown).
- Results: 4 correct; press 3 produced 「測試一，測試二。」 and press 4 was
  discarded. The release wait kept Hex recording into the next press, and
  atvvd runs one exec at a time, so press 4's `start` queued behind press 3's
  `stop`.
- Conclusion: slicing a continuous PipeWire source by key-edge timing is
  inherently racy. ATVV already delimits each utterance
  (`AUDIO_START`…`AUDIO_STOP`); the next design should transcribe per
  session instead.

## M3a — relinkd capture, one WAV per ATVV session (2026-12-19 22:5x)

`relinkd capture` (BlueZ AcquireNotify on control and audio, `GET_CAPS`,
fresh IMA decoder per `AUDIO_START`, evdev read by `uniq`); atvvd stopped.
CAPS_RESP `0b 01 00 02 03 00 78 00 00` both runs.

| Run | # | Session | Audio | Hex `/streams` + s2twp |
|---|---|---|---|---|
| ungrabbed | 1 | 0.64 s | 0.45 s | (empty) |
| ungrabbed | 2 | 5.16 s | 5.03 s | 今天天氣很好，我們來測試遙控器的語音輸入。 |
| ungrabbed | 3 | 1.36 s | 1.25 s | 測試儀。 |
| ungrabbed | 4 | 1.76 s | 1.61 s | 測試二。 |
| grabbed | 1 | 5.94 s | 5.78 s | 今天天氣很好，我們來測試遙控器的語音輸入。 |
| grabbed | 2 | 1.62 s | 1.47 s | 測試一。 |
| grabbed | 3 | 1.92 s | 1.76 s | 測試二。 |

- `AUDIO_START` and the HID key-down arrive within 2 ms; `AUDIO_STOP` and
  key-up within 1 ms. Each hold is exactly one session, with or without the
  grab: the grab does **not** affect session length. The 0.1–0.5 s sessions
  of 2026-12-19 21:20 came from something else under atvvd (not found).
- **No audio frames arrive after `AUDIO_STOP`.** The utterance is complete at
  the stop; no tail handling is needed.
- The first frame can arrive just **before** its `AUDIO_START` (grabbed #1,
  same millisecond). relinkd now prepends frames that arrived ≤100 ms before
  the start, so the decoder starts on the first frame.
- Audio is ~130–160 ms shorter than the session: the remote's first frame
  arrives that long after the key-down.
- Quick consecutive presses (0.66 s apart) produced separate, complete files.
- Some sessions start with a click: peak 29k–32.7k in the first 30 ms
  (ungrabbed #3, #4; grabbed #3). Recognition was unaffected.
- 「測試一」 alone was once recognised as 「測試儀」: a short-phrase ASR
  ambiguity, not a capture problem.
- Sessions were ≤6 s, so whether `MIC_EXTEND` is needed is still untested.

## M3b — relinkd run: Hex `/streams` → s2twp → paste → clipboard restore (2026-12-19 23:0x)

`relinkd run --device XX:XX:XX:XX:XX:XX --save recordings/m3b` (keys grabbed).

| # | Utterance | Audio | Text | Transcribed after release | Pasted after release |
|---|---|---|---|---|---|
| 1 | long zh/en | 4.80 s | 幫我 review 一下這個 pull request，順便跑一下 unit test。 | 253 ms | ~434 ms |
| 2–9 | 測試一 / 測試二 ×4, quick pairs | 0.66–1.22 s | 測試一。/ 測試二。 in order, 8 of 8 | 129–138 ms | ~308–324 ms |
| 10 | tap, no speech | 0.74 s | (none: Hex returned empty) | 6 ms | — |
| 11 | long zh/en, browser field | 3.63 s | 把 config 裡的 time out 改成三十秒，然後 commit。 | 264 ms | ~456 ms |

- Quick pairs: the next press often started while the previous paste was
  still in progress (e.g. #3 started 40 ms before #2 was pasted); every
  utterance was kept and pasted in order.
- Clipboard: SHA-256 prefix of the clipboard text identical before and after
  the run (`ab3d79cd…`); restore delay 500 ms after the paste keystroke.
- A single frame sometimes arrives right after `AUDIO_STOP` (0–1 ms; #6,
  #10, #11). It is currently dropped (~15 ms). M3a saw none.
- `MIC_EXTEND` is sent on the 10 s timer whenever a session is open at the
  tick; the remote accepted it without effect on the session.
- Start clicks (peak 32 767) in 7 of 11; recognition unaffected.
- 「timeout」 came out as 「time out」 once: ASR spacing, not capture.

## M3c — service and retiring Milestone 2 (2026-12-19 23:15, in progress)

- relinkd: connects first, then grabs the evdev node (waits up to 10 s for
  it); on SIGTERM or a dropped link it lets the worker finish queued
  utterances, then exits; `MIC_EXTEND` timer now restarts with each session.
- `packaging/relinkd.service` installed as
  `~/.config/systemd/user/relinkd.service` and enabled
  (`WantedBy=graphical-session.target`, `Restart=always`, `RestartSec=2`,
  `StartLimitIntervalSec=0`). Revert: `systemctl --user disable --now
  relinkd.service` and delete the file.
- Retired Milestone 2: deleted `~/.config/atvv/daemon.toml` (and the empty
  `~/.config/atvv`), `~/.config/systemd/user/hex.service.d/relink-mic.conf`,
  `scripts/relink-dictation-stop`; restarted hex.service. Hex's capture stream
  is back on the default source (ROG Throne). Kept: Hex as Omarchy's dictation
  backend, `chinese_script = traditional_tw`, the udev rule.
- Forced disconnect (`bluetoothctl disconnect`): relinkd exited on the lost
  input node, systemd restarted it 2 s later; the remote reconnected by
  itself, its node came back as `event21`, the udev rule applied, and
  relinkd was ready 2.5 s after the restart.
- Idle: the remote never dropped the link on its own. Its input node lived
  from 2026-12-17 23:24 until the forced disconnect on 12-19 23:15 (~48 h).
- Suspend/resume (12-19 23:26:27 → 23:27:05): on resume the remote's node
  vanished and relinkd exited (`No such device`); systemd restarted it 1 s
  after the system woke, the remote had already reconnected (node `event21`,
  now `2717:32B8`), and relinkd was ready 0.7 s later. The first press after
  wake (~70 s later) was complete: 119 frames, 1.8 s audio, "休眠後測試。",
  pasted 343 ms after release, clipboard restored.

## M3d — RC003 key codes (2026-12-20 00:31)

All keys arrive on the one HID node (`hid-generic`, keyboard usage page 0x07),
logged by relinkd (`key`, and `scan` = MSC_SCAN). Every key has its own code.

| Key | Code | Name | Scan |
|---|---|---|---|
| Power | 116 | `KEY_POWER` | 0x70066 |
| Voice | 63 | `KEY_F5` | 0x7003e |
| Up / Down / Left / Right | 103 / 108 / 105 / 106 | `KEY_UP/DOWN/LEFT/RIGHT` | 0x70052 / 0x70051 / 0x70050 / 0x7004f |
| OK | 28 | `KEY_ENTER` | 0x70028 |
| Back | 158 | `KEY_BACK` | 0x700f1 |
| Home | 102 | `KEY_HOME` | 0x7004a |
| Volume + / − | 115 / 114 | `KEY_VOLUMEUP/DOWN` | 0x70080 / 0x70081 |
| TV | 41 | `KEY_GRAVE` | 0x70035 |
| Menu | 127 | `KEY_COMPOSE` | 0x70065 |

- The TV key types `` ` `` when ungrabbed: one source of the stray `~`/`` ` ``
  seen in Milestone 2.
- logind on Omarchy has `HandlePowerKey=ignore`, so the remote's power key
  cannot shut the laptop down even while relinkd is not grabbing.
- A voice-key tap opens a ~140 ms session with one frame; relinkd reports
  "no speech" and pastes nothing.

## M3d — key actions (2026-12-20)

- Chords: holding one key and pressing another sends only the first; the
  second never arrives (Menu+Up, Back+OK, Home+Vol+). One key, one action.
- Mapping (`src/keys.rs`, final below): Menu = Escape; OK = Return; arrows = arrows (repeat while
  held); Vol+ / Vol− = next / previous herdr agent; Home = next agent that is
  `blocked`, else `done`; Power and TV do nothing. Keys go through the worker
  queue, so OK pressed right after speaking acts after the paste.
- Keys are sent with `hyprctl dispatch 'hl.dsp.send_key_state(...)'` (as
  Omarchy's universal clipboard bindings do): Return, Escape, Up, Down and
  BackSpace verified in a test window; 10 BackSpaces take ~110 ms, none lost.
- herdr is reached through its CLI from the systemd service (default socket
  `~/.config/herdr/herdr.sock`); its window is found as the Hyprland client
  that is an ancestor of the `herdr` client process.
- First run (Left/Right on agents, volume on Vol±): delete 7 characters, then
  "nothing to delete"; Return after "第二句。"; Up/Down/Escape; agent cycling;
  Home walked w2 → w5 → w6 (`done`) then "none". The user then moved agent
  switching to Vol± and gave the arrows back their keys; volume control dropped.
- Back then became a plain BackSpace (repeats while held), more general than
  deleting the last dictation; the undo code was removed.
- Vol+ / Vol− swapped to previous / next agent (Vol− walks down herdr's list).
- Home became Escape and Menu was left free; the jump to the next
  `blocked`/`done` agent was removed (Vol± already switch agents).

## M4 — install script (2026-12-20)

- `relinkd run` without `--device` picks the one paired BlueZ device whose
  UUIDs include the ATVV service; `relinkd find` prints them. The unit no
  longer names an address or the build directory.
- A name- or VID/PID-based udev rule was dropped: `udevadm info -a` does not
  show the non-ASCII `name` attribute, so a name match could not be checked,
  and the VID/PID varies between connections. `scripts/install.sh` writes
  the `uniq` rule for each paired remote instead.
- The owner ran `scripts/install.sh` (01:54): binary in `~/.local/bin`
  (identical to the build), unit enabled, rule rewritten (same match line),
  node ACL `user:<user>:rw-`. relinkd found `XX:XX:XX:XX:XX:XX` by itself
  and connected in 32 ms; the next utterance was transcribed and pasted
  378 ms after release.

## Long holds and Hex stopped (2026-12-20 01:56–02:03)

- Hold of 14.0 s without speaking: `MIC_EXTEND` at 10 s, 927 frames
  (13.9 s), released normally; Hex skipped it as no speech
  (`skipped a whole-clip run with no speech`), nothing pasted. Correct.
- Hold of 23.7 s counting 一 to 三十: `MIC_EXTEND` at 10 s and 20 s, 1573
  frames (23.6 s), `AUDIO_STOP 00 02` on release; transcribed in full
  (二十一… written 二一…) 1.08 s after release, pasted at 1.26 s.
- `hex.service` stopped: the next utterance logged "Hex is not running
  (local-api.json missing)" and showed a critical notification; nothing was
  pasted and relinkd kept running. Hex was started again afterwards.

## Hex vocabulary (2026-12-20)

- Before: 「GitHub」 came out as 結合 / 結核 / 幾盒, Claude as Cloud, Codex as
  Codeless.
- `hex vocabulary add` GitHub, Claude, Codex, herdr, Omarchy (Hex's global
  list, also used by its keyboard dictation; revert with
  `hex vocabulary remove <term>`). The `/streams` path relinkd uses applies it:
  「把城市推上GitHub，再讓Claude和Codex看一下。」 — all three names right;
  程式 → 城市 was a homophone. Adding 程式 to the vocabulary fixed it:
  「把程式推上 GitHub。」 herdr and Omarchy not yet heard.

## M5 mouse mode (2026-12-20)

- Hyprland 0.57.2 accepts a `wlr-virtual-pointer`: a 40, 40 px motion moved
  `hyprctl cursorpos` by exactly 40, 40 and back (no extra acceleration).
- The owner tried it on the remote and reported no problems. The log has one
  mouse mode session of 85 s without pointer errors. It has no dictation
  during that session, so dictating in mouse mode is not confirmed.
