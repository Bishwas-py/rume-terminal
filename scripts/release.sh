#!/bin/sh
# Builds a signed, notarized universal Mac app and publishes it as the GitHub release for the version in tauri.conf.json.
set -e
cd "$(dirname "$0")/.."
VERSION=$(sed -n 's/^  "version": "\(.*\)",/\1/p' src-tauri/tauri.conf.json)
TAG="v$VERSION"
PROFILE="${NOTARY_PROFILE:-rume-notary}"
IDENTITY="${APPLE_SIGNING_IDENTITY:-$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application: .*\)"/\1/p' | head -1)}"
OUT=src-tauri/target/universal-apple-darwin/release/bundle

[ -n "$IDENTITY" ] || { echo "no Developer ID Application certificate in the keychain"; exit 1; }
git diff --quiet HEAD || { echo "commit your changes first"; exit 1; }
[ -n "$(git branch -r --contains HEAD)" ] || { echo "push this commit first"; exit 1; }
! gh release view "$TAG" >/dev/null 2>&1 || { echo "$TAG is already released, bump the version in src-tauri/tauri.conf.json"; exit 1; }
xcrun notarytool history --keychain-profile "$PROFILE" >/dev/null 2>&1 || { echo "run once: xcrun notarytool store-credentials $PROFILE"; exit 1; }

rm -rf "$OUT"
APPLE_SIGNING_IDENTITY="$IDENTITY" bun run tauri build --target universal-apple-darwin --bundles app,dmg
APP="$OUT/macos/Rume Terminal.app"
mv "$OUT"/dmg/*.dmg "$OUT/Rume-Terminal.dmg"
xcrun notarytool submit "$OUT/Rume-Terminal.dmg" --keychain-profile "$PROFILE" --wait
xcrun stapler staple "$OUT/Rume-Terminal.dmg"
xcrun stapler staple "$APP"
ditto -c -k --keepParent "$APP" "$OUT/Rume-Terminal.zip"
spctl -a -t open --context context:primary-signature "$OUT/Rume-Terminal.dmg"

gh release create "$TAG" "$OUT/Rume-Terminal.dmg" "$OUT/Rume-Terminal.zip" \
  --target "$(git rev-parse HEAD)" --title "Rume Terminal $VERSION" --generate-notes
