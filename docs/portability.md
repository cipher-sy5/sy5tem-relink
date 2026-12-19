# Portability — other Omarchy machines and other Linux (2026-12-19)

Goal: relinkd should work on another Omarchy machine (x86_64 or aarch64), and
ideally on other Linux desktops, without the hand-made setup this machine has.
This document records what relinkd depends on, which parts are specific to
Omarchy or to this machine, and what to change.

## 1. This machine (verified 2026-12-19)

| Item | Value |
|---|---|
| OS | Omarchy 4.6.1, channel `rc` (`ID_LIKE=arch`) |
| Kernel / arch | 7.3.6-47-omarchy, aarch64 (NVIDIA N1X) |
| Compositor | Hyprland 0.57.2, Lua config (`o.*` namespace), session via uwsm 0.27.2 |
| Bluetooth | BlueZ 5.88 |
| Audio | PipeWire 1.6.12 / WirePlumber 0.5.19 (relinkd no longer uses it) |
| Clipboard / keys | wl-clipboard 2.3.0, wtype 0.4 (installed, unused) |
| Init | systemd 262.2, user manager has `WAYLAND_DISPLAY` and `HYPRLAND_INSTANCE_SIGNATURE` |
| Recogniser | `hex-bin` 3.9.0 from the `[omarchy]` repo, `hex.service`, model `qwen3_asr_1_7b` (zh) |
| relinkd links | `libdbus-1`, `libsystemd`, glibc (`ldd`) |

## 2. What relinkd depends on

| Dependency | Used for | Another Omarchy ≥ 4.6 | Other Linux |
|---|---|---|---|
| BlueZ + D-Bus, `AcquireNotify` | ATVV GATT link | same | same on any BlueZ distro |
| Remote paired and trusted | link | `omarchy bluetooth pair <device>` | `bluetoothctl pair/trust` |
| evdev access to the remote's node | grab the voice key | needs a udev `uaccess` rule (§3.2) | same; `uaccess` needs systemd-logind |
| Hex running, local API `/streams` | transcription | `omarchy install dictation hex`; `hex-bin` 3.9.0 is in the `[omarchy]` repo for **both x86_64 and aarch64**, and in the AUR (3.9.1) | Hex publishes x86_64/ARM64 binaries, `.deb`, `.rpm` (glibc ≥ 2.36); x86_64 needs AVX2 |
| Hex model `qwen3_asr_1_7b`, language `zh` | the text | `hex model install qwen3_asr_1_7b --language zh` (≈2.2 GB); GPU via Vulkan or CPU fallback | same |
| `ferrous-opencc` s2twp | Taiwan Traditional | built in | built in |
| `wl-copy` / `wl-paste` | clipboard save/copy/restore | installed by Omarchy | Wayland only; X11 needs xclip/xsel |
| `hyprctl dispatch o.universal_paste` | paste keystroke, terminal-aware | **Omarchy ≥ 4.6.0 only** (added 2026-11-06; absent in 4.5.0 and 4.0.6) | absent: plain Hyprland has no `o.*` |
| `omarchy notification send` | error notification | present since at least 4.0.6 | absent; `notify-send` is the portable equivalent |
| systemd user unit, `graphical-session.target` | autostart, restart after the remote sleeps | uwsm activates the target | GNOME/KDE systemd sessions do; a bare compositor without uwsm may not |
| Rust ≥ 1.85 (edition 2024) | build | `omarchy install dev-env rust` or mise (`mise.toml` pins 1.100.1) | rustup/mise |

Facts about Omarchy versions were read from `omacom/omarchy` at the release
tags (`default/hypr/bindings/clipboard.lua`, `bin/omarchy-install-dictation-hex`,
`bin/omarchy-notification-send`).

## 3. Hard-coded to this machine today

1. **Remote address** `XX:XX:XX:XX:XX:XX` in the unit's `ExecStart`.
2. **udev rule** `/etc/udev/rules.d/70-sy5tem-relink.rules` matches this
   remote's `uniq`. The HID node's VID/PID is not stable: the connection
   made on 2026-12-17 created it as `0005:0000:0000` (v0.00), the reconnect
   on 2026-12-19 23:15 as `0005:2717:32B8` (v0.a4). The ID probably comes
   from the Device Information read at connect time; a VID/PID-only rule
   would miss some connections. The rule should match by name
   (`小米蓝牙语音遥控器`, `MI RC*`) as well, so any RC003 works on any machine.
3. **Binary path** `%h/Projects/sy5tem-relink/target/release/relinkd` in the
   unit: tied to this checkout and rebuilt in place.
4. **Model and language** are constants in `main.rs`.
5. **Paste** assumes Omarchy ≥ 4.6 (`o.universal_paste`).
6. **Notification** assumes Omarchy (`omarchy notification send`).

Not hard-coded: the Hex port and token (read from
`~/.local/share/hex/local-api.json` on every utterance), the input node
(found by `uniq` at each start), and the CPU architecture (pure Rust).

## 4. Desktops beyond Omarchy

The capture and recognition path (BlueZ → relinkd → Hex) is portable. The
weak point is **pasting into the focused window**:

| Desktop | Paste keystroke | Terminal-aware | Clipboard |
|---|---|---|---|
| Omarchy ≥ 4.6 | `o.universal_paste` | yes (Hyprland `terminal` tag) | wl-clipboard |
| Other wlroots (Sway, plain Hyprland, niri) | `wtype` (virtual-keyboard protocol) | no: relinkd would need its own terminal detection | wl-clipboard |
| KDE, GNOME | no virtual keyboard; RemoteDesktop portal (needs a one-time permission) or ydotool (uinput, root daemon) | no | wl-clipboard (GNOME: no data-control, `wl-paste` may steal focus) |
| X11 (i3 …) | xdotool | no | xclip/xsel |

Hex itself solves the same problem per desktop (its `docs/linux.md`: wtype on
wlroots, the RemoteDesktop portal on KDE/GNOME). Hex also restores the
clipboard 500 ms after its paste, the same delay relinkd uses.

## 5. Recommendation

Status 2026-12-20 (M4): items 1–3 are done in a simpler form. There is no
config file: relinkd finds the paired remote by its ATVV service, and the
model and language stay constants (Hex must use them; `install.sh` checks).
The udev rule is written per paired remote by `scripts/install.sh`, not
matched by name (§3.2). The prerequisite check (item 4) lives in
`install.sh`, not in relinkd. Item 5 is open. Tested only on this machine.


Make relinkd install cleanly on **any Omarchy ≥ 4.6 machine** first; keep the
other desktops as a later, optional backend.

1. `~/.config/relink/config.toml`: remote address, model, language. A
   `relinkd setup` that finds a paired RC003 (BlueZ device with the ATVV
   service UUID) and writes the address.
2. Generic udev rule (by name and by VID/PID) shipped in `packaging/`.
3. Install layout: binary in `~/.local/bin` (or a PKGBUILD so it installs as
   `relinkd` from `/usr/bin`, for both x86_64 and aarch64), unit pointing at
   it, and a `scripts/install.sh` that only uses Omarchy's commands
   (`omarchy install dictation hex`, `hex model install …`,
   `omarchy bluetooth pair`) and pkexec for the udev rule.
4. At start, check the environment and say exactly what is missing (Omarchy
   older than 4.6, Hex not running, model not installed, no udev access),
   instead of failing on the first press.
5. Later: a paste backend for wlroots without Omarchy (`wtype` plus terminal
   detection) and `notify-send`; KDE/GNOME only if needed (portal work).

## 6. Not verified

- Another Omarchy machine, or x86_64, has not been tried.
- Why the RC003 HID node is sometimes created as `0000:0000` (§3.2).
- A press made in the ~2 s after resume, before relinkd is back (suspend/resume
  and a forced `bluetoothctl disconnect` were tested; relinkd was ready again
  1.7 s and 2.5 s after the link came back, and the first later press worked).
- The RC003 pairing procedure on a fresh machine (this unit was paired
  before the project started).
