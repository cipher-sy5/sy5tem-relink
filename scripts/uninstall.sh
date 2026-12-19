#!/bin/bash
# Revert scripts/install.sh: stop and remove the service, the binary and the
# udev rule. Hex, its model and the remote's pairing are left as they are.

set -euo pipefail

RULE=/etc/udev/rules.d/70-sy5tem-relink.rules
UNIT=$HOME/.config/systemd/user/relinkd.service
BIN=$HOME/.local/bin/relinkd

if [[ -f $UNIT ]]; then
  systemctl --user disable --now relinkd.service
  rm "$UNIT"
  systemctl --user daemon-reload
fi
rm -f "$BIN"
if [[ -f $RULE ]]; then
  echo "Removing $RULE (sudo)..."
  sudo rm "$RULE"
  sudo udevadm control --reload
fi

echo "relinkd removed. The remote's keys go back to ordinary input the next time it reconnects."
