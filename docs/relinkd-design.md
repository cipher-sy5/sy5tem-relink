# relinkd — design (2026-12-19, updated 2026-12-20)

Status: approved 2026-12-19 (decisions in §6). M3a–M3d implemented and
tested on this machine (`hardware-log.md`); M4 install script done
(`README.md`, `portability.md`).

## 1. Goal

One small user daemon that turns the Xiaomi RC003 into a push-to-talk
dictation key for AI-coding sessions: hold the voice key, speak mixed
Chinese/English, release, and Taiwan-Traditional text lands in the focused
window (terminal-aware). Offline, local, reversible.

Out of scope for the first version: other remotes, multiple devices, a GUI,
wake words, live partial text.

## 2. Why not keep atvv-linux + Hex dictation

Milestone 2 (see `hardware-log.md`) works for single presses: 3/3 sentences
exact, ~1 s release-to-paste. It fails on quick consecutive presses, and the
cause is structural:

- atvvd exposes the remote as a continuous PipeWire source. Hex records that
  source between `omarchy dictation start` and `stop`, which atvvd runs on
  the HID key edges. The utterance is therefore cut by **timing**.
- The source sometimes plays out ~0.7–1 s behind the remote (backlog formed at
  stream start, cause not found; a local patch removed the node's xruns but
  not the backlog). Stopping on release cuts the end of short utterances; Hex
  then discards them as "no speech".
- Waiting for the backlog to drain fixes the cut but keeps Hex recording into
  the next press. atvvd runs one exec at a time, so the next `start` queues
  behind the previous `stop`: two utterances merge and the second is lost
  (observed 2026-12-19 22:15).

ATVV already delimits each utterance (`AUDIO_START` … `AUDIO_STOP`). If the
daemon collects exactly the frames of one session and hands that buffer to the
recogniser, there is no timing to get wrong and consecutive presses cannot
bleed into each other.

## 3. Verified building blocks (2026-12-19)

| Need | Choice | Evidence |
|---|---|---|
| Recognition | Hex local API `/streams` on the model Hex already holds (Qwen3-ASR 1.7B, zh) | u2/u3 clips: push 2–8 ms, `finish` 258–271 ms, text identical to dictation's raw text. 1 s of silence → `""` in 2 ms. Discovery `~/.local/share/hex/local-api.json` (port + bearer token, owner-only). Hex docs call it the stable API of its planned engine service. |
| Traditional Chinese | `ferrous-opencc` 0.4 (Apache-2.0), `s2twp` | Same library Hex uses for `chinese_script = traditional_tw`. `/streams` never applies `chinese_script`, even with `?process=global` (tested with Labs › Process API transcripts on, then turned off again), so relinkd must convert. CLI `opencc -c s2twp.json` gives the same result. |
| Text insertion | `omarchy-clipboard-paste-text --universal <text>` | What Omarchy's Hex adapter uses: Ctrl+Shift+V in terminals, Ctrl+V elsewhere. Confirmed in foot by the owner. |
| BLE / GATT | `bluer` 0.17 (BlueZ D-Bus, BSD-2-Clause) | Pure Rust over D-Bus; the remote is already paired and trusted in BlueZ. |
| Keys | `evdev` 0.13 (Apache-2.0 OR MIT), grab by `uniq` | udev rule `70-sy5tem-relink.rules` already gives the seat user the node; atvvd grabbed it successfully. |
| HTTP | `ureq` 3 (MIT OR Apache-2.0), blocking, localhost only | — |

## 4. Architecture

```
RC003 ──BLE──► relinkd ──HTTP──► Hex /streams ──► text
  │             │  ATVV session = one utterance           │
  │             │  IMA ADPCM → 16 kHz s16                  ▼
  └─HID evdev──►│  (grabbed: F5 swallowed,          s2twp (ferrous-opencc)
                │   other keys → worker queue)             │
                │                                          ▼
                │                    save clipboard, wl-copy, o.universal_paste,
                │                    restore clipboard
                └─► key actions: hl.dsp.send_key_state, herdr agent focus
```

Single process, three threads or tasks:

1. **Link**: connect to the configured address through BlueZ, subscribe to
   audio (`…0003`) and control (`…0004`), write `CAPS` to TX (`…0002`), track
   `ready`. Reconnect when BlueZ reports the device again.
2. **Session**: on `AUDIO_START` (`04 …`) reset the ADPCM decoder (the RC003
   never sends `AUDIO_SYNC`) and start a new utterance buffer; decode each
   120-byte frame into it; send `MIC_EXTEND` (`0E`) every 10 s while
   streaming; on `AUDIO_STOP` (`00 02`) or timeout (`00 08`) close the buffer
   and hand it to the worker.
3. **Worker**: per utterance, in order: `POST /streams` (s16le, 16 kHz,
   `model`/`language` pinned to the configured ones) → one `audio` request →
   `finish` → `s2twp` → paste. Empty text → do nothing. Utterances queue, so
   a press during the previous transcription is kept and pasted after it.
   Key actions go through the same queue, so OK pressed right after speaking
   acts after the paste (§6, decision 2).

Pushing the whole buffer at the end is deliberate: `finish` costs ~0.27 s for
6 s of speech, and only one stream may be live at a time (`409 stream-busy`).
Live push during the hold is a later optimisation, not needed for the latency
target.

Errors are visible, never silent: Hex not running, token missing, model
mismatch (`409 model-mismatch`), or BLE down → one desktop notification
(`omarchy notification send`) and a log line; the utterance is dropped, not
guessed.

Process lifecycle (M3c): relinkd waits for the remote to connect, grabs its
evdev node (found by `uniq`), and exits when the link or the node goes away,
after the worker has pasted what was already recorded. The systemd user unit
(`packaging/relinkd.service`, `Restart=always`, 2 s) starts it again, and it
waits for the remote.

## 5. What it replaces (and reverts)

Done 2026-12-19 (M3c). Removed the Milestone 2 plumbing:

- stop atvvd; delete `~/.config/atvv/daemon.toml`
- delete `~/.config/systemd/user/hex.service.d/relink-mic.conf` (Hex records
  the normal microphone again for keyboard dictation)
- delete `scripts/relink-dictation-stop`
- keep: Hex as Omarchy's dictation backend, `chinese_script = traditional_tw`
  (for keyboard dictation), the udev rule
- the local patch in `third_party/atvv-linux` becomes unused; offer it upstream
  separately if wanted

relinkd itself installs, through `scripts/install.sh`, a user unit
`~/.config/systemd/user/relinkd.service` (a copy of
`packaging/relinkd.service`), the binary `~/.local/bin/relinkd`, and the
udev rule for the paired remote. There is no config file: relinkd finds the
one paired remote that offers ATVV (`--device` overrides), and the Hex model
and language are constants in `main.rs`.

## 6. Decisions needed from the owner

1. **License / code origin.** Recommendation: write the ATVV part fresh under
   MIT (or MIT OR Apache-2.0), using the protocol facts recorded in
   `hardware-log.md` and the MIT ATVVoice project as references, without
   copying atvv-linux code. The alternative — depending on or copying
   atvv-linux crates — makes relinkd GPL-3.0-or-later. The protocol subset
   needed (CAPS, start/stop, keepalive, IMA ADPCM) is small.
2. **Other remote keys.** Re-emitting keys needs `/dev/uinput` access, which
   lets any process in the session inject input. Options: (a) grant it via the
   udev rule; (b) map keys only to commands (`exec`, `hyprctl dispatch`) and
   never synthesise keys; (c) leave other keys ungrabbed — not possible with a
   whole-device grab, since the voice key and the others share one node.
   Recommendation: (b) for the first version.
3. **Dependency on Hex.** relinkd depends on Hex running (`hex.service`) and on
   its local API. Alternative: link transcribe.cpp directly and own the model
   (no Hex dependency, more code, model provenance on us). Recommendation:
   use Hex.

### Decided (2026-12-19)

1. ATVV is written fresh under MIT; no atvv-linux code is copied.
2. Other remote keys map to commands only (`exec`, `hyprctl dispatch`); no
   uinput, no synthesised keys. *Revised 2026-12-20 (M3d)*: keys such as
   Enter and Escape are sent with `hyprctl dispatch
   'hl.dsp.send_key_state(...)'`, the way Omarchy's universal clipboard
   bindings send them — still no uinput and no virtual keyboard. The remote
   sends one key at a time (no chords). Default map (editable since the
   settings app, §7):

   | Key | Action |
   |---|---|
   | Voice | hold to talk, release to paste |
   | Back | BackSpace (repeats) |
   | Home | Escape |
   | OK | Return |
   | Up / Down / Left / Right | arrow keys (repeat) |
   | Vol+ / Vol− | previous / next herdr agent (`herdr agent focus`), herdr's window raised |
   | TV | switch mouse mode (M5) |
   | Menu, Power | nothing (free) |
3. Recognition stays on Hex's `/streams`; relinkd notifies when Hex is down.
4. **The clipboard is restored after each paste.**
   `omarchy-clipboard-paste-text` copies with `wl-copy`, waits 150 ms and
   pastes, but never restores. relinkd therefore does the paste itself: save
   the current selection (one MIME type, text preferred: `wl-copy` serves
   one), `wl-copy` the text, run `hyprctl dispatch o.universal_paste` (the
   same action the helper uses), wait 500 ms, then restore the saved
   selection. If the clipboard was empty, clear it again. Both copies use
   `wl-copy --sensitive`, so Omarchy's clipboard history records neither.

## 7. Milestones

- **M3a — capture** (done 2026-12-19): BLE + ATVV → one WAV per utterance in
  a debug folder. Compare against atvvd recordings; measure whether any
  frames arrive after `AUDIO_STOP` and whether they belong to the utterance.
- **M3b — text** (done 2026-12-19): Hex `/streams` + `s2twp` + paste. Run
  the 3 reference sentences and the edge cases.
- **M3c — service** (done 2026-12-19): evdev grab, systemd user unit,
  reconnect after a dropped link and after suspend, notifications; retire
  atvvd per §5.
- **M3d — keys** (done 2026-12-20): key → action map per decision 2.
- **M4 — portability** (install script done 2026-12-20): install on any
  Omarchy ≥ 4.6 machine (`portability.md` §5); not yet tried on another
  machine.
- **Settings app** (done 2026-12-20): the key map moved to
  `~/.config/relink/keys.json` (crate `relink-keys`, shared with relinkd,
  which reloads the file when it changes and keeps the previous map if the
  file is broken). `relink-settings` (iced 0.14) draws the remote, lets the
  owner pick each button's action (nothing, key with modifiers,
  previous/next herdr agent, `sh -c` command, repeat while held) and saves
  the file in one step. It follows Omarchy's palette and language when it
  starts (not live). The voice key stays fixed. The drawing is our own,
  laid out from Xiaomi's product photos; no Xiaomi artwork is used.
- **Slash commands** (2026-12-20): Menu sends `slash` (the owner's key map,
  not a default). With an empty input, `/` opens the slash command menu of
  Claude Code and Codex; the arrows and OK pick and run a command, Home
  (Escape) cancels. Verified by the owner in both. Possible next step if
  some commands are used often: an action that sends text to the focused
  herdr agent (`herdr agent prompt`), one command per key.
- **M5 — mouse mode** (done 2026-12-20): the `mouse_mode` action, on TV by
  default, switches between keyboard mode (the key map) and mouse mode. There
  the arrows move the pointer, OK clicks left, Back clicks right and Vol±
  scroll; this layer is fixed (`src/keys.rs`), and every other button keeps
  its action. relinkd starts in keyboard mode, also after a reconnect.
  - `src/pointer.rs` drives a Wayland `wlr-virtual-pointer` on its own thread,
    so the pointer does not wait behind a paste. No uinput, no root.
  - Speed: 100 px/s at the press, rising to 1600 px/s after 1.5 s.
  - The Omarchy OSD shows the new mode at each switch; nothing shows it in
    between.

## 8. Acceptance

- 3 reference sentences: CER 0, Taiwan Traditional.
- Quick pairs 「測試一」→「測試二」: 10 of 10 pasted as two separate, correct
  lines in order.
- Release to text visible: ≤ 1 s median.
- Tap without speech: nothing pasted.
- Hex stopped: a notification, nothing pasted, relinkd keeps running.
- Remote sleeps and wakes: next press works without restarting relinkd.

Status 2026-12-20: met except as noted. M3b ran 4 quick pairs, not 10 (all
correct). The remote did not drop its link while idle (~48 h); after a
forced disconnect and after laptop suspend, systemd restarted relinkd and
the next press worked. Hex stopped (2026-12-20): a critical notification,
nothing pasted, relinkd kept running and worked again once Hex was back.

## 9. Open questions

Answered by M3a (see `hardware-log.md`): the grab does not affect session
length; no frames arrive after `AUDIO_STOP`; the first frame may arrive just
before `AUDIO_START` and is now prepended.

- `MIC_EXTEND` in hold-to-talk mode (2026-12-20): with it sent every 10 s,
  holds of 14 s and 23.7 s stayed open until release (`AUDIO_STOP 00 02`)
  with every frame received. Whether the remote would time out without it
  was not tested.
- Start-of-session click (first ~30 ms near full scale on some presses): trim
  it if it ever hurts recognition.
- CAPS reply codec mask varied between connections (0x03 on 2026-12-18,
  0x02 on 2026-12-19); ADPCM 16 kHz was selected both times.
- Clipboard restore delay: 500 ms after the paste keystroke worked in foot
  and a browser field in M3b (no old content pasted); not measured lower.
