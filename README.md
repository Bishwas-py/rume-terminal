# Rume Terminal

A Mac terminal that remembers every folder you work in and shows what your commands made. Built for running Claude Code and other coding agents side by side.

Rust core, Tauri 2 window, Svelte 5 panels, xterm.js terminal.

## Build

```sh
bun install
bun run tauri build
scripts/install.sh   # copies the build into /Applications and relaunches
```

For development: `bun run tauri dev`.

## Docs

Features, shortcuts and design decisions are in [docs/design.md](docs/design.md). Themes are plain CSS files, see [src-tauri/themes/GUIDE.md](src-tauri/themes/GUIDE.md).
