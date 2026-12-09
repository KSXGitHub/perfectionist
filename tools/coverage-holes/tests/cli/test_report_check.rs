//! The check that the report measured the change.

use super::test_fixtures::{REPORT, Repository, assert_failed, assert_holes, stderr, stdout};
use std::fs;

#[test]
fn file_the_report_does_not_list_named_on_stderr() {
    let repository = Repository::new(&[("src/lib.rs", "one\n"), ("src/rules.rs", "mod a;\n")]);
    repository.write("src/lib.rs", "one\ntwo\n");
    repository.write("src/rules.rs", "mod a;\nmod b;\n");
    repository.report(&[
        ("src/lib.rs", &[(1, 1), (2, 0)]),
        ("/elsewhere/dependency.rs", &[(1, 0)]),
    ]);
    let output = repository.run(&[]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(stdout(&output), "src/lib.rs:2\n");
    assert_eq!(
        stderr(&output),
        "coverage-holes: the report does not list these files, so no hole is printed for them:\n\
         \x20 src/rules.rs\n\
         The report leaves out a file with no function and one its filter drops by name,\n\
         such as one ending in _tests.rs. Any other file here was not compiled by the run.\n",
    );
}

#[test]
fn empty_report_fails_the_check() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    repository.write("src/lib.rs", "one\ntwo\n");
    repository.write(REPORT, "");
    let output = repository.run(&[]);
    assert_failed(
        &output,
        "None of these files the change adds lines to is in the report:\n  src/lib.rs\n",
    );
    assert_eq!(
        stderr(&output),
        "coverage-holes: the report did not measure the change, so no hole is printed.\n\
         None of these files the change adds lines to is in the report:\n\
         \x20 src/lib.rs\n\
         Either the measurement failed, no target in the run compiles these files, or\n\
         none of them holds a function, which leaves the change nothing to measure.\n\
         Run the coverage again with a target that does, before reading any hole.\n",
    );
}

#[test]
fn idle_file_fails_the_check() {
    let repository = Repository::new(&[("src/busy.rs", "one\n"), ("src/idle.rs", "one\n")]);
    repository.write("src/busy.rs", "one\ntwo\n");
    repository.write("src/idle.rs", "one\ntwo\n");
    repository.report(&[
        ("src/busy.rs", &[(1, 1), (2, 0)]),
        ("src/idle.rs", &[(1, 0), (2, 0)]),
    ]);
    let output = repository.run(&[]);
    assert_failed(
        &output,
        "The report lists no line of these files as run:\n  src/idle.rs\n",
    );
    assert_eq!(
        stderr(&output),
        "coverage-holes: the report did not measure the change, so no hole is printed.\n\
         The report lists no line of these files as run:\n\
         \x20 src/idle.rs\n\
         Either the measurement failed or no target in the run executes these files.\n\
         Run the coverage again with a target that does, before reading any hole.\n",
    );
}

#[test]
fn change_to_tests_and_fixtures_alone_passes() {
    let repository = Repository::new(&[
        ("tests/cli.rs", "one\n"),
        ("ui/fixture.rs", "one\n"),
        ("src/x/tests.rs", "one\n"),
    ]);
    repository.write("tests/cli.rs", "one\ntwo\n");
    repository.write("ui/fixture.rs", "one\ntwo\n");
    repository.write("src/x/tests.rs", "one\ntwo\n");
    repository.write(REPORT, "");
    assert_holes(&repository.run(&[]), "");
}

#[test]
fn change_that_only_removes_lines_passes() {
    let repository = Repository::new(&[("src/lib.rs", "one\ntwo\n"), ("src/gone.rs", "one\n")]);
    repository.write("src/lib.rs", "one\n");
    fs::remove_file(repository.path().join("src/gone.rs")).expect("delete the file");
    repository.write(REPORT, "");
    assert_holes(&repository.run(&[]), "");
}
