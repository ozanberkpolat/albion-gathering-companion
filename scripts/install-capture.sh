#!/bin/sh
# Run ON THE MAC, once, with sudo, from the repo: sudo sh scripts/install-capture.sh
# (and again only when albion-capture itself changes; game patches never need it).
#
# Installs the root capture helper from a ROOT-OWNED path (a user-writable file run by root
# would be a local root hole) and starts it as a LaunchDaemon. It captures only udp port 5056
# and serves the frames to a 0600 socket owned by the invoking user.
# Undo: sudo sh scripts/install-capture.sh --uninstall
set -eu
LABEL=local.albioncompanion.capture
DIR="/Library/Application Support/AlbionCompanion"
PLIST="/Library/LaunchDaemons/$LABEL.plist"

[ "$(id -u)" -eq 0 ] || { echo "run with sudo: sudo sh $0" >&2; exit 1; }
USER_NAME="${SUDO_USER:-}"
[ -n "$USER_NAME" ] && [ "$USER_NAME" != root ] || { echo "run via sudo from your own account" >&2; exit 1; }

launchctl bootout "system/$LABEL" 2>/dev/null || true
if [ "${1:-}" = --uninstall ]; then
  rm -f "$PLIST" /var/run/albion-capture.sock
  rm -rf "$DIR"
  echo "albion-capture removed"
  exit 0
fi

BIN="$(dirname "$0")/../target/release/albion-capture"
[ -x "$BIN" ] || { echo "build first: cargo build --release --bin albion-capture" >&2; exit 1; }
mkdir -p "$DIR"
install -o root -g wheel -m 755 "$BIN" "$DIR/albion-capture"
# what the installed helper was built from: mac-app.sh says when the source moves on
(cd "$(dirname "$0")/.." && cat src/capture.rs src/bin/albion-capture.rs | shasum | cut -d' ' -f1) > "$DIR/source.sha"
chown root:wheel "$DIR"; chmod 755 "$DIR"

cat > "$PLIST" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>Label</key><string>$LABEL</string>
  <key>ProgramArguments</key>
  <array>
    <string>$DIR/albion-capture</string>
    <string>--user</string><string>$USER_NAME</string>
  </array>
  <key>RunAtLoad</key><true/>
  <key>KeepAlive</key><true/>
  <key>StandardErrorPath</key><string>/var/log/albion-capture.log</string>
</dict>
</plist>
EOF
chown root:wheel "$PLIST"; chmod 644 "$PLIST"
launchctl bootstrap system "$PLIST"
sleep 1
ls -l /var/run/albion-capture.sock
echo "albion-capture running for $USER_NAME (log: /var/log/albion-capture.log)"
