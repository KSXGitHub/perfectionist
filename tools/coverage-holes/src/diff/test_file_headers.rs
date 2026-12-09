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
    let diff = text_block_fnl! {
        "diff --git a/src/empty.rs b/src/empty.rs"
        "new file mode 100644"
        "index 0000000..e69de29"
        "diff --git a/src/gone.rs b/src/gone.rs"
        "deleted file mode 100644"
        "index 3dd43dd..0000000"
        "--- a/src/gone.rs"
        "+++ /dev/null"
        "@@ -1 +0,0 @@"
        "-fn gone() {}"
        "diff --git a/src/new.rs b/src/new.rs"
        "new file mode 100644"
        "index 0000000..b5c0f9a"
        "--- /dev/null"
        "+++ b/src/new.rs"
        "@@ -0,0 +1 @@"
        "+fn new() {}"
        "diff --git a/src/plain.rs b/src/plain.rs"
        "old mode 100644"
        "new mode 100755"
        "index a223f91..765272e"
        "--- a/src/plain.rs"
        "+++ b/src/plain.rs"
        "@@ -2 +2 @@ fn a() {}"
        "-fn b() {}"
        "+fn b2() {}"
        "@@ -3,0 +4 @@ fn c() {}"
        "+fn d() {}"
        r#"diff --git "a/src/q\"uote.rs" "b/src/q\"uote.rs""#
        "index 636170e..b1fb5a2 100644"
        r#"--- "a/src/q\"uote.rs""#
        r#"+++ "b/src/q\"uote.rs""#
        "@@ -1,0 +2 @@ fn z() {}"
        "+fn z2() {}"
        "diff --git a/src/moved.rs b/src/renamed.rs"
        "similarity index 66%"
        "rename from src/moved.rs"
        "rename to src/renamed.rs"
        "index 63a867a..1d78674 100644"
        "--- a/src/moved.rs"
        "+++ b/src/renamed.rs"
        "@@ -2,0 +3 @@ fn n() {}"
        "+fn o() {}"
        r#"diff --git "a/src/sp ace\"q.rs" "b/src/sp ace\"q.rs""#
        "new file mode 100644"
        "index 0000000..dc92da0"
        "--- /dev/null"
        "+++ \"b/src/sp ace\\\"q.rs\"\t"
        "@@ -0,0 +1 @@"
        "+fn s() {}"
        r#"diff --git "a/src/tab\tname.rs" "b/src/tab\tname.rs""#
        "new file mode 100644"
        "index 0000000..2616cb0"
        "--- /dev/null"
        r#"+++ "b/src/tab\tname.rs""#
        "@@ -0,0 +1 @@"
        "+fn t() {}"
        "diff --git a/src/with space.rs b/src/with space.rs"
        "index dc615e9..d891af8 100644"
        "--- a/src/with space.rs\t"
        "+++ b/src/with space.rs\t"
        "@@ -1,0 +2 @@ fn x() {}"
        "+fn x2() {}"
        r#"diff --git "a/src/\303\274n\303\257.rs" "b/src/\303\274n\303\257.rs""#
        "index 515b743..08dfcbe 100644"
        r#"--- "a/src/\303\274n\303\257.rs""#
        r#"+++ "b/src/\303\274n\303\257.rs""#
        "@@ -1 +1 @@"
        "-fn y() {}"
        "+fn y2() {}"
    };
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
