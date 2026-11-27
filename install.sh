#!/bin/sh
# One-command install / update of Albion Gathering Companion on macOS:
#   curl -fsSL https://raw.githubusercontent.com/ozanberkpolat/albion-gathering-companion/main/install.sh | sh
# It gets the tools it needs (Xcode Command Line Tools, Rust), downloads the source to
# ~/albion-gathering-companion, fetches the game data, builds and installs the app into
# ~/Applications, then installs the capture helper (asks for your password). Run it again to update.
set -eu
REPO=https://github.com/ozanberkpolat/albion-gathering-companion.git
DIR="${ALBION_GC_DIR:-$HOME/albion-gathering-companion}"

[ "$(uname)" = Darwin ] || { echo "Albion Gathering Companion runs on macOS only." >&2; exit 1; }
if ! xcode-select -p >/dev/null 2>&1; then
  echo "Installing the Xcode Command Line Tools: finish the dialog that opens, then run this command again."
  xcode-select --install || true
  exit 1
fi
if ! command -v cargo >/dev/null 2>&1; then
  if [ ! -x "$HOME/.cargo/bin/cargo" ]; then
    echo "Installing Rust (rustup, minimal profile)…"
    curl -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal
  fi
  . "$HOME/.cargo/env"
fi

if [ -d "$DIR/.git" ]; then
  echo "Updating $DIR…"
  git -C "$DIR" pull --ff-only
else
  echo "Downloading to $DIR…"
  git clone --depth 1 "$REPO" "$DIR"
fi
cd "$DIR"

echo "Fetching game data…"
sh scripts/fetch-data.sh
echo "Building the app (a few minutes the first time)…"
sh scripts/mac-app.sh
# the root helper only when it is missing or its source changed (no password otherwise)
STAMP="/Library/Application Support/AlbionCompanion/source.sha"
NOW=$(cat src/capture.rs src/bin/albion-capture.rs | shasum | cut -d' ' -f1)
if [ ! -f "$STAMP" ] || [ "$(cat "$STAMP")" != "$NOW" ]; then
  echo "Installing the capture helper (reads only the game's UDP port 5056; needs your password):"
  sudo sh scripts/install-capture.sh </dev/tty
fi
echo "Done. Start Albion and change map once."
