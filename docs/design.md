# Rume Terminal

A terminal that remembers every folder you work in and shows what your commands made. It aims to be the Mac Terminal you already like, with the parts it lacks.

## Scope of v0.1 (Mac only)

| # | Feature | How |
|---|---|---|
| 1 | Real terminal | Login shell in a PTY (portable-pty), drawn by xterm.js. One live session per folder, kept alive when you switch. |
| 2 | Folders | Recent folders from Claude Code's prompt history, plus folders you open. Each shows its harness, last command and state. |
| 3 | Project icon | The folder's own logo or favicon is attached automatically, and again whenever one appears in the folder. |
| 4 | Assets | Media and documents only: images, video, audio, PDFs and office files, whether an agent made them or you dropped them in. Code and text files stay out; they get their own editor later. Each shows the command that was running when it appeared. |
| 5 | Log | A thinking log beside the terminal. Each thought keeps the folder it came from. Drag one into any terminal or onto a folder to paste it there. ⌘L keeps the terminal selection. |
| 5a | Projects folders | A folder of projects (like ~/Projects or home) is spotted and the app asks once. If yes it becomes a row at the top, ⌘O lists every project inside it, and sessions run in the folder itself stay reachable there. |
| 5b | Suggestions | Every session open and command goes to activity.jsonl. A new terminal offers the likely next commands, ranked on this Mac with no model: frequency with a 14 day half life, extra weight for what usually starts a session here. Tab switches, Enter runs, typing dismisses. |
| 5c | Themes | Every .css file in the app's themes folder is a theme, reloaded live on save. Four ship: System, Paper, Night, Focus. A CLAUDE.md there documents the variables and layout selectors, so a harness opened in that folder can restyle or restructure the whole window. |
| 6 | Hand-off | Drag a folder onto a terminal, pick one of its Claude sessions, and the agent there is told to read that session's own file. |
| 7 | Search | ⌘K searches folders, commands, files, notes and past prompts on the Mac with no tokens. Enter asks the last used harness with the top matches. |

## Shortcuts

Every shortcut is a native menu item, so it works wherever focus is, the same way Terminal does it.

| Keys | Does |
|---|---|
| ⌘T, ⌘W | new shell tab in this folder, close it (the window stays) |
| ⌘1 to ⌘9 | jump to tab 1 to 9 of this folder, like Terminal and Safari |
| ⌘↑, ⌘↓ | previous or next folder in the sidebar |
| ⇧⌘], ⇧⌘[, ⌃Tab | next and previous tab across all folders |
| ⌘C, ⌘V, ⌘A | copy, paste, select all in the terminal |
| ⌘F, ⌘G, ⇧⌘G, ⌘E | find, next, previous, use selection |
| ⌘=, ⌘-, ⌘0 | bigger, smaller, actual size |
| ⌘Home, ⌘End, ⌘PageUp, ⌘PageDown | scroll |
| ⌘., ⌥⌘K | interrupt, clear scrollback |
| ⌘←, ⌘→, ⌘⌫, ⌥←, ⌥→, ⌥⌫ | line start, line end, delete line, word left, word right, delete word |
| ↓ on an empty prompt, ⌘J, ⌃Space | show suggestions; inside the list ↑↓ move, ⏎ runs, esc closes, any other key types into the shell |
| `#folder` `#prompt` `#command` `#file` `#log` in ⌘K | narrow the search to one kind; ⌫ on an empty box widens it again |
| `#settings` in ⌘K | change settings in plain words |
| ⌘B, ⌥⌘B | show or hide the folders sidebar, the log panel (also the `folders` and `log` buttons in the title bar, which show the key on hover) |
| ⌘K, ⌘O, ⇧⌘O, ⌘L, ⌘, | search, open project, open folder, keep selection in log, settings |
| ⌥⌘R, ⌥⌘⌫ | show this folder in Finder, remove it from the sidebar (also on right click) |

One rule for every panel: whatever is on top owns the keys. ⌘1 to ⌘9 pick row 1 to 9 of the open panel (settings, ⌘K results, project browser), and the tabs only when no panel is open. Inside a panel ↑↓ move, ←→ change a value, ⏎ acts, esc closes. Every row with a key shows it. Everything stays clickable.

## Prompt

In zsh, Rume starts the shell with its own `ZDOTDIR`. It loads the user's `.zshenv`, `.zprofile` and `.zshrc` unchanged, keeps `HISTFILE` at `~/.zsh_history`, then sets a one line `❯` prompt. Before each prompt the shell reports exit status, folder, branch and dirty state (OSC 6973) marks the prompt start (OSC 133 A/B), and marks when a command takes over the line (OSC 133 C). Rume draws its own row over the blank line above the `❯`: project icon, folder, branch with `*` when dirty, `✗ n` when the last command failed. Other terminals keep the user's Starship prompt.

⌘K is search, not clear as in Terminal; clear moved to ⌥⌘K.

## Decisions

1. Rust core, Tauri 2 window, Svelte 5 panels, xterm.js terminal. Every crate used (portable-pty, notify) runs on Windows and Linux, so later ports reuse the core.
2. The look follows the system light or dark setting, like Terminal. One accent. System font and the system mono font.
3. Harness transcripts are extra detail, never the base. The terminal itself is the source of truth for commands and files.
4. Shipping: a notarized direct download first. A Mac App Store build is possible later but sandboxes every command typed into the terminal, so it will be a lighter edition. Windows Store (MSIX) and Flathub follow the same core.

## Left for later

1. Semantic search with on-device embeddings (fastembed and sqlite-vec). v0.1 matches words; Enter falls back to the harness for meaning.
2. Shell integration through OSC 133 for exact command boundaries. v0.1 reads the typed line.
3. Store builds: Mac App Store, Windows Store (MSIX) and Flathub.
