//! Whether a line ran, and whether any line of a file ran.

use super::test_fixtures::{file, line_segments, parse, ran};
use serde_json::json;

/// A region that spans lines counts each of them, up to the line where
/// the code leaves it. A line past the last segment holds no code.
#[test]
fn region_spanning_lines_counts_each_line() {
    let coverage = parse(vec![file(
        "src/lib.rs",
        json!([[1, 1, 3, true, true, false], [4, 2, 0, false, false, false]]),
        json!([]),
    )])
    .expect("the export parses");
    assert_eq!(
        ran(&coverage, "src/lib.rs", &[1, 2, 3, 4, 5]),
        [Some(true), Some(true), Some(true), Some(true), None],
    );
}

/// A line's count is the highest among the regions that start on it and
/// the region that reaches it from an earlier line, so a line ran when
/// any of them did.
#[test]
fn line_counts_its_highest_region() {
    let coverage = parse(vec![file(
        "src/lib.rs",
        json!([
            [1, 1, 0, true, true, false],
            [2, 5, 4, true, true, false],
            [2, 9, 6, true, true, false],
            [3, 1, 0, true, true, false],
            [3, 4, 0, false, false, false],
        ]),
        json!([]),
    )])
    .expect("the export parses");
    assert_eq!(
        ran(&coverage, "src/lib.rs", &[1, 2, 3]),
        [Some(false), Some(true), Some(true)],
    );
}

/// A skipped region holds no code, as llvm-cov reads it, even on a line a
/// region with a count reaches from an earlier line. A region with a count
/// that starts after it on its line does hold code.
#[test]
fn skipped_region_holds_no_code() {
    let coverage = parse(vec![file(
        "src/lib.rs",
        json!([
            [1, 1, 0, false, true, false],
            [3, 1, 0, false, false, false],
            [5, 1, 0, false, true, false],
            [5, 4, 2, true, true, false],
            [5, 8, 0, false, false, false],
            [7, 1, 3, true, true, false],
            [8, 1, 0, false, true, false],
            [8, 9, 0, false, false, false],
        ]),
        json!([]),
    )])
    .expect("the export parses");
    assert_eq!(
        ran(&coverage, "src/lib.rs", &[1, 2, 3, 4, 5, 7, 8]),
        [None, None, None, None, Some(true), Some(true), None],
    );
}

/// A gap region gives its line no count of its own, as llvm-cov reads it.
#[test]
fn gap_region_counts_nothing() {
    let coverage = parse(vec![file(
        "src/lib.rs",
        json!([
            [1, 1, 0, true, true, false],
            [2, 5, 9, true, true, true],
            [2, 9, 0, false, false, false],
        ]),
        json!([]),
    )])
    .expect("the export parses");
    assert_eq!(ran(&coverage, "src/lib.rs", &[2]), [Some(false)]);
}

#[test]
fn any_ran_reports_whether_some_line_ran() {
    let coverage = parse(vec![
        file("src/idle.rs", line_segments(&[(1, 0), (2, 0)]), json!([])),
        file("src/busy.rs", line_segments(&[(1, 0), (2, 1)]), json!([])),
        file("src/empty.rs", json!([]), json!([])),
    ])
    .expect("the export parses");
    let any_ran = |path| coverage.file(path).expect("listed").any_ran();
    assert!(!any_ran("src/idle.rs"));
    assert!(any_ran("src/busy.rs"));
    assert!(!any_ran("src/empty.rs"));
}
