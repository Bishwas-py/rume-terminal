# Rume Terminal

A Mac terminal that remembers every folder you work in and shows what your commands made. Built for running Claude Code and other coding agents side by side.

Rust core, Tauri 2 window, Svelte 5 panels, xterm.js terminal.

## Download

[Rume-Terminal.dmg](https://github.com/Bishwas-py/rume-terminal/releases/latest/download/Rume-Terminal.dmg) for macOS 12 or later, Apple silicon and Intel. Older versions are on the [releases page](https://github.com/Bishwas-py/rume-terminal/releases).

## Build

```sh
bun install
bun run tauri build
scripts/install.sh   # copies the build into /Applications and relaunches
```

For development: `bun run tauri dev`.

## Release

Bump `version` in `src-tauri/tauri.conf.json`, commit, push, then run `scripts/release.sh`. It builds a universal app signed with your Developer ID certificate, notarizes it, and publishes `Rume-Terminal.dmg` and `Rume-Terminal.zip` as the GitHub release for that version. Notarization needs a keychain profile, made once with `xcrun notarytool store-credentials rume-notary`.

## Docs

Features, shortcuts and design decisions are in [docs/design.md](docs/design.md). Themes are plain CSS files, see [src-tauri/themes/GUIDE.md](src-tauri/themes/GUIDE.md).
