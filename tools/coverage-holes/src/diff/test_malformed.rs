//! The diffs the parser rejects, and the line each error names.

use super::{ParseError, ParseErrorKind, parse_diff};
use text_block_macros::text_block_fnl;

fn error(line: usize, kind: ParseErrorKind) -> ParseError {
    ParseError { line, kind }
}

#[test]
fn hunk_outside_file_rejected() {
    assert_eq!(
        parse_diff("@@ -1 +1 @@\n-a\n+b\n"),
        Err(error(1, ParseErrorKind::HunkOutsideFile)),
    );
    assert_eq!(
        parse_diff("@@ -1 +0,0 @@\n-a\n"),
        Err(error(1, ParseErrorKind::HunkOutsideFile)),
    );
    assert_eq!(
        parse_diff("+++ /dev/null\n@@ -0,0 +1 @@\n+a\n"),
        Err(error(2, ParseErrorKind::HunkOutsideFile)),
    );
}

#[test]
fn malformed_file_header_rejected() {
    for header in [
        "+++ c/src/lib.rs",
        "+++ src/lib.rs",
        r#"+++ "b/src/lib.rs"#,
        r#"+++ "b/src/lib.rs" more"#,
        r#"+++ "b/src/\qlib.rs""#,
        r#"+++ "src/lib.rs""#,
        "+++ ",
    ] {
        assert_eq!(
            parse_diff(&format!("{header}\n")),
            Err(error(1, ParseErrorKind::MalformedFileHeader)),
            "{header:?}",
        );
    }
}

#[test]
fn malformed_hunk_header_rejected() {
    for header in [
        "@@ -1 +1",
        "@@ -1 +1 @",
        "@@ -a +1 @@",
        "@@ -1 +b @@",
        "@@ -1, +1 @@",
        "@@ -1 +1,x @@",
        "@@ +1 -1 @@",
        "@@ -1  +1 @@",
        "@@ -1 +4294967295,2 @@",
        "@@ -1 +4294967296 @@",
    ] {
        assert_eq!(
            parse_diff(&format!("+++ b/src/lib.rs\n{header}\n")),
            Err(error(2, ParseErrorKind::MalformedHunkHeader)),
            "{header:?}",
        );
    }
}

#[test]
fn line_beyond_the_hunk_counts_rejected() {
    for diff in [
        "+++ b/src/lib.rs\n@@ -1 +1,2 @@\n-a\n-b\n",
        "+++ b/src/lib.rs\n@@ -1,2 +1 @@\n+a\n+b\n",
    ] {
        assert_eq!(
            parse_diff(diff),
            Err(error(4, ParseErrorKind::MalformedHunkLine)),
            "{diff:?}",
        );
    }
}

/// A context line is rejected with any other line that is neither removed
/// nor added, since a diff run with `-U0` holds none.
#[test]
fn line_neither_removed_nor_added_rejected() {
    for line in ["x", "", " a"] {
        let diff = format!("+++ b/src/lib.rs\n@@ -1 +1 @@\n{line}\n");
        assert_eq!(
            parse_diff(&diff),
            Err(error(3, ParseErrorKind::MalformedHunkLine)),
            "{line:?}",
        );
    }
}

#[test]
fn truncated_hunk_rejected_at_its_header() {
    let diff = text_block_fnl! {
        "+++ b/src/lib.rs"
        "@@ -1 +1 @@"
        "-a"
        "+b"
        "@@ -5,2 +5,2 @@"
        "-c"
    };
    assert_eq!(
        parse_diff(diff),
        Err(error(5, ParseErrorKind::TruncatedHunk)),
    );
}

#[test]
fn parse_error_names_its_line() {
    assert_eq!(
        error(7, ParseErrorKind::TruncatedHunk).to_string(),
        "line 7 of the diff: the diff ends inside the hunk that starts on this line",
    );
}
