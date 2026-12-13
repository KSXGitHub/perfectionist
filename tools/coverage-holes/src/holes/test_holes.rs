//! How the added lines that never ran group into holes, which regions and
//! conditions a change adds, and how a hole prints.

use super::test_fixtures::{condition, hole, region, report};
use super::{Outcome, find_holes};
use crate::diff::test_fixtures::added;
use crate::report::Never;
use crate::report::test_fixtures::{file, parse};
use serde_json::json;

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

/// A region is the change's when it starts on a line the change adds, and
/// a condition is the change's when any line it covers is added. A file's
/// holes come in order of where they start.
#[test]
fn regions_and_conditions_on_added_lines_are_holes() {
    let coverage = parse(vec![file(
        "src/lib.rs",
        json!([
            [2, 1, 3, true, true, false],
            [2, 6, 0, true, true, false],
            [2, 9, 3, true, false, false],
            [2, 12, 3, true, true, false],
            [3, 2, 0, false, false, false],
            [4, 1, 3, true, true, false],
            [4, 6, 0, true, true, false],
            [4, 9, 0, false, false, false],
            [5, 1, 0, true, true, false],
            [5, 9, 0, false, false, false],
            [7, 1, 3, true, true, false],
            [8, 9, 0, false, false, false],
        ]),
        json!([
            [7, 4, 8, 8, 3, 0, 0, 0, 4],
            [4, 2, 4, 5, 2, 0, 0, 0, 4],
            [3, 3, 3, 8, 0, 3, 0, 0, 4],
            [2, 2, 2, 5, 2, 0, 0, 0, 4],
        ]),
    )])
    .expect("the report parses");
    let changes = [added("src/lib.rs", &[(2, 3), (5, 5), (8, 8)])];
    assert_eq!(
        find_holes(&changes, &coverage),
        Outcome::Measured {
            holes: vec![
                condition("src/lib.rs", 2, 2, Never::False),
                region("src/lib.rs", 2, 6),
                condition("src/lib.rs", 3, 3, Never::True),
                hole("src/lib.rs", 5, 5),
                condition("src/lib.rs", 7, 4, Never::False),
            ],
            unlisted: Vec::new(),
        },
    );
}

#[test]
fn hole_printed_with_what_never_happened() {
    assert_eq!(
        hole("src/lib.rs", 7, 7).to_string(),
        "src/lib.rs:7: a line that never ran",
    );
    assert_eq!(
        hole("src/lib.rs", 7, 9).to_string(),
        "src/lib.rs:7-9: lines that never ran",
    );
    assert_eq!(
        region("src/lib.rs", 7, 12).to_string(),
        "src/lib.rs:7:12: a region that never ran",
    );
    assert_eq!(
        condition("src/lib.rs", 7, 12, Never::True).to_string(),
        "src/lib.rs:7:12: a condition that was never true",
    );
    assert_eq!(
        condition("src/lib.rs", 7, 12, Never::False).to_string(),
        "src/lib.rs:7:12: a condition that was never false",
    );
    assert_eq!(
        condition("src/lib.rs", 7, 12, Never::Evaluated).to_string(),
        "src/lib.rs:7:12: a condition that was never evaluated",
    );
}
