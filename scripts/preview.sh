#!/bin/sh
# Opens the last build as a second Rume window, leaving the running Rume untouched.
open -n "$(cd "$(dirname "$0")/.." && pwd)/src-tauri/target/release/bundle/macos/Rume Terminal.app"
