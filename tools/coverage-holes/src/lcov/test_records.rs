//! The records a report holds: those read, those skipped and those
//! rejected.

use super::test_fixtures::{parse, ran};
use super::{ParseError, ParseErrorKind, parse_line_record};
use text_block_macros::text_block_fnl;

/// The records llvm-cov writes besides `SF:`, `DA:` and `end_of_record`.
#[test]
fn other_records_skipped() {
    let coverage = parse(text_block_fnl! {
        "TN:"
        "SF:/repository/src/lib.rs"
        "FN:3,_RNvCs_3lib4main"
        "FNDA:1,_RNvCs_3lib4main"
        "FNF:1"
        "FNH:1"
        "DA:3,1"
        "BRDA:3,0,0,1"
        "BRF:2"
        "BRH:1"
        "LF:1"
        "LH:1"
        "end_of_record"
    })
    .expect("the report parses");
    assert_eq!(ran(&coverage, "src/lib.rs", &[3]), [Some(true)]);
}

#[test]
fn empty_report_lists_nothing() {
    let coverage = parse("").expect("the report parses");
    assert!(coverage.file("src/lib.rs").is_none());
}

#[test]
fn carriage_returns_accepted() {
    let coverage = parse("SF:/repository/src/lib.rs\r\nDA:1,0\r\nend_of_record\r\n")
        .expect("the report parses");
    assert_eq!(ran(&coverage, "src/lib.rs", &[1]), [Some(false)]);
}

#[test]
fn line_record_outside_a_file_rejected() {
    let before_any = parse("DA:1,1\n").expect_err("a DA: before SF: is rejected");
    assert_eq!(
        before_any,
        ParseError {
            line: 1,
            kind: ParseErrorKind::LineOutsideFile,
        },
    );
    let after_end = parse(text_block_fnl! {
        "SF:/repository/src/lib.rs"
        "end_of_record"
        "DA:1,1"
    })
    .expect_err("a DA: after end_of_record is rejected");
    assert_eq!(
        after_end,
        ParseError {
            line: 3,
            kind: ParseErrorKind::LineOutsideFile,
        },
    );
}

#[test]
fn malformed_line_record_rejected_with_its_line() {
    let error = parse(text_block_fnl! {
        "SF:/repository/src/lib.rs"
        "DA:1,1"
        "DA:2"
    })
    .expect_err("a malformed DA: is rejected");
    assert_eq!(
        error,
        ParseError {
            line: 3,
            kind: ParseErrorKind::MalformedLine,
        },
    );
    assert_eq!(
        error.to_string(),
        "line 3 of the LCOV report: a `DA:` record that is not `DA:<line>,<count>[,<checksum>]`",
    );
}

#[test]
fn line_record_fields() {
    assert_eq!(parse_line_record("12,0"), Some((12, 0)));
    assert_eq!(parse_line_record("12,34"), Some((12, 34)));
    assert_eq!(parse_line_record("12,34,c2VjcmV0"), Some((12, 34)));
    assert_eq!(
        parse_line_record("1,18446744073709551615"),
        Some((1, u64::MAX)),
    );
    for malformed in [
        "",
        "12",
        "12,",
        ",3",
        "a,3",
        "12,-1",
        "12,3x",
        "12,3,",
        "12 ,3",
        "4294967296,1",
        "1,18446744073709551616",
    ] {
        assert_eq!(parse_line_record(malformed), None, "{malformed:?}");
    }
}
