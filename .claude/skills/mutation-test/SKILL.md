---
name: mutation-test
description: Check that every test and fixture a change adds or edits fails when what it pins is broken, by making temporary mutations and running it. Fix a test that survives a mutation it should catch, and delete a vacuous one. Run before opening a pull request, and before pushing more commits to an open one, when those commits add or edit tests or fixtures.
argument-hint: "[revision range]"
---

# Mutation test

A test is worth keeping when it fails once the behaviour it claims to pin
breaks, and passes while that behaviour holds. The steps below break, one at a
time, what each test claims to pin, and run the test to confirm that it fails.

## 1. Start from a clean tree

Commit the work first. Each mutation is undone with `git restore`, which also
discards whatever was not committed, and `git status --short` has to print
nothing before the first mutation.

## 2. Find the tests

Given a revision range as an argument, the change is that range. Otherwise it
is the branch from where it left `master`:

```bash
git diff --stat "$(git merge-base origin/master HEAD)" HEAD
```

The tests under review are every test the change adds or edits. Among the
kinds:

- a fixture under `ui/`, which `tests/ui.rs` runs, and the `.stderr` and any
  `.diff` beside it;
- a directory under `ui-toml/`, and the `#[test]` under `tests/` that runs
  it;
- a crate under `tests/fixtures/`, and the expectations stored with it;
- a `#[test]` function anywhere in the workspace;
- a JavaScript test under `pages/tests/`.

A fixture holding several cases is several tests: a `// Bad:` case, a
`// Good:` case and a `// Not flagged:` case each claim something different.

## 3. State what each test pins

For each test or case, write down the behaviour it pins, taken from its doc,
its label or its name, and the code that produces that behaviour. A test whose
claim cannot be stated is the first finding.

## 4. Mutate, predict, run

For each claim, make the smallest edit that breaks it, write down the failure
you expect, run the test, and compare. Kinds of mutation:

- **Break the code under test.** Delete the guard the test is about, invert
  its condition, move a threshold by one, or return before the branch runs. A
  test that stays green does not pin that code.
- **Break the input.** Rewrite a flagged case into the form the lint accepts:
  the diagnostic has to disappear from the output. Rewrite a case that is not
  flagged into the nearest form that should be flagged: a diagnostic has to
  appear. If none appears, either the case is not near the boundary it claims
  to sit on, or the lint misses that form.
- **Break the expectation.** Edit a line of the recorded `.stderr`, an
  expected value, or a stored output. If the test still passes, it never
  compares against that file: a fixture no test collects, a `ui-toml/`
  directory no `#[test]` names, or an assertion behind a `cfg` that is off.

Break the input of a fixture on a copy of it, not on the fixture itself.
Before compiletest starts, the UI harness applies each `.diff` stored beside a
fixture, and one that no longer applies stops the whole run before any fixture
is checked. A mutation does that when it changes a line the `.diff`
rewrites, as rewriting a flagged case of a `// run-rustfix` fixture does, or
when it adds or removes a line above one of its hunks. To make a copy of
`<stem>.rs`:

1. Copy it beside itself as `<stem>_mut_<n>.rs`, with a number of your own for
   `<n>`. Blank its `// run-rustfix` and `// rustfix-only-machine-applicable`
   lines rather than deleting them, so that its line numbers stay put.
2. Copy `<stem>.stderr` to `<stem>_mut_<n>.stderr`, with each `$DIR/<stem>.rs`
   in it renamed to `$DIR/<stem>_mut_<n>.rs`. Copy no `.diff`.
3. Mutate the copy, and delete both files once the run is read.

The expected failure is the predicted test failing for the predicted reason.
For a fixture, the diff compiletest prints for it shows the diagnostics the
mutation changed, not a compile error in the fixture. Two more changes belong
to the prediction:

- A diagnostic quotes its source line, so a case that shares its line with
  the one mutated changes too, in the quoted line and in any suggestion.
- A mutation to code fails every fixture that holds the shape it breaks,
  fixtures of other rules included, since a fixture shows every rule that
  fires on it. Each of those diffs shows the predicted change, on that
  fixture's own case of the shape.

A failure for any other reason means either the mutation missed its target or
the test pins something other than its claim. Find out which before going on.

Run only the target that holds the test, not the whole suite. The UI harness
refuses a run whose `TMPDIR` is not a `perfectionist-tests` directory, which is
what `just test` sets. Create it once:

```bash
mkdir -p "${TMPDIR:-/tmp}/perfectionist-tests"
```

Then each run is the command for the target that holds the test:

```bash
TMPDIR="${TMPDIR:-/tmp}/perfectionist-tests" cargo test --test ui
TMPDIR="${TMPDIR:-/tmp}/perfectionist-tests" cargo test --test <file stem under tests/> <test name>
cargo test --package <package> --lib <test name>
cargo test --package <package> --bins <test name>
just test-js
```

A unit test runs under `--lib` where the package's library compiles it, and
under `--bins` where a binary does, as in a package with no library.

`--test ui` runs the whole `ui/` sweep, since compiletest takes no filter
here. It reports each fixture's diff on its own, so mutations to several
fixtures can share one run, and so can mutations to several copies of one.
Mutations to code cannot share a run: each one changes the code that every
fixture runs through, so a failure does not show which mutation caused it.

Never bless while a mutation is in place. `just bless` and
`PERFECTIONIST_BLESS=true` record whatever the mutant printed, so the test
passes and the recorded expectation is now wrong.

Undo each mutation with `git restore <path>` before making the next, and check
that `git status --short` prints nothing.

## 5. Act on each result

- **Fails as predicted.** The test is good. Leave it.
- **Passes.** The test is flawed. Fix it so the mutation makes it fail: add
  the case that reaches the code, assert the value rather than its presence,
  or point the test at the fixture it was meant to run. Repeat the mutation
  to confirm the fix.
- **Fails some other way.** Find out why before changing the test.
- **Passes under every mutation of its claim.** The test is vacuous, so
  delete it. It asserts something true by construction: an `all` over an
  empty collection, a property the type already guarantees, an empty
  `.stderr` for input the lint never examines.
- **Fails only where another test with the same claim fails.** If every
  mutation tried fails both, one of them is redundant, so delete it.

A fix or a deletion is a change like any other, so finish with `just all`.

## 6. Report

Give one row per test or case: its claim, each mutation tried, the result, and
what was done about it.
