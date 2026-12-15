#!/bin/sh
# Prints the Developer ID signing identity in the keychain, or nothing when there is none.
echo "${APPLE_SIGNING_IDENTITY:-$(security find-identity -v -p codesigning | sed -n 's/.*"\(Developer ID Application: .*\)"/\1/p' | head -1)}"
