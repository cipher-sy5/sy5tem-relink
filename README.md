# sy5tem-relink

`relinkd` turns a Xiaomi Bluetooth Remote 2 Pro (RC003) into a push-to-talk
dictation key and a small controller for AI coding sessions on
[Omarchy](https://omarchy.org/). Hold the voice key and speak; on release the
speech is transcribed locally by [Hex](https://github.com/anomalyco/hex) (Qwen3-ASR 1.7B),
converted to Taiwan Traditional Chinese, and pasted into the focused window.
The clipboard is restored afterwards.

## Requirements

- Omarchy 4.6.0 or later, x86_64 or aarch64 (`omarchy version`)
- Hex running with the `qwen3_asr_1_7b` model, language `zh`:
  `omarchy install dictation hex`, then
  `hex model install qwen3_asr_1_7b --language zh` (2.2 GB). This is also the
  model Hex uses for its own keyboard dictation.
- Recommended: teach Hex the English names you say, e.g.
  `hex vocabulary add GitHub` (also Claude, Codex, herdr, Omarchy, 程式). Without
  them Qwen3-ASR heard GitHub as 結合 and Claude as Cloud. This also helps
  Hex's own keyboard dictation.
- Rust through mise (`omarchy install dev-env rust`); `mise.toml` pins the version
- The remote paired: put it in pairing mode, find it with
  `omarchy bluetooth scan`, then `omarchy bluetooth pair <MAC>` (pairs, trusts
  and connects)
- Optional: [herdr](https://github.com/herdrdev/herdr) for switching between coding agents

## Install

```bash
scripts/install.sh
```

It checks the requirements and prints the command to run for any that is
missing, builds `relinkd` into `~/.local/bin`, adds a udev rule (sudo) that
lets the logged-in user read the paired remote's keys, and enables the
`relinkd.service` systemd user unit. Run it again after updating the code or
pairing another remote. `scripts/uninstall.sh` removes all of it; Hex and the
pairing stay.

Log: `journalctl --user -u relinkd -f`

## Keys

Change what each button does in **Remote Settings** (`relink-settings`, in
the app launcher): click a button on the picture, pick an action (nothing,
press a key with modifiers, previous/next herdr agent, run a command, switch
mouse mode), and save. relinkd uses the new map from the next press. The map lives in
`~/.config/relink/keys.json`; a button it leaves out keeps its default.

The defaults:

| Key | Action |
|---|---|
| Voice | hold to talk, release to paste |
| Back | BackSpace (repeats) |
| Home | Escape |
| OK | Enter |
| Up / Down / Left / Right | arrow keys (repeat) |
| Vol+ / Vol− | previous / next herdr agent |
| TV | switch between keyboard mode and mouse mode |
| Menu, Power | nothing |

In mouse mode these buttons drive the pointer; the others keep their action:

| Key | Mouse mode |
|---|---|
| Up / Down / Left / Right | move the pointer, faster the longer it is held |
| OK | left click |
| Back | right click |
| Vol+ / Vol− | scroll up / down (repeats) |

The remote sends one key at a time, so there are no key combinations.

## Documents

- `docs/relinkd-design.md`: design and decisions
- `crates/relink-keys`: the key map format, shared by relinkd and the settings app
- `crates/relink-settings`: the settings app (iced)
- `docs/hardware-log.md`: what was measured on the hardware, and how to revert
  each system change made during development
- `docs/portability.md`: what relinkd depends on, and other desktops
- `docs/evaluation.md`, `docs/asr-*.md`: how the parts were chosen

## License

MIT
