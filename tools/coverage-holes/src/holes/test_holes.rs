//! How the added lines that never ran group into holes, and how a hole
//! prints.

use super::test_fixtures::{hole, report};
use super::{Outcome, find_holes};
use crate::diff::test_fixtures::added;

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

#[test]
fn hole_printed_as_line_or_run() {
    assert_eq!(hole("src/lib.rs", 7, 7).to_string(), "src/lib.rs:7");
    assert_eq!(hole("src/lib.rs", 7, 9).to_string(), "src/lib.rs:7-9");
}
