#!/bin/sh
# Installs the last build into /Applications and restarts Rume. Detaches itself, so it survives Rume quitting.
if [ -z "$RUME_DETACHED" ]; then
  RUME_DETACHED=1 nohup "$0" > "$HOME/Library/Logs/rume-install.log" 2>&1 &
  echo "installing in the background, Rume will quit and reopen. log: ~/Library/Logs/rume-install.log"
  exit 0
fi
set -e
APP="/Applications/Rume Terminal.app"
BUILD="$(cd "$(dirname "$0")/.." && pwd)/src-tauri/target/release/bundle/macos/Rume Terminal.app"
LS=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
running() { ps -axo pid=,comm= | awk '$2 ~ /\/Contents\/MacOS\/rume$/ { print $1 }'; }

osascript -e 'tell application id "net.webmatrices.rume" to quit' || true
for _ in 1 2 3 4 5 6 7 8 9 10; do
  [ -z "$(running)" ] && break
  sleep 0.5
done
running | xargs kill 2>/dev/null || true
sleep 1
rm -rf "$APP"
ditto "$BUILD" "$APP"
IDENTITY="$(sh "$(dirname "$0")/identity.sh")"
codesign --force --deep -s "${IDENTITY:--}" --identifier net.webmatrices.rume "$APP" 2>/dev/null
xattr -w com.apple.metadata:kMDItemKeywords '("rume","rumi","rum","terminal","claude","shell")' "$APP"
"$LS" -u "$BUILD" 2>/dev/null || true
"$LS" -f "$APP"
open "$APP"
echo "installed $(date)"
