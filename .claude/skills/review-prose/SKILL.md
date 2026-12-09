---
name: review-prose
description: Review the prose a change adds or edits (doc comments, comments, markdown, fixture labels, diagnostic text) against the writing conventions in CLAUDE.md and planned-rules/IMPLEMENTATION_CONVENTIONS.md, and fix every violation. Run before every commit over the staged diff, and by hand over a branch or a pull request.
argument-hint: "[revision range]"
---

# Review prose

The writing conventions live in [`CLAUDE.md`](../../../CLAUDE.md) and
[`planned-rules/IMPLEMENTATION_CONVENTIONS.md`](../../../planned-rules/IMPLEMENTATION_CONVENTIONS.md).
This skill says how to check a diff against them. It does not restate them,
so read them from the files every time rather than from memory.

## 1. Settle the diff

- Given a revision range as an argument, review `git diff <range>`.
- Before a commit, review the staged diff, `git diff --cached`.
- Otherwise, review the branch from where it left `master`, working tree
  included: `git diff "$(git merge-base origin/master HEAD)"`.

## 2. Read the conventions

Read `CLAUDE.md` and `planned-rules/IMPLEMENTATION_CONVENTIONS.md` whole.
Every section about how prose is written applies, and so does every section
that governs one kind of doc, such as a rule's `declare_tool_lint!` rustdoc, a
`Config` field doc, a fixture label or a planning file. Several conventions
cover only some docs, such as shipped docs or rustdoc-bound docs, and each
says which docs those are. Settle which kind of doc each passage is before you
apply them.

## 3. Collect the passages

The prose under review is every passage the diff adds or edits. Among the
kinds:

- doc comments and comments in Rust, and the diagnostic messages, notes and
  help text a lint emits;
- markdown, planning files and skills included;
- labels and comments in fixtures under `ui/`, `ui-toml/` and
  `tests/fixtures/`;
- comments in shell scripts, JavaScript, CSS, TOML, YAML and the `justfile`.

Read each passage whole, not only its changed lines. Read the untouched
passages next to it as well: a passage inserted between two others can turn an
unchanged "the case below" into a reference to the wrong item.

Leave out what the repository generates, and review its source instead.
`rules/*.md` is rendered from the rule's rustdoc, and a `.stderr` records what
the driver printed.

## 4. Check every passage against every convention

Take the conventions one at a time, and check every passage in the diff
against each one. Reading a passage once against all of them at once checks it
only against the few that come to mind.

Where a convention names a grep or a sweep, run it over the files in the diff,
and judge each hit by reading it whole rather than counting hits.

## 5. Fix

Rewrite each violation where it is written, then read the rewrite against the
conventions again, since a rewrite can break a convention the original kept.

A fix can change a file the repository generates or records:

- A fix to a rule's `declare_tool_lint!` rustdoc or `Config` docs changes
  `rules/*.md`. Run `just gen-rules-md`.
- A fix to a fixture comment can change the fixture's `.stderr`, for the
  reason
  [Every passage must read on its own](../../../CLAUDE.md#every-passage-must-read-on-its-own)
  gives. Run `just bless` and read the diff it leaves.

A fix to a Rust file goes through `just all` like any other change to one.

## 6. Record the review

Before a commit, once the fixes are staged, run:

```bash
.claude/skills/review-prose/scripts/reviewed-tree.bash record
```

It records the staged tree. In Claude Code, the hook in
[`.claude/settings.json`](../../settings.json) refuses a `git commit` whose
staged tree is not the one recorded, so anything staged after the record
needs another review and another record.

## 7. Report

List each violation: where it is, which convention it breaks (by heading), and
how it was fixed. If the diff held none, say so.
