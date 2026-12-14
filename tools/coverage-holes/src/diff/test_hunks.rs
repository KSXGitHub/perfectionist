//! The hunks of a diff, and the lines each one adds.

use super::parse_diff;
use super::test_fixtures::added;
use text_block_macros::text_block_fnl;

#[test]
fn hunk_counts_give_the_added_runs() {
    let diff = text_block_fnl! {
        "+++ b/src/lib.rs"
        "@@ -10,3 +10,5 @@"
        "-a"
        "-b"
        "-c"
        "+a"
        "+b"
        "+c"
        "+d"
        "+e"
        "@@ -20,0 +23,2 @@"
        "+f"
        "+g"
        "@@ -30,2 +33,0 @@"
        "-h"
        "-i"
    };
    assert_eq!(
        parse_diff(diff),
        Ok(vec![added("src/lib.rs", &[(10, 14), (23, 24)])]),
    );
}

/// A hunk header whose counts are both 0, which git does not write, has
/// no line to count off, so the line after it is read as a header.
#[test]
fn hunk_without_lines() {
    let diff = text_block_fnl! {
        "+++ b/src/lib.rs"
        "@@ -1,0 +1,0 @@"
        "+++ b/src/new.rs"
        "@@ -0,0 +1 @@"
        "+a"
    };
    assert_eq!(parse_diff(diff), Ok(vec![added("src/new.rs", &[(1, 1)])]));
}

/// A removed or added line is counted off its hunk, so one whose content
/// starts like a header is not read as a header.
#[test]
fn hunk_lines_that_look_like_headers() {
    let diff = text_block_fnl! {
        "--- a/src/lib.rs"
        "+++ b/src/lib.rs"
        "@@ -1,2 +1,3 @@"
        "--- a/fake.rs"
        "-@@ -9 +9 @@"
        "+++ b/fake.rs"
        "+@@ -1 +100,50 @@"
        "+--- a/fake.rs"
        "+++ b/next.rs"
        "@@ -5,0 +6 @@"
        "+++ /dev/null"
    };
    assert_eq!(
        parse_diff(diff),
        Ok(vec![
            added("src/lib.rs", &[(1, 3)]),
            added("next.rs", &[(6, 6)])
        ]),
    );
}

/// git marks a line without a final newline with a line that starts with
/// a backslash, after the removed and after the added lines.
#[test]
fn no_newline_markers_skipped() {
    let diff = text_block_fnl! {
        "+++ b/src/lib.rs"
        "@@ -3 +3 @@"
        "-old"
        r"\ No newline at end of file"
        "+new"
        r"\ No newline at end of file"
    };
    assert_eq!(parse_diff(diff), Ok(vec![added("src/lib.rs", &[(3, 3)])]));
}
