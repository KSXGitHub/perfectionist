//! The lines an [`AddedLines`] gives, run by run, and whether it adds any
//! of a range.

use super::AddedLines;
use super::test_fixtures::added;
use pipe_trait::Pipe;

#[test]
fn whole_file_runs_every_line() {
    let file = AddedLines::whole_file("src/lib.rs".to_owned(), 3);
    assert_eq!(file, added("src/lib.rs", &[(1, 3)]));
    assert_eq!(file.lines().collect::<Vec<_>>(), [1, 2, 3]);
    let empty = AddedLines::whole_file("src/empty.rs".to_owned(), 0);
    assert!(empty.runs.is_empty());
    assert_eq!(empty.lines().count(), 0);
}

#[test]
fn lines_follow_the_runs_in_order() {
    let file = added("src/lib.rs", &[(2, 3), (7, 7), (9, 10)]);
    assert_eq!(file.lines().collect::<Vec<_>>(), [2, 3, 7, 9, 10]);
    assert_eq!(added("src/lib.rs", &[]).lines().pipe(Iterator::count), 0);
}

/// A range overlaps a run when the two share a line, at either end or
/// inside, and overlaps none when it falls between two runs.
#[test]
fn adds_any_when_a_run_shares_a_line() {
    let file = added("src/lib.rs", &[(3, 5), (9, 9)]);
    for lines in [1..=3, 5..=7, 4..=4, 2..=10, 9..=9] {
        assert!(file.adds_any(lines.clone()), "{lines:?}");
    }
    for lines in [1..=2, 6..=8, 10..=12] {
        assert!(!file.adds_any(lines.clone()), "{lines:?}");
    }
    assert!(!added("src/lib.rs", &[]).adds_any(1..=10));
}
