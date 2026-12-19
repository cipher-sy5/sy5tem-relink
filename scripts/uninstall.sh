#!/bin/bash
# Revert scripts/install.sh: stop and remove the service, the binaries, the
# launcher entry and the udev rule. Hex, its model, the remote's pairing and
# the key map (~/.config/relink/keys.json) are left as they are.

set -euo pipefail

RULE=/etc/udev/rules.d/70-sy5tem-relink.rules
UNIT=$HOME/.config/systemd/user/relinkd.service
BIN=$HOME/.local/bin/relinkd
SETTINGS=$HOME/.local/bin/relink-settings
DESKTOP=$HOME/.local/share/applications/relink-settings.desktop
ICON=$HOME/.local/share/icons/hicolor/scalable/apps/relink-settings.svg

if [[ -f $UNIT ]]; then
  systemctl --user disable --now relinkd.service
  rm "$UNIT"
  systemctl --user daemon-reload
fi
rm -f "$BIN" "$SETTINGS" "$DESKTOP" "$ICON"
if [[ -f $RULE ]]; then
  echo "Removing $RULE (sudo)..."
  sudo rm "$RULE"
  sudo udevadm control --reload
fi

echo "relinkd removed. The remote's keys go back to ordinary input the next time it reconnects."
