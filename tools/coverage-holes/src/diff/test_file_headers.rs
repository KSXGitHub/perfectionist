//! Which files a diff adds lines to, read from its file headers in
//! each form git writes them.

use super::parse_diff;
use super::test_fixtures::added;
use text_block_macros::text_block_fnl;

/// The output of `git diff -U0 --src-prefix=a/ --dst-prefix=b/` for a
/// change that adds an empty file, deletes a file, adds a file, edits a
/// file whose mode also changed, renames a file and edits it, and adds or
/// edits files whose paths git quotes or follows with a tab.
#[test]
fn git_output_with_every_kind_of_file_header() {
    let diff = include_str!("../../tests/fixtures/every_kind_of_file_header.diff");
    assert_eq!(
        parse_diff(diff),
        Ok(vec![
            added("src/new.rs", &[(1, 1)]),
            added("src/plain.rs", &[(2, 2), (4, 4)]),
            added(r#"src/q"uote.rs"#, &[(2, 2)]),
            added("src/renamed.rs", &[(3, 3)]),
            added(r#"src/sp ace"q.rs"#, &[(1, 1)]),
            added("src/tab\tname.rs", &[(1, 1)]),
            added("src/with space.rs", &[(2, 2)]),
            added("src/ünï.rs", &[(1, 1)]),
        ]),
    );
}

/// git follows a path that holds a space with a tab, whether or not it
/// quotes the path.
#[test]
fn path_followed_by_a_tab() {
    let diff = text_block_fnl! {
        "+++ b/src/with space.rs\t"
        "@@ -1,0 +2 @@"
        "+fn x2() {}"
        "+++ \"b/src/sp ace\\\"q.rs\"\t"
        "@@ -0,0 +1 @@"
        "+fn s() {}"
    };
    assert_eq!(
        parse_diff(diff),
        Ok(vec![
            added("src/with space.rs", &[(2, 2)]),
            added(r#"src/sp ace"q.rs"#, &[(1, 1)]),
        ]),
    );
}

/// With `core.quotePath` off, git prints a path outside ASCII as it is.
#[test]
fn unquoted_path_outside_ascii() {
    let diff = text_block_fnl! {
        "--- a/src/ünï.rs"
        "+++ b/src/ünï.rs"
        "@@ -1 +1,2 @@"
        "-fn y() {}"
        "+fn y2() {}"
        "+fn y3() {}"
    };
    assert_eq!(parse_diff(diff), Ok(vec![added("src/ünï.rs", &[(1, 2)])]));
}

#[test]
fn file_with_only_removed_lines_left_out() {
    let diff = text_block_fnl! {
        "+++ b/src/lib.rs"
        "@@ -3,2 +2,0 @@"
        "-a"
        "-b"
        "+++ b/src/main.rs"
        "@@ -1 +1 @@"
        "-a"
        "+b"
    };
    assert_eq!(parse_diff(diff), Ok(vec![added("src/main.rs", &[(1, 1)])]));
}

#[test]
fn empty_diff_adds_nothing() {
    assert_eq!(parse_diff(""), Ok(Vec::new()));
}
