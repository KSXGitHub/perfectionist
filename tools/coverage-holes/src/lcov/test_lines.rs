//! Whether a line ran, and whether any line of a file ran.

use super::test_fixtures::{parse, ran};
use text_block_macros::text_block_fnl;

/// A line listed more than once, as when a file is listed in more than
/// one record, ran when any of its counts is above zero.
#[test]
fn line_ran_when_any_record_counts_it() {
    let coverage = parse(text_block_fnl! {
        "SF:/repository/src/lib.rs"
        "DA:1,0"
        "DA:2,0"
        "DA:4,2"
        "end_of_record"
        "SF:/repository/src/lib.rs"
        "DA:1,0"
        "DA:2,5"
        "DA:3,0"
        "DA:4,0"
        "end_of_record"
    })
    .expect("the report parses");
    assert_eq!(
        ran(&coverage, "src/lib.rs", &[1, 2, 3, 4]),
        [Some(false), Some(true), Some(false), Some(true)],
    );
}

#[test]
fn any_ran_reports_whether_some_line_ran() {
    let coverage = parse(text_block_fnl! {
        "SF:/repository/src/idle.rs"
        "DA:1,0"
        "DA:2,0"
        "end_of_record"
        "SF:/repository/src/busy.rs"
        "DA:1,0"
        "DA:2,1"
        "end_of_record"
        "SF:/repository/src/empty.rs"
        "end_of_record"
    })
    .expect("the report parses");
    let any_ran = |path| coverage.file(path).expect("listed").any_ran();
    assert!(!any_ran("src/idle.rs"));
    assert!(any_ran("src/busy.rs"));
    assert!(!any_ran("src/empty.rs"));
}
