//! The check that the report measured the change.

use super::test_fixtures::{hole, paths, report};
use super::{Outcome, find_holes};
use crate::diff::test_fixtures::added;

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
