#!/usr/bin/env bash
# Replaces the installed app with a built bundle. Run only on an explicit request.
set -euo pipefail

BUNDLE="${1:-src-tauri/target/release/bundle/macos/Macros in Sync.app}"
DEST="/Applications/Macros in Sync.app"
PREVIOUS="/Applications/.Macros in Sync.app.previous"

codesign --verify --deep --strict "$BUNDLE"
[ -w /Applications ] || { echo "install: /Applications is not writable." >&2; exit 1; }
osascript -e 'tell application "Macros in Sync" to quit' >/dev/null 2>&1 || true
for _ in {1..20}; do
  pgrep -x macros-in-sync >/dev/null || break
  sleep 0.25
done
pkill -KILL -x macros-in-sync >/dev/null 2>&1 || true

rm -rf "$PREVIOUS"
if [ -e "$DEST" ]; then mv "$DEST" "$PREVIOUS"; fi
restore() {
  rm -rf "$DEST"
  if [ -e "$PREVIOUS" ]; then mv "$PREVIOUS" "$DEST"; fi
}
trap restore ERR
ditto "$BUNDLE" "$DEST"
codesign --verify --deep --strict "$DEST"
trap - ERR
rm -rf "$PREVIOUS"
open "$DEST"
