# Structured output

Author: Bishwas Bhandari

Every surface that shows a result (command output, quick answers, answers
about past work, finished-run notices) renders from one typed structure,
and one registry turns that structure into components and actions. A fix to
how a table, a folder or a link shows up lands everywhere at once.

## Why

Today each surface guesses. `shape()` reads printed text and picks one of
five layouts, `marks()` colours tokens inside a line, `prose()` reads quick
answers, and each surface wires its own clicks. Every new tool prints a new
shape, so every new shape is a new bug: a branch name wrapped letter by
letter, a folder that opened as a file, three commands mashed into one
table, no way to open a worktree's session from the list that names it.

## Goals

1. One structure, `View`, for anything Rume shows as a result.
2. Producers turn their input into a `View`; they never touch markup.
3. One renderer and one action table; a value's kind decides how it looks
   and what clicking it does, wherever it appears.
4. Structured input first: ask tools and models for structured output
   instead of reverse engineering printed text.

## Non-goals and anti-goals

- No parser per tool (git, gh, docker, kubectl, npm). Tools that print JSON
  or porcelain get it for free; the rest go through the general text reader.
- No second AI pass that rewrites raw output. It is slow, costs a call per
  command, and can invent rows.
- No new dependencies.
- Anti-goal: anything that renders worse than today's plain line, or any
  lost feature, colour or click.

## The structure

```
View  = Block[]
Block = section { title, blocks }        one per step of a chained command
      | table   { columns: { name, kind }[], rows: Value[][] }
      | record  { fields: { name, value: Value }[] }
      | list    { items: Value[] }
      | prose   { paras }                quick answers, as today
      | code    { text }                 copyable, never wrapped
      | note    { tone: good | warn | bad | dim, text }
Value = { text, kind, target? }
kind  = folder | file | url | ref | commit | branch | time | duration
      | number | status | command | plain
```

TypeScript types in `src/lib/view/`, a serde mirror in Rust so the backend
can hand over a `View` directly.

## Producers

| Input | Becomes |
|---|---|
| JSON, any shape | array of objects is a table (columns from the union of keys, one kind per column), an object is a record, nested values fold into a child block |
| Printed text | today's `shape()` rules, now emitting `View`; the fallback |
| A chained command | one section per step, so `a && b && c` shows three blocks |
| Quick answers | the model is shown the `View` schema and may answer in it; plain text still renders as prose |

Structured input: the command writer gets one general instruction, use a
tool's machine readable output (JSON, porcelain, a format flag) when it has
one. No list of tools.

## Kinds and actions

One classifier, `kindOf(text)`, absorbs the token rules in `marks()`; the
backend confirms whether a path is a folder or a file. One table maps kind
to look and action:

| Kind | Action |
|---|---|
| folder | opens in Rume, with its sessions |
| file | opens the preview |
| url | opens in the browser |
| ref, commit, branch | copy; opens on the remote when its URL is known |
| command | runs in a tab |
| time, duration | relative label, exact value on hover |
| status | coloured with today's good, warn and bad colours |

## Where it lands

On the `structure` branch, as part of the codebase cleanup. `Output.svelte`,
`Prose.svelte`, the quick and past-work answers and the run notices move to
the renderer. Search rows already carry structure and stay as they are.

## Proof

Producers and the classifier are pure functions with tests over outputs of
many kinds of tool, named generically. The visual harness gets a scenario
per block and kind, and every existing scenario must stay identical except
where this design deliberately changes a layout.
