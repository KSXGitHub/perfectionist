use super::{Hole, Outcome, find_holes, holds_tests};
use crate::diff::AddedLines;
use crate::lcov::Coverage;
use std::path::Path;

/// A report over the top level `/repository` that lists, for each path,
/// the given lines with the given counts.
fn report(files: &[(&str, &[(u32, u64)])]) -> Coverage {
    let mut text = String::new();
    for (path, lines) in files {
        text.push_str(&format!("SF:/repository/{path}\n"));
        for (line, count) in lines.iter() {
            text.push_str(&format!("DA:{line},{count}\n"));
        }
        text.push_str("end_of_record\n");
    }
    Coverage::parse(&text, Path::new("/repository")).expect("the report parses")
}

/// The lines a change adds to `path`, as `(first, last)` runs.
fn added(path: &str, runs: &[(u32, u32)]) -> AddedLines {
    AddedLines {
        path: path.to_owned(),
        runs: runs.iter().map(|&(first, last)| first..=last).collect(),
    }
}

fn hole(path: &str, first: u32, last: u32) -> Hole {
    Hole {
        path: path.to_owned(),
        first,
        last,
    }
}

fn paths(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}

/// Consecutive lines never run make one hole, and a line that ran or one
/// the report does not list ends it. A line the change does not add is
/// never a hole.
#[test]
fn holes_are_runs_of_added_lines_never_run() {
    let coverage = report(&[(
        "src/lib.rs",
        &[
            (1, 0),
            (2, 0),
            (3, 0),
            (4, 1),
            (5, 0),
            (7, 0),
            (8, 0),
            (10, 0),
            (11, 0),
        ],
    )]);
    let changes = [added("src/lib.rs", &[(2, 8), (11, 12)])];
    assert_eq!(
        find_holes(&changes, &coverage),
        Outcome::Measured {
            holes: vec![
                hole("src/lib.rs", 2, 3),
                hole("src/lib.rs", 5, 5),
                hole("src/lib.rs", 7, 8),
                hole("src/lib.rs", 11, 11),
            ],
            unlisted: Vec::new(),
        },
    );
}

/// Two runs the diff gives as separate hunks still make one hole when
/// their lines are consecutive.
#[test]
fn hole_spans_consecutive_runs() {
    let coverage = report(&[("src/lib.rs", &[(1, 1), (2, 0), (3, 0)])]);
    let changes = [added("src/lib.rs", &[(2, 2), (3, 3)])];
    assert_eq!(
        find_holes(&changes, &coverage),
        Outcome::Measured {
            holes: vec![hole("src/lib.rs", 2, 3)],
            unlisted: Vec::new(),
        },
    );
}

#[test]
fn holes_follow_the_order_of_the_changes() {
    let coverage = report(&[
        ("src/a.rs", &[(1, 0), (2, 1)]),
        ("src/b.rs", &[(1, 0), (2, 1)]),
    ]);
    let changes = [added("src/b.rs", &[(1, 2)]), added("src/a.rs", &[(1, 2)])];
    assert_eq!(
        find_holes(&changes, &coverage),
        Outcome::Measured {
            holes: vec![hole("src/b.rs", 1, 1), hole("src/a.rs", 1, 1)],
            unlisted: Vec::new(),
        },
    );
}

/// A run of holes does not continue from one file into the next.
#[test]
fn hole_ends_at_its_file() {
    let coverage = report(&[
        ("src/a.rs", &[(1, 1), (5, 0)]),
        ("src/b.rs", &[(6, 0), (7, 1)]),
    ]);
    let changes = [added("src/a.rs", &[(5, 5)]), added("src/b.rs", &[(6, 6)])];
    assert_eq!(
        find_holes(&changes, &coverage),
        Outcome::Measured {
            holes: vec![hole("src/a.rs", 5, 5), hole("src/b.rs", 6, 6)],
            unlisted: Vec::new(),
        },
    );
}

/// A file the report does not list is named, and the holes of the files
/// it does list are still found.
#[test]
fn unlisted_file_named_beside_the_holes() {
    let coverage = report(&[("src/lib.rs", &[(1, 1), (2, 0)])]);
    let changes = [
        added("src/rules.rs", &[(3, 4)]),
        added("src/lib.rs", &[(1, 2)]),
        added("tools/x/src/main.rs", &[(1, 1)]),
    ];
    assert_eq!(
        find_holes(&changes, &coverage),
        Outcome::Measured {
            holes: vec![hole("src/lib.rs", 2, 2)],
            unlisted: paths(&["src/rules.rs", "tools/x/src/main.rs"]),
        },
    );
}

/// A listed file with no line run fails the check, even beside a file the
/// report measured, and names only the files with no line run.
#[test]
fn idle_file_fails_the_check() {
    let coverage = report(&[
        ("src/busy.rs", &[(1, 1), (2, 0)]),
        ("src/idle.rs", &[(1, 0), (2, 0)]),
        ("src/also_idle.rs", &[]),
    ]);
    let changes = [
        added("src/busy.rs", &[(1, 2)]),
        added("src/idle.rs", &[(2, 2)]),
        added("src/also_idle.rs", &[(1, 1)]),
        added("src/unlisted.rs", &[(1, 1)]),
    ];
    assert_eq!(
        find_holes(&changes, &coverage),
        Outcome::Idle(paths(&["src/idle.rs", "src/also_idle.rs"])),
    );
}

/// Where the report lists a file with no line run and leaves out another,
/// and no listed file ran, the check fails on the listed file.
#[test]
fn idle_file_fails_the_check_beside_unlisted_files() {
    let coverage = report(&[("src/idle.rs", &[(1, 0)])]);
    let changes = [
        added("src/unlisted.rs", &[(1, 1)]),
        added("src/idle.rs", &[(1, 1)]),
    ];
    assert_eq!(
        find_holes(&changes, &coverage),
        Outcome::Idle(paths(&["src/idle.rs"])),
    );
}

#[test]
fn no_listed_file_fails_the_check() {
    let coverage = report(&[("src/other.rs", &[(1, 1)])]);
    let changes = [added("src/a.rs", &[(1, 1)]), added("src/b.rs", &[(2, 3)])];
    assert_eq!(
        find_holes(&changes, &coverage),
        Outcome::NoneListed(paths(&["src/a.rs", "src/b.rs"])),
    );
}

#[test]
fn empty_report_fails_the_check() {
    let changes = [added("src/a.rs", &[(1, 1)])];
    assert_eq!(
        find_holes(&changes, &report(&[])),
        Outcome::NoneListed(paths(&["src/a.rs"])),
    );
}

/// Tests and fixtures are left out of the check: a change to them alone
/// passes with an empty report, and a change that also leaves a file idle
/// fails the check even when the report lists the test file as run.
#[test]
fn tests_and_fixtures_left_out_of_the_check() {
    let changes = [
        added("tests/cli.rs", &[(1, 1)]),
        added("ui/fixture.rs", &[(1, 1)]),
        added("src/rules/x/tests.rs", &[(1, 1)]),
    ];
    assert_eq!(
        find_holes(&changes, &report(&[])),
        Outcome::Measured {
            holes: Vec::new(),
            unlisted: Vec::new(),
        },
    );
    let coverage = report(&[("tests/cli.rs", &[(1, 1)]), ("src/idle.rs", &[(1, 0)])]);
    let changes = [
        added("tests/cli.rs", &[(1, 1)]),
        added("src/idle.rs", &[(1, 1)]),
    ];
    assert_eq!(
        find_holes(&changes, &coverage),
        Outcome::Idle(paths(&["src/idle.rs"])),
    );
}

/// A test file the report does list still has its holes found; only the
/// check leaves it out.
#[test]
fn listed_test_file_still_has_holes() {
    let coverage = report(&[("src/lib.rs", &[(1, 1)]), ("tests/cli.rs", &[(1, 0)])]);
    let changes = [
        added("src/lib.rs", &[(1, 1)]),
        added("tests/cli.rs", &[(1, 1)]),
    ];
    assert_eq!(
        find_holes(&changes, &coverage),
        Outcome::Measured {
            holes: vec![hole("tests/cli.rs", 1, 1)],
            unlisted: Vec::new(),
        },
    );
}

#[test]
fn no_change_passes() {
    assert_eq!(
        find_holes(&[], &report(&[])),
        Outcome::Measured {
            holes: Vec::new(),
            unlisted: Vec::new(),
        },
    );
}

#[test]
fn tests_and_fixtures_recognised_by_path() {
    for path in [
        "tests/cli.rs",
        "tests/fixtures/autofix/plain/src/lib.rs",
        "utils/tests/integration.rs",
        "tools/x/tests/cli.rs",
        "tests.rs",
        "src/rules/x/tests.rs",
        "ui/fixture.rs",
        "ui-toml/rule/fixture.rs",
    ] {
        assert!(holds_tests(path), "{path:?} holds tests");
    }
    for path in [
        "src/lib.rs",
        "src/tests_helper.rs",
        "src/rules/excessive_inline_tests.rs",
        "src/contests/a.rs",
        "src/testsuite/a.rs",
        "src/ui/widget.rs",
        "ui.rs",
        "ui-toml.rs",
        "tests",
        "src/tests",
        "",
    ] {
        assert!(!holds_tests(path), "{path:?} holds no tests");
    }
}

#[test]
fn hole_printed_as_line_or_run() {
    assert_eq!(hole("src/lib.rs", 7, 7).to_string(), "src/lib.rs:7");
    assert_eq!(hole("src/lib.rs", 7, 9).to_string(), "src/lib.rs:7-9");
}
