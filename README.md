# Rume Terminal

A terminal for Mac, Windows and Linux that remembers every folder you work in and shows what your commands made. Built for running Claude Code and other coding agents side by side.

Rust core, Tauri 2 window, Svelte 5 panels, xterm.js terminal.

## Download

- **Mac**: [Rume-Terminal.dmg](https://github.com/Bishwas-py/rume-terminal/releases/latest/download/Rume-Terminal.dmg) for macOS 12 or later, Apple silicon and Intel.
- **Windows**: [Rume-Terminal-Setup.exe](https://github.com/Bishwas-py/rume-terminal/releases/latest/download/Rume-Terminal-Setup.exe) for Windows 10 and 11. Uses Git Bash when Git for Windows is installed, PowerShell otherwise.
- **Linux**, x86_64 and arm64 (glibc 2.35 or later: Ubuntu 22.04, Debian 12, Fedora 36 and newer):
  - Ubuntu, Debian, Mint: [.deb x86_64](https://github.com/Bishwas-py/rume-terminal/releases/latest/download/rume-terminal_amd64.deb) · [.deb arm64](https://github.com/Bishwas-py/rume-terminal/releases/latest/download/rume-terminal_arm64.deb), then `sudo apt install ./rume-terminal_amd64.deb`
  - Fedora, RHEL, openSUSE: [.rpm x86_64](https://github.com/Bishwas-py/rume-terminal/releases/latest/download/rume-terminal.x86_64.rpm) · [.rpm arm64](https://github.com/Bishwas-py/rume-terminal/releases/latest/download/rume-terminal.aarch64.rpm), then `sudo dnf install ./rume-terminal.x86_64.rpm`
  - Any distro: [AppImage x86_64](https://github.com/Bishwas-py/rume-terminal/releases/latest/download/Rume-Terminal-x86_64.AppImage) · [AppImage arm64](https://github.com/Bishwas-py/rume-terminal/releases/latest/download/Rume-Terminal-aarch64.AppImage), then `chmod +x` it and run it

  Installing `ffmpeg` too gives videos in the files panel a preview frame.

Older versions are on the [releases page](https://github.com/Bishwas-py/rume-terminal/releases).

## Build

```sh
bun install
bun run tauri build
scripts/install.sh   # copies the build into /Applications and relaunches
```

On Linux, install the WebKitGTK and GTK headers first (Ubuntu: `sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libssl-dev libxdo-dev patchelf`, Fedora: `sudo dnf install webkit2gtk4.1-devel gtk3-devel librsvg2-devel openssl-devel libxdo-devel`), then `bun run tauri build` makes the .deb, .rpm and AppImage in `src-tauri/target/release/bundle`. For a quick install for your user only, without packages or sudo: `bun run tauri build --no-bundle && scripts/install-linux.sh`. Don't use a plain `cargo build`: it leaves the page out of the binary.

For development: `bun run tauri dev`.

## Release

Bump `version` in `src-tauri/tauri.conf.json`, commit, push, then run `scripts/release.sh`. It builds a universal app signed with your Developer ID certificate, notarizes it, and publishes `Rume-Terminal.dmg` and `Rume-Terminal.zip` as the GitHub release for that version. Notarization needs a keychain profile, made once with `xcrun notarytool store-credentials rume-notary`. Pushing the version tag also runs the Windows and Linux workflows, which attach the installer and the Linux packages to the same release.

## Docs

Features, shortcuts and design decisions are in [docs/design.md](docs/design.md). Themes are plain CSS files, see [src-tauri/themes/GUIDE.md](src-tauri/themes/GUIDE.md).
