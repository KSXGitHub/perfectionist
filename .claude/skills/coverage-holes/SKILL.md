---
name: coverage-holes
description: Run the tests a change adds under llvm-cov coverage, find the lines the change adds that no test runs, and close each hole by adding the test that reaches it or deleting it as dead code. Run before opening a pull request, and before pushing more commits to an open one, when those commits add or edit Rust code.
argument-hint: "[revision range]"
---

# Coverage holes

A line the change adds that no test runs is most often a case the tests miss
or code that nothing can reach. This skill finds those lines and settles each
one.

## 1. Run the tests under coverage

The tools are `cargo-llvm-cov` and the toolchain's `llvm-tools-preview`
component, which `rust-toolchain` already names. If
`cargo llvm-cov --version` fails, install `cargo-llvm-cov`:

```bash
cargo install --locked cargo-llvm-cov
```

Run the tests through `cargo llvm-cov show-env` rather than
`cargo llvm-cov test`. The UI harness builds the lint library with a cargo run
of its own, and the dylint driver loads that library in a process of its own.
Under `cargo llvm-cov test`, that nested build writes the library to a target
directory the report never reads, so none of the lint's lines are measured.
`show-env` exports the environment instead, and every cargo run under it,
nested ones included, instruments the workspace's crates and writes its
profiles where `cargo llvm-cov report` reads them.

Run the whole block as one shell command from the repository root. The
variables it exports last only as long as that shell, and the reports have to
be written under them, since `cargo llvm-cov report` finds the profiles
through them.

The block builds into `target/coverage`, a target directory of its own. The
instrumented build then leaves the ordinary one under `target/debug` alone, and
`cargo llvm-cov clean` finds the cargo `CACHEDIR.TAG` it requires before it
deletes anything, which `target/` itself can lack.

```bash
export CARGO_TARGET_DIR="$PWD/target/coverage"
source <(cargo llvm-cov show-env --sh)
cargo llvm-cov clean --workspace
export TMPDIR="${TMPDIR:-/tmp}/perfectionist-tests"
mkdir -p "$TMPDIR"
cargo test --test <file stem under tests/>
cargo llvm-cov report --lcov --output-path target/coverage/coverage.lcov
cargo llvm-cov report --text --output-dir target/coverage
```

Run the test targets that hold the tests the change adds or edits: the `ui`
target for a fixture under `ui/`, the target under `tests/` for a directory
under `ui-toml/` or a crate under `tests/fixtures/`, and
`--package <package> --lib` for a unit test. Their profiles add up into one
report.

## 2. Find the holes the change adds

```bash
.claude/skills/coverage-holes/scripts/uncovered-added-lines.bash target/coverage/coverage.lcov
```

The script diffs the working tree against where the branch left `master`. A
second argument names another base, such as the start of a revision range
this skill was given. It prints each run of lines that the change adds and the
report records as never run. A hole outside the change is not this skill's
business, even when the change's tests come near it.

The LCOV report is per line, so a line that ran is not a hole there even when
part of it never did: the right side of a `||` that never ran, or a `?` that
never returned early. The text report holds an annotated copy of each source
file under `target/coverage/text/coverage/`, at the file's absolute path
with `.txt` appended, and marks each region of a line that never ran with a
`^0` on the line beneath it. Read it for every file the change touches, and
treat a `^0` under a line the change adds as a hole.

## 3. Settle each hole

For each hole, find the input that would reach it. Read the callers and the
types, not only the function the hole is in.

- **An input reaches it.** The tests miss a case. Add the test that reaches
  the hole: a fixture case for lint behaviour, whose `.stderr` shows what the
  lint does with it, or a `#[test]` for a helper. Write it to the repository's
  conventions for tests and fixtures, and label it with the behaviour it pins.
- **No input reaches it.** The code is dead. Delete it, along with whatever
  existed only to serve it. Where the hole is a branch the types could rule
  out, prefer changing the types so that the branch cannot be written.
- **Only a failure of the environment reaches it**, such as an I/O error or a
  toolchain the harness cannot build. Keep it, and name it in the report so a
  reader knows it was weighed.

Then run the coverage again, over the targets that hold the change's tests and
the tests added for the holes, and check that every hole is either gone or
named in the report.

A new test or a deletion is a change like any other, so finish with
`just all`.

## 4. Report

List each hole: where it is, which kind of hole it was, and what was done.
