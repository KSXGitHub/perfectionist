use super::{AddedLines, ParseError, ParseErrorKind, parse_diff, take_quoted};
use pipe_trait::Pipe;
use text_block_macros::text_block_fnl;

/// The lines a change adds to `path`, as `(first, last)` runs.
fn added(path: &str, runs: &[(u32, u32)]) -> AddedLines {
    AddedLines {
        path: path.to_owned(),
        runs: runs.iter().map(|&(first, last)| first..=last).collect(),
    }
}

fn error(line: usize, kind: ParseErrorKind) -> ParseError {
    ParseError { line, kind }
}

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

#[test]
fn quoted_path_escapes() {
    let take = |input| take_quoted(input).map(|(path, rest)| (path.into_bytes(), rest));
    assert_eq!(
        take(r#""a\a\b\t\n\v\f\r\"\\z" rest"#),
        Some((b"a\x07\x08\t\n\x0b\x0c\r\"\\z".to_vec(), " rest")),
    );
    assert_eq!(
        take(r#""\303\274\001\177""#),
        Some(("ü\x01\x7f".as_bytes().to_vec(), "")),
    );
    assert_eq!(take(r#""""#), Some((Vec::new(), "")));
    assert_eq!(take(r#""ünï""#), Some(("ünï".as_bytes().to_vec(), "")));
    for malformed in [
        r#"no quote"#,
        r#""unterminated"#,
        r#""\q""#,
        r#""\400""#,
        r#""\12""#,
        r#""\18a""#,
        r#""\+12""#,
        r#""\"#,
    ] {
        assert_eq!(take(malformed), None, "{malformed:?}");
    }
}

/// A byte that is not UTF-8 on its own, such as half of a character,
/// becomes U+FFFD rather than failing the parse.
#[test]
fn quoted_path_outside_utf8_replaced() {
    assert_eq!(
        take_quoted(r#""a\303""#).map(|(path, rest)| (path, rest.to_owned())),
        Some(("a�".to_owned(), String::new())),
    );
}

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
