#!/bin/bash
# Install relinkd for the current user on Omarchy 4.6 or later.
#
# Checks the prerequisites and stops with the command to run when one is
# missing; it never installs Hex or changes Hex's model by itself. Then it
# builds relinkd and relink-settings, installs them to ~/.local/bin (with a
# "Remote Settings" entry in the app launcher), gives the paired remote's
# input node to the logged-in user (udev, needs sudo) and starts the
# systemd user service. Run it again after pulling changes or pairing
# another remote. scripts/uninstall.sh reverts it.

set -euo pipefail
cd "$(dirname "$0")/.."

MODEL=qwen3_asr_1_7b # must match MODEL and LANGUAGE in src/main.rs
LANGUAGE=zh
RULE=/etc/udev/rules.d/70-sy5tem-relink.rules
UNIT=$HOME/.config/systemd/user/relinkd.service
BIN=$HOME/.local/bin/relinkd
SETTINGS=$HOME/.local/bin/relink-settings
DESKTOP=$HOME/.local/share/applications/relink-settings.desktop
ICON=$HOME/.local/share/icons/hicolor/scalable/apps/relink-settings.svg

fail() {
  echo "relinkd install: $*" >&2
  exit 1
}

echo "Checking prerequisites..."

command -v omarchy >/dev/null || fail "this is not Omarchy (relinkd pastes with Omarchy's o.universal_paste)"
version=$(omarchy version)
oldest=$(printf '%s\n' 4.6.0 "${version%%-*}" | sort -V | head -n1)
[[ $oldest == 4.6.0 ]] || fail "needs Omarchy 4.6.0 or later, found $version. Run: omarchy update"

for tool in hyprctl wl-copy wl-paste; do
  command -v "$tool" >/dev/null || fail "$tool is missing"
done
command -v herdr >/dev/null || echo "  note: herdr is not installed; Vol+/Vol- (switch agents) will report an error"

command -v hex >/dev/null || fail "Hex is not installed. Run: omarchy install dictation hex"
hex status >/dev/null 2>&1 || fail "Hex is not running. Run: hex start"
[[ $(hex model status "$MODEL" | cut -f1) == installed ]] ||
  fail "Hex model $MODEL (2.2 GB) is not installed. Run: hex model install $MODEL --language $LANGUAGE"
setting() { hex settings get transcription | awk -v key="transcription.$1" '$1 == key { print $2 }'; }
if [[ $(setting model) != "$MODEL" || $(setting language) != "$LANGUAGE" ]]; then
  fail "Hex must use $MODEL with language $LANGUAGE (it uses $(setting model), $(setting language)); this also changes Hex's own dictation. Run: hex model use $MODEL --language $LANGUAGE"
fi

command -v mise >/dev/null || fail "mise is missing. Run: omarchy install dev-env rust"

echo "Building relinkd and relink-settings..."
mise exec -- cargo build --release --locked --workspace

remotes=$(./target/release/relinkd find) ||
  fail "pair the remote first: put it in pairing mode, find it with omarchy bluetooth scan, then run: omarchy bluetooth pair <MAC>"

echo "Installing $BIN and $SETTINGS..."
install -Dm755 target/release/relinkd "$BIN"
install -Dm755 target/release/relink-settings "$SETTINGS"
install -Dm644 crates/relink-settings/share/relink-settings.svg "$ICON"
# Launchers do not search ~/.local/bin, so name the binary in full.
sed "s|^Exec=relink-settings$|Exec=$SETTINGS|" crates/relink-settings/share/relink-settings.desktop |
  install -Dm644 /dev/stdin "$DESKTOP"

rule="# relinkd (sy5tem-relink): the logged-in user may read and grab these remotes' keys.
# Written by scripts/install.sh; removed by scripts/uninstall.sh."
for address in $remotes; do
  rule+=$'\n'"SUBSYSTEM==\"input\", ATTRS{uniq}==\"${address,,}\", TAG+=\"uaccess\""
done
if [[ ! -f $RULE || $(<"$RULE") != "$rule" ]]; then
  echo "Installing $RULE (sudo)..."
  printf '%s\n' "$rule" | sudo install -m644 /dev/stdin "$RULE"
  sudo udevadm control --reload
  # Re-apply the rule to the remote's node if it is already there.
  for uniq in /sys/class/input/event*/device/uniq; do
    if grep -qixF -f <(printf '%s\n' $remotes) "$uniq"; then
      sudo udevadm trigger --action=change "/dev/input/$(basename "$(dirname "$(dirname "$uniq")")")"
    fi
  done
  sudo udevadm settle
fi

echo "Starting relinkd.service..."
install -Dm644 packaging/relinkd.service "$UNIT"
systemctl --user daemon-reload
systemctl --user enable relinkd.service
systemctl --user restart relinkd.service

echo "Done. Remote: $remotes. Hold the voice key to dictate."
echo "Change what the other buttons do: Remote Settings in the app launcher (relink-settings)."
echo "Log: journalctl --user -u relinkd -f"
