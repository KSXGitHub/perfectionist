---
name: coverage-holes
description: Run the tests that reach a change under llvm-cov coverage, find the code the change adds that no test runs and the conditions it adds that no test makes both true and false, and settle each hole by adding the test that reaches it or deleting it as dead code. Run before opening a pull request, and before pushing more commits to an open one, when those commits add or edit Rust code.
argument-hint: "[revision range]"
---

# Coverage holes

Code the change adds that no test runs, or a condition it adds that no test
makes both true and false, is most often a case the tests miss or code that
nothing can reach. This skill finds those holes and settles each one.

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

Run this block from the repository root as one shell command:

```bash
export CARGO_TARGET_DIR="$PWD/target/coverage"
source <(cargo llvm-cov show-env --sh --branch)
cargo llvm-cov clean --workspace
export TMPDIR="${TMPDIR:-/tmp}/perfectionist-tests"
mkdir -p "$TMPDIR"
cargo test --test <file stem under tests/>
cargo llvm-cov report --package <package> --json --output-path target/coverage/coverage.json
cargo llvm-cov report --package <package> --text --output-dir target/coverage
```

`--branch` counts how often each condition was true and how often it was
false. A condition that was never false still ran, and so did its line and its
region, so only those counts show it. cargo-llvm-cov warns that the option is
unstable and accepts it, though `show-env --help` does not list it. It needs a
nightly toolchain, which `rust-toolchain` names.

The variables the block exports last only as long as its shell, and the
reports have to be written under them, since `cargo llvm-cov report` finds the
profiles through them.

The block builds into `target/coverage`, a target directory of its own. The
instrumented build then leaves the ordinary one under `target/debug` alone, and
`cargo llvm-cov clean` finds the cargo `CACHEDIR.TAG` it requires before it
deletes anything, which `target/` itself can lack.

`cargo llvm-cov clean --workspace` deletes the profiles of earlier runs and the
workspace's build artifacts, so every workspace crate is rebuilt with coverage
and the report holds this run alone. Without it, a build that an earlier run
left in `target/coverage` without coverage is reused as it is, because the
coverage flags reach the compiler through a `RUSTC_WRAPPER`, and cargo does not
rebuild when the wrapper or its flags change. The report then reads as though
no test ran the change. Keep it, and run every target the change needs inside
the one block: a second block cleans again, and its report holds only its own
targets.

Run the test targets that reach the code the change adds lines to, as well as
those that hold the tests it adds or edits. For a lint rule, those are the `ui`
target, which runs every fixture under `ui/`, and the target under `tests/`
that runs the rule's directories under `ui-toml/`. For a helper that several
rules share, they are the targets of each rule that calls it. For a unit test,
the target is `--package <package> --lib` where the package's library compiles
the test, and `--package <package> --bins` where a binary does, as in a package
with no library. A change that only rewrites code adds no test of its own and
still needs the targets that test that code. Their profiles add up into one
report.

Give each report command a `--package` for each package the change adds
lines to, by the `name` in its `Cargo.toml`. A report covers only the packages
it is given. Given none, it covers the `perfectionist` package alone and
leaves out the files of the workspace's other packages, such as those under
`tools/`.

Leave out the tests that run `cargo dylint` on a project of their own: a crate
under `tests/fixtures/`, or one a test writes from sources it holds or reads
from there. Each of them passes `shared_target_dir()` or calls into
`_utils::autofix`, and loads a library cached under
`target/integration-fixtures` or `target/autofix-fixtures`, outside the block's
target directory:

- A library an ordinary run cached there is not rebuilt under the block, so
  those tests measure nothing.
- A library first built under the block stays there with coverage, and every
  later ordinary run of those tests writes `.profraw` files into the fixture
  directories, where the autofix tests fail on them. If one of those tests ran
  under the block, delete `target/integration-fixtures/dylint/libraries` and
  each `target/autofix-fixtures/*/dylint/libraries`, which the next ordinary
  run rebuilds.

A target under `tests/` can hold both a UI test and a test that runs
`cargo dylint` on a project of its own. There, name the tests to run rather
than running the target whole:
`cargo test --test <file stem> -- --list` prints their names, and
`cargo test --test <file stem> -- <test name> <test name>` runs only those.

Where a fixture under `ui/` or `ui-toml/` reaches the code that a left-out
test checks, run the fixture's target instead. A hole that only a left-out
test reaches still reads as a hole, so check each hole against those tests
before settling it, as step 3 describes.

## 2. Find the holes the change adds

```bash
just coverage-holes target/coverage/coverage.json
```

Run it as a command of its own, outside the block in step 1. Under the block's
variables, cargo would build the tool with coverage, and every later run of it
would write a `.profraw` file into the repository.

The tool diffs the working tree against where the branch left `master`, and
counts a Rust file git does not track as added in full. A second argument
names another base, such as the start of a revision range this skill was given.
It prints each hole the change adds, with where it starts and what never
happened there:

- **A run of lines** that never ran.
- **A region** that never ran, on a line that did. A region is part of a line,
  such as a `?` that never returned early or the right side of a `||` that
  never ran, and the line around it counts as run.
- **A condition** that was never true, never false, or never evaluated, on a
  line that ran. Among conditions are the condition of an `if`, an operand of
  `&&` or `||`, a match guard and the pattern of a `let ... else`.

A region is the change's when it starts on a line the change adds, and a
condition is the change's when any line it covers is added. Leave a hole
outside the change alone, even in a function the change's tests call. A line
the change moves or rewrites counts as added, so a refactor can bring a hole
that was already there into the change.

Before it prints a hole, the tool checks that the report measured the change.
It leaves out tests and fixtures, which no report lists. It fails when the
report lists a file the change adds lines to without any line of it run, or
lists none of those files: it names them on stderr, prints no hole, and exits
with status 1. A failed check means that the measurement failed or that no
target in the run reaches those files, not that every line of them is a hole.
Run step 1 again with the targets that reach them, and delete no code on a
report that failed the check.

Where the report lists some of the files the change adds lines to and not
others, the check covers the listed ones, and the tool names the others on
stderr. No report lists a file with no function, such as `src/rules.rs`, or a
file whose name cargo-llvm-cov's default filter drops, such as
`src/rules/excessive_inline_tests.rs`, and no report can show the coverage of
the second kind. Any other file the tool names there was not compiled by the
run, so run a target that compiles it.

Read the text report around each hole before settling it. It holds an
annotated copy of each source file under `target/coverage/text/coverage/`, at
the file's absolute path with `.txt` appended. Beside each line it prints how
often the line ran. Beneath a line it marks each region the tool prints with a
`^0`, and prints each condition's counts as
`Branch (<line>:<column>): [True: <count>, False: <count>]`, once for each
instantiation of a generic function and once for each binary that compiles the
file. The tool reads the sum of those counts. A region at a macro call is a
region of the macro's expansion, which the source does not show: under
`matches!`, it is the arm that yields `false`.

## 3. Settle each hole

For each hole, find the input that would reach it, which for a condition is
the input that gives it the value it never had. Read the callers and the types,
not only the function the hole is in.

Before settling that no input reaches a hole, check it: which inputs reach a
piece of code is easy to misjudge by reading, and a fixture of another rule can
hold a shape that the rule's own fixtures lack. Plant a `panic!` with a message
of its own at the hole, or under the condition where it has the value it never
had. Outside the block, run every target that reaches the code, the whole `ui`
target included, and the tests step 1 leaves out. Then undo the `panic!`. A
test that fails with that message reaches the hole, and its input is the case
to add.

- **An input reaches it.** The tests miss a case. Add the test that reaches
  the hole: a fixture case for lint behaviour, whose `.stderr` shows what the
  lint does with it, or a `#[test]` for a helper. Write it to the repository's
  conventions for tests and fixtures, and label it with the behaviour it pins.
- **No input reaches it.** The code is dead. Delete it, along with whatever
  existed only to serve it. Where the hole is a branch the types could rule
  out, prefer changing the types so that the branch cannot be written. Where
  nothing reaches the code only because of a guard elsewhere, such as a check
  its caller makes, name that guard in a comment where the code was, and add a
  case that fails when the guard is loosened. Loosen the guard to see the case
  fail, as the `mutation-test` skill describes.
- **No input reaches it, but it is a fallback in code that runs inside rustc**,
  such as a lint: a `?` over an `Option` that a rustc query returns, or the
  fallback of a `let ... else` over a rustc value, which skips one diagnostic
  silently. Keep it, and name it in the report with the invariant of
  rustc's that rules it out. Do not replace it with `unwrap` or `expect`: if
  the invariant turns out not to hold, they panic inside rustc, which stops
  the compilation and fails the user's build, where the fallback skipped one
  diagnostic.
- **Only a failure of the environment reaches it**, such as an I/O error or a
  toolchain the harness cannot build. Keep it, and name it in the report so a
  reader knows it was weighed.

Then run the coverage again, over the targets of step 1 and those that hold the
tests added for the holes, and check that every hole is either gone or named in
the report.

A new test or a deletion is a change like any other, so finish with
`just all`.

## 4. Report

List each hole: where it is, which kind of hole it was, and what was done.
