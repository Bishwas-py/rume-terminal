# Rume without AI, part A Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Rows 2, 4, 5, 6 and 8 of the spec: every AI-only surface outside `#command` gets a non-AI version or a replacement.

**Architecture:** Pure functions in `src-tauri/src/core.rs` (tested there), called from the existing Tauri commands in `lib.rs`; UI changes in `Search.svelte` and `+page.svelte`. The AI path stays on top where an agent answers; the non-AI path runs when it does not.

**Tech Stack:** Rust (Tauri 2), Svelte 5 runes, serde_json. No new dependencies.

**Spec:** `docs/superpowers/specs/2026-12-11-command-without-ai-design.md` (table rows 2, 4, 5, 6, 8). Rows 1 and 3 are plan B; row 7 is the restore-on-restart work, plan C.

## Global Constraints

- No new crates, no network calls in any non-AI path.
- With an agent answering, behaviour is unchanged or better; nothing gets worse.
- Test fixtures use neutral names (alpha, beta-tool, some-repo), never real project names.
- No em-dashes or double-dashes in comments or commits. No comments narrating the change.
- Run all Rust tests with `cd src-tauri && cargo test --lib`; UI with `bunx svelte-check --threshold error`.

## Review Focus

1. README that opens with badges, HTML or a heading only: the description must skip them, not show `[![build]`. Pinned in Task 1.
2. Folder that is not a git repo: the fact line shows only the last command, never a git error. Pinned in Task 2.
3. AI that errors versus AI that says "none": only "none" may be cached; an error must not block a later AI answer. Pinned in Task 1.
4. Quick look on a binary or huge file: shows nothing or the first lines, never garbage or a freeze. Pinned in Task 3.
5. Theme file missing a selection or cursor colour: import still produces a complete theme. Pinned in Task 4.

---

### Task 1: Project description without AI (row 5)

**Files:**
- Modify: `src-tauri/src/core.rs` (new fn next to `cap_about`, tests in `mod tests`)
- Modify: `src-tauri/src/lib.rs` `prompt_extra` (about line 865)

**Interfaces:**
- Produces: `pub fn describe(dir: &Path) -> String` in core.rs. Returns at most `ABOUT_MAX` (32) chars via `cap_about`, or "".

- [ ] **Step 1: Write the failing tests** in core.rs `mod tests`, each building a temp dir:

```rust
#[test]
fn describe_prefers_package_description() // package.json {"description":"A tiny notes app."} -> "a tiny notes app"
#[test]
fn describe_reads_cargo_and_pyproject() // Cargo.toml `description = "fast log viewer"` -> "fast log viewer"; pyproject.toml same
#[test]
fn describe_skips_readme_headings_badges_and_html() // README "# alpha\n[![ci](x)](y)\n<p align=center>\n\nA budget tracker for teams. It syncs." -> "a budget tracker for teams"
#[test]
fn describe_is_empty_without_sources() // empty dir -> ""
```

- [ ] **Step 2: Run** `cargo test --lib describe_` → FAIL, `describe` not found.
- [ ] **Step 3: Implement `describe`.** Order: package.json `description`, Cargo.toml then pyproject.toml `description = "…"` line, then README.md / readme.md first line that is not blank and does not start with `#`, `!`, `[`, `<`, `` ` ``, `|`, `>`, `-`, `*`, `=`. Cut that line at the first `. `, `, `, ` - ` or `: ` before `cap_about`.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: Wire into `prompt_extra`.** When there is no cached about: if the AI call returns `Ok`, cache `cap_about(reply)` as today (a "none" reply caches ""). If it returns `Err`, or the text is under 40 chars, use `describe(folder)` and do **not** write it to `about.json`. Add a lib.rs test `failed_ai_description_is_not_cached` only if `prompt_extra`'s cache step is factored into a pure fn `fn remember_about(cache: &mut HashMap<String,String>, folder: &str, ai: Result<String,String>, local: String) -> String`; do that factoring.
- [ ] **Step 6: Run all tests** → PASS. **Commit** `Describe projects from their own files when no AI answers`.

### Task 2: Sidebar fact line (row 4)

**Files:**
- Modify: `src-tauri/src/core.rs`
- Modify: `src-tauri/src/lib.rs` `statements` (about line 369)

**Interfaces:**
- Produces: `pub fn git_brief(porcelain_branch: &str) -> Option<(String, usize, usize)>` (branch, dirty count, ahead count) from `git status --porcelain --branch` output; `None` when the text is empty.
- Produces: `pub fn fact_line(git: Option<(String, usize, usize)>, last: Option<(&str, u64)>, now_ms: u64) -> String`.

- [ ] **Step 1: Failing tests:**

```rust
#[test]
fn git_brief_reads_branch_dirty_and_ahead() // "## feat/x...origin/feat/x [ahead 2]\n M a.rs\n?? b.rs\n" -> Some(("feat/x",2,2)); "## main\n" -> Some(("main",0,0)); "" -> None
#[test]
fn fact_line_joins_what_is_known() 
// (Some(("feat/x",3,0)), Some(("bun dev", now-2h)), now) -> "3 uncommitted · ran bun dev 2h ago · feat/x"
// (Some(("main",0,1)), None, now) -> "clean · 1 unpushed · main"
// (None, Some(("ls", now-30s)), now) -> "ran ls just now"   // not a git repo
// (None, None, now) -> ""
```
Age words: under 60 s "just now", then `Nm`, `Nh`, `Nd` followed by " ago".
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement.** **Step 4: Run** → PASS.
- [ ] **Step 5: Wire into `statements`.** When `ask_harness` fails for a folder, run `git -C <folder> status --porcelain --branch` (ignore failure → `None`), take the folder's last event with a `cmd` from `st.events`, emit `said` with `fact_line(...)` when non-empty, and do not write it to `statements.json`.
- [ ] **Step 6: Run all tests** → PASS. **Commit** `Show what is true about a folder when no AI can summarize it`.

### Task 3: Palette without AI: Enter opens, quick look (row 2)

**Files:**
- Modify: `src-tauri/src/core.rs`, `src-tauri/src/lib.rs` (new command `peek`, register in `generate_handler!`)
- Modify: `src/lib/Search.svelte`, `src/routes/+page.svelte` (`searchExtra` file items)

**Interfaces:**
- Produces: `pub fn peek_text(bytes: &[u8], max_lines: usize) -> Option<String>` in core.rs: `None` if the first 8 KB contain a NUL byte, else the first `max_lines` lines (lossy UTF-8).
- Produces: `#[tauri::command] fn peek(path: String) -> String`: a dir peeks its README.md or readme.md; reads at most 16 KB; `max_lines` 40; "" on any error.
- `Item` (TS) gains optional `path?: string`; `+page.svelte` sets it on file items from the asset's `path`.

- [ ] **Step 1: Failing test** `peek_text_shows_head_and_refuses_binary`: `b"a\nb\nc\n"` with max 2 → `Some("a\nb")`; `b"PNG\0\x01"` → `None`.
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement both.** **Step 4: Run** → PASS.
- [ ] **Step 5: Search.svelte.** When `!agent`:
  - Enter on a result calls `onpick(results[active])` instead of `ask()`.
  - The footer right side reads `Enter opens` instead of `Enter asks …`.
  - The "No match on this Mac. Press Enter to ask" line becomes `No match on this Mac.`
  - Below the list, a quick-look `<pre class="peek">` for `results[active]`: project → `peek(folder)`; file → `peek(path)`; log and prompt → the item's `title` text. Debounce 120 ms on `active` change; hide when empty. Max height 40% of the palette, scrolls, monospace, `--dim` text.
- [ ] **Step 6:** `bunx svelte-check --threshold error` → 0 errors. **Commit** `Open and preview from the palette when no AI is connected`.

### Task 4: Import a terminal theme (row 6) and honest labels (row 8)

**Files:**
- Modify: `src-tauri/src/core.rs`, `src-tauri/src/lib.rs` (`install_theme`, `harness()`)
- Modify: `src/routes/+page.svelte` (theme menu, about line 988)

**Interfaces:**
- Produces: `pub fn theme_from(name: &str, text: &str) -> Option<String>`: returns a complete Rume theme CSS (same variables as `night.css`: `color-scheme`, `--bg --side --line --text --dim --soft --sel --accent --onaccent --ok --shade --term-sel`) or `None` if no background and foreground were found.

- [ ] **Step 1: Failing tests**, one fixture each (inline strings):
  - iTerm2 `.itermcolors` plist (Background, Foreground, Selection, Ansi 2, Ansi 4 colour dicts with Red/Green/Blue Component reals).
  - Ghostty (`background = 1e1e2e`, `foreground = cdd6f4`, `palette = 2=#a6e3a1`, `palette = 4=#89b4fa`, `selection-background = 45475a`).
  - Alacritty TOML (`[colors.primary] background = "#282c34"` …, `[colors.normal] green`, `blue`).
  - VS Code JSON (`"colors": {"terminal.background": …, "terminal.foreground": …, "terminal.ansiGreen", "terminal.ansiBlue", "terminal.selectionBackground"}`, falling back to `editor.background` / `editor.foreground`).
  - Each asserts `--bg: #<bg>`, `--text: #<fg>`, `--accent: #<blue>`, `--ok: #<green>`, and `color-scheme: dark` for a dark bg.
  - `theme_without_selection_still_complete`: Ghostty with only background and foreground → contains every variable listed above.
  - `theme_from("x", "hello")` → `None`.
- [ ] **Step 2: Run** → FAIL. **Step 3: Implement.** Derived values: `--side` = bg mixed 4% toward fg, `--soft` 7%, `--sel` 12%, `--line` 16%, `--dim` = fg mixed 45% toward bg, `--onaccent` = bg, `--term-sel` = selection else `--sel`, accent = blue else cursor else fg, ok = green else accent, `color-scheme` dark when bg luminance < 0.5, `--shade` rgba(0,0,0,0.6) dark / rgba(0,0,0,0.25) light. First line `/* <name>, imported. */`.
- [ ] **Step 4: Run** → PASS.
- [ ] **Step 5: `install_theme`:** `.css` copies as today; any other file is read, passed to `theme_from(stem, text)`, written as `<stem>.css`; `None` → `Err("not a theme Rume can read")`.
- [ ] **Step 6: Menu:** the item reads `import a theme (iTerm, Ghostty, Alacritty, VS Code, css)…`, its file dialog accepts `css itermcolors toml json` and Ghostty files with no extension; `change the look with {harness}` renders only when `agent` is a string.
- [ ] **Step 7: Row 8:** `harness()` falls back to `"zsh"` instead of `"claude"` when no agent CLI is installed. (Folder labels already come from where the folder was found: Claude history → claude, else zsh; verified in `load`.)
- [ ] **Step 8: Run all tests and svelte-check** → PASS, 0 errors. **Commit** `Import a theme from the terminal you came from`.

### Task 5: Ship and see it

- [ ] `sh scripts/install.sh`, wait for `installed` in `~/Library/Logs/rume-install.log`.
- [ ] Copy the app into the `messy` VM (no AI) with `scripts/sim/vm.sh` style ssh tar, launch it, and check by eye: project line shows README descriptions, sidebar shows fact lines, ⌘K Enter opens and previews, theme import works with a Ghostty file, `#command` still greyed (plan B lifts that).
