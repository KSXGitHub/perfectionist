//! The regions that never ran on a line that did, which llvm-cov's text
//! report marks `^0`.

use super::Position;
use super::test_fixtures::{file, parse, ran};
use serde_json::json;

/// The right side of a `||` whose left side was always true never ran,
/// on a line that did.
#[test]
fn region_never_run_on_a_line_that_ran() {
    let coverage = parse(vec![file(
        "src/lib.rs",
        json!([
            [3, 8, 4, true, true, false],
            [3, 14, 0, true, true, false],
            [3, 18, 4, true, false, false],
            [3, 20, 4, true, true, false],
            [4, 6, 0, false, false, false],
        ]),
        json!([]),
    )])
    .expect("the export parses");
    let file = coverage.file("src/lib.rs").expect("listed");
    assert_eq!(
        file.unrun_regions(),
        [Position {
            line: 3,
            column: 14
        }],
    );
}

/// The last region to start on a line goes on past it, and llvm-cov marks
/// it on none of its lines. Its next line counts as never run instead.
#[test]
fn region_going_past_its_line_unmarked() {
    let coverage = parse(vec![file(
        "src/lib.rs",
        json!([
            [5, 1, 2, true, true, false],
            [5, 20, 0, true, true, false],
            [6, 9, 0, false, false, false],
        ]),
        json!([]),
    )])
    .expect("the export parses");
    let file = coverage.file("src/lib.rs").expect("listed");
    assert_eq!(file.unrun_regions(), []);
    assert_eq!(
        ran(&coverage, "src/lib.rs", &[5, 6]),
        [Some(true), Some(false)],
    );
}

/// On a line that never ran, the line is the hole, and no region on it is
/// marked.
#[test]
fn region_on_a_line_never_run_unmarked() {
    let coverage = parse(vec![file(
        "src/lib.rs",
        json!([
            [2, 1, 0, true, true, false],
            [2, 5, 0, true, true, false],
            [2, 9, 0, false, false, false],
        ]),
        json!([]),
    )])
    .expect("the export parses");
    let file = coverage.file("src/lib.rs").expect("listed");
    assert_eq!(file.unrun_regions(), []);
    assert_eq!(ran(&coverage, "src/lib.rs", &[2]), [Some(false)]);
}

/// A region that ran fewer times than its line still ran, a skipped region
/// holds no code, and a segment where the code returns to the region
/// around it starts no region.
#[test]
fn region_that_ran_or_was_skipped_unmarked() {
    let coverage = parse(vec![file(
        "src/lib.rs",
        json!([
            [2, 1, 3, true, true, false],
            [2, 5, 1, true, true, false],
            [2, 9, 0, false, true, false],
            [2, 12, 0, true, false, false],
            [2, 14, 0, false, false, false],
        ]),
        json!([]),
    )])
    .expect("the export parses");
    let file = coverage.file("src/lib.rs").expect("listed");
    assert_eq!(file.unrun_regions(), []);
}
