//! The lines an [`AddedLines`] gives, run by run.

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
