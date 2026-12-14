//! The export as llvm-cov writes it: the keys read, those skipped and the
//! shapes rejected.

use super::test_fixtures::{file, line_segments, parse, parse_text, ran};
use super::{Condition, Never, ParseError, Position};
use serde_json::json;

/// An excerpt of a real export, from a run of the UI tests with branch
/// coverage over `src/rules/trivial_else_branch.rs`. llvm-cov's text
/// report for the same run counts these lines, marks a `^0` at 191:29,
/// and prints `[True: 19, False: 0]` for the branch at 194:31 and
/// `[True: 18, False: 0]` for the one at 261:9.
#[test]
fn real_export_read_as_llvm_cov_reads_it() {
    let coverage = parse_text(include_str!(
        "../../tests/fixtures/trivial_else_branch.json"
    ))
    .expect("the export parses");
    let path = "src/rules/trivial_else_branch.rs";
    assert_eq!(
        ran(&coverage, path, &[189, 191, 192, 193, 194, 198, 199, 200]),
        [
            Some(true),
            Some(true),
            Some(true),
            None,
            Some(true),
            None,
            Some(true),
            Some(true),
        ],
    );
    assert_eq!(
        ran(&coverage, path, &[260, 261, 262, 263, 264, 265, 266]),
        [
            Some(true),
            Some(true),
            Some(false),
            None,
            Some(true),
            Some(true),
            None,
        ],
    );
    let file = coverage.file(path).expect("listed");
    assert_eq!(
        file.unrun_regions(),
        [Position {
            line: 191,
            column: 29
        }],
    );
    assert_eq!(
        file.conditions(),
        [
            Condition {
                start: Position {
                    line: 194,
                    column: 31
                },
                last_line: 194,
                never: Never::False,
            },
            Condition {
                start: Position {
                    line: 261,
                    column: 9
                },
                last_line: 261,
                never: Never::False,
            },
        ],
    );
}

/// The keys llvm-cov writes that the tool does not read.
#[test]
fn other_keys_skipped() {
    let coverage = parse_text(
        &json!({
            "type": "llvm.coverage.json.export",
            "version": "3.1.0",
            "data": [{
                "files": [{
                    "filename": "/repository/src/lib.rs",
                    "segments": [[1, 1, 2, true, true, false], [1, 9, 0, false, false, false]],
                    "branches": [],
                    "mcdc_records": [],
                    "expansions": [],
                    "summary": { "lines": { "count": 1, "covered": 1 } },
                }],
                "functions": [],
                "totals": {},
            }],
        })
        .to_string(),
    )
    .expect("the export parses");
    assert_eq!(ran(&coverage, "src/lib.rs", &[1]), [Some(true)]);
}

#[test]
fn export_without_data_lists_nothing() {
    let coverage = parse_text(r#"{"data": []}"#).expect("the export parses");
    assert!(coverage.file("src/lib.rs").is_none());
}

/// Text that is not JSON, an export written with `--summary-only`, which
/// has no segments, and a segment short of a field.
#[test]
fn malformed_export_rejected() {
    for (report, expected) in [
        (
            "SF:/repository/src/lib.rs",
            "expected value at line 1 column 1",
        ),
        (
            r#"{"data": [{"files": [{"filename": "/repository/src/lib.rs", "summary": {}}]}]}"#,
            "missing field `segments`",
        ),
        (
            r#"{"data": [{"files": [{"filename": "/repository/src/lib.rs", "segments": [[1, 1, 2, true, true]], "branches": []}]}]}"#,
            "invalid length 5",
        ),
    ] {
        let error = parse_text(report).expect_err("the export is rejected");
        assert!(matches!(error, ParseError::Json(_)), "{error:?}");
        assert!(
            error.to_string().contains(expected),
            "expected {expected:?}, got {error}",
        );
    }
}

#[test]
fn repeated_file_rejected() {
    let error = parse(vec![
        file("src/lib.rs", line_segments(&[(1, 1)]), json!([])),
        file("src/lib.rs", line_segments(&[(1, 0)]), json!([])),
    ])
    .expect_err("a file listed twice is rejected");
    assert_eq!(
        error.to_string(),
        "the report lists the source file /repository/src/lib.rs more than once",
    );
}
