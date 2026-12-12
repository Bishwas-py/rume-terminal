# Rume without AI

Author: Bishwas Bhandari

Every AI feature either gets a non-AI version of equal value, or is replaced
by a different feature worth having. With AI connected, the AI behaviour sits
on top; nothing gets worse.

| # | Where | Without AI | Verdict |
|---|---|---|---|
| 1 | `#command` | offline intents, resolvers, teach-it (rest of this doc) | alternative |
| 2 | ⌘K then Enter (Claude answers) | Enter opens the top match; the answer card becomes a quick look: README, file or note preview in the palette | replace |
| 3 | `#settings` in plain words | the same matcher over a small set of settings intents | alternative |
| 4 | sidebar "where work stands" line | factual line: uncommitted count, last command and when, branch | alternative |
| 5 | project line above the prompt | description from package.json, Cargo.toml or README; else branch, unpushed and changed counts. Stop caching failed AI calls as empty | alternative |
| 6 | theme menu "change the look with claude" | import colours from iTerm2, Ghostty, Alacritty, VS Code themes | replace |
| 7 | "pick up where you left off" (Claude sessions) | Rume's own sessions: last tabs, cwd and commands per folder | alternative |
| 8 | folder label says "claude" | show what is really running | fix |

The rest of this document details row 1, the largest.

## #command without AI

## Why

Rume goes to people who have no Claude, no Codex and no API key. For them
`#command` is greyed out today, so the palette's most useful entry is dead.
Users type the way they talk ("can you push this to my fucking repo",
"open my current local url in chrome"), and the terminal should still do
the right thing, offline, with no model of any kind.

## Goals

- Messy, casual, typo'd, sweary requests map to the right action.
- The action fits the folder's real state (commit before push, stash before pull).
- Works offline on every Mac, instantly, with no download and no account.
- Grows from use: a phrase it does not know can be taught once.

## Non-goals

- Open-ended tasks with no defined intent ("convert every png here to webp").
  Those go to Claude or Codex when connected, or get an honest "don't know this yet".
- Any generative or neural model, any network call.
- Bring-your-own API key (later, separate work).

## Anti-goals

- Running a wrong command with confidence. A miss must show choices, never guess.
- Feeling like a menu of fixed phrases.
- Being slower than typing the command yourself (target under 20 ms to match).

## Approaches

| # | Approach | Verdict |
|---|---|---|
| 1 | Fixed list of about 9 recipes | rejected: a demo, not a product |
| 2 | Word vectors (TF-IDF over words and character 3-grams) plus synonyms, picking among many intents, each with many example phrasings | **chosen**: no model, a few KB, typo-tolerant, testable |
| 3 | Small neural embedding model (about 25 to 90 MB) | later, only if real paraphrases keep missing |
| 4 | Apple on-device model or a bundled LLM | out: that is AI, which this design is about not needing |

## How it works

1. **Normalize**: lowercase, strip punctuation, map synonyms
   (ship, upload, send up → push; kill, stop, free → kill; chrome, google chrome → Google Chrome).
2. **Match**: vectorize the request (words plus character 3-grams, TF-IDF weights
   built from the example phrasings), cosine against every example, best score per intent.
3. **Gate**: act only when the top intent clears a threshold *and* beats the
   runner-up by a margin. Otherwise show the top 3 as "did you mean", run nothing.
   Threshold and margin are tuned on the test corpus below.
4. **Fill slots** with resolvers (below). A required slot that resolves to nothing
   shows what is missing instead of running.
5. **Check state** and build the command (e.g. `git.push` adds and commits first
   when the tree is dirty, uses `-u origin <branch>` when there is no upstream).
6. **Run** through the existing `run_command` (unique key, no duplicate runs,
   output tail). Destructive intents keep the existing second-Enter rule (`needs_ok`).

When Claude or Codex is connected, intents run first anyway (instant and free);
the AI only gets requests that fail the gate.

## Resolvers

Each turns a phrase into a real value from this Mac.

| Resolver | From |
|---|---|
| this project / here | active tab's folder |
| a named project | Rume's indexed projects, fuzzy by name |
| my local url / localhost / the dev server | the last `http://localhost:*` or `127.0.0.1:*` printed in this folder's terminals, else ports this user's processes listen on (`lsof -iTCP -sTCP:LISTEN`) |
| a browser or app | apps in `/Applications` and `~/Applications`, fuzzy by name, with synonyms |
| port N | number in the request |
| a URL | URL in the request |
| branch / name | quoted text or the word after "branch", "called", "named" |
| the repo / remote | `git remote get-url origin` |
| run / build / test / install | the project's own tool: bun, npm, pnpm, yarn, cargo, make, uv, poetry, go, swift |
| editor | first installed of Cursor, VS Code, Zed, Sublime, else the default app |

## Intents at launch

About 45, each with 20 to 40 example phrasings written to include slang, typos and swearing.

- **git**: push, pull, commit, status, what changed, log, new branch, switch branch,
  stash, unstash, undo last commit (asks), discard changes (asks), clone, open repo on the web, open a PR (gh).
- **project**: run / dev, build, test, install deps, open in editor, open in Finder,
  open project in Rume, copy path, folder size.
- **web**: open local url in a browser, open a URL, search the web for X,
  open the GitHub page of this project.
- **system**: what is on port N, kill port N (asks), open app X, quit app X (asks),
  disk space, my IP, battery.
- **files**: find a file, open a file, make a folder, zip this folder, reveal in Finder.

## Teach it

When a request fails the gate and the user then runs a command in that
folder within a minute, Rume offers once: "remember 'X' as this?". A yes saves
the phrase and the command (with the folder or project generalized to a slot
where it appears) to the user's own intents file, which joins matching on the
next request. Taught intents are listed and removable in settings.

## Unmatched, no AI

- Looks like a shell command (starts with a known binary on PATH): run it as typed.
- Otherwise: "don't know this yet", the 3 nearest intents, and the teach-it hint.

## Testing

- A committed corpus of about 400 messy sentences, each labelled with its intent
  and expected command, plus about 100 out-of-scope sentences labelled "none".
- Pass bar: at least 90% top-1 correct on in-scope, and zero out-of-scope
  sentences run (all must fail the gate).
- Resolvers unit-tested on fixtures (fake folders, fake terminal output, fake app lists).

## Where it lives

- `src-tauri/src/intent.rs`: normalize, vectorize, match, gate (pure, tested).
- `src-tauri/intents.json`: intents and phrasings, compiled in with `include_str!`.
- Resolvers and command building next to the existing `folder_context` in `lib.rs` / `core.rs`.
- `Search.svelte`: `#command` is always enabled; it shows the matched intent and
  the command it ran, or the "did you mean" choices.

## Decisions from review

- **Commit message without AI** (builder's call, marked): written from what changed,
  never a fixed "wip": the changed file names in plain words, e.g.
  "update search palette and lib", "add design doc", "remove old icon".
- **Shell-command fallback** (builder's call): runs only *after* the gate fails, and
  only when the first word is on PATH and the rest reads like arguments (flags, paths,
  no words like my, the, it, this, that, me, please). The out-of-scope corpus includes
  PATH-word sentences like "open my mail", "kill it", "make it faster", "test this".
- **Run or preview** (answered earlier by the owner: "it supposed to make things move"):
  a match runs on the first Enter and shows the command it ran. Each intent carries its
  own `asks` flag for a second Enter, in addition to `needs_ok`, so `git restore .`,
  `git reset --soft HEAD~1` and quitting an app always wait.
- **Teach it** (builder's call): watches commands run from the palette *and* from
  terminal tabs in that folder, using the per-tab command Rume already tracks for tab
  titles. No shell history reading.

## Open, outside this design

- Mac App Store sandbox blocks running the user's real shell, reading `~/` and
  shell history. That decides whether this ships through the App Store or as a
  direct download, and must be settled before submission.

## Left to the builder

Exact threshold and margin values (from the corpus), synonym list contents,
TF-IDF details, the wording of messages.
