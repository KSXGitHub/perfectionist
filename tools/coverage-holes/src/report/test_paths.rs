//! The paths a report names its source files by.

use super::test_fixtures::{file, line_segments, parse, ran};
use serde_json::json;

#[test]
fn source_files_named_relative_to_toplevel() {
    let coverage = parse(vec![
        file("src/lib.rs", line_segments(&[(1, 3), (2, 0)]), json!([])),
        file("tools/x/src/main.rs", line_segments(&[(7, 1)]), json!([])),
    ])
    .expect("the export parses");
    assert_eq!(
        ran(&coverage, "src/lib.rs", &[1, 2, 3]),
        [Some(true), Some(false), None],
    );
    assert_eq!(ran(&coverage, "tools/x/src/main.rs", &[7]), [Some(true)]);
    assert!(coverage.file("/repository/src/lib.rs").is_none());
}

/// A file outside the repository, such as a dependency's source, keeps its
/// absolute path, and a sibling directory whose name starts with the top
/// level's name is outside it.
#[test]
fn file_outside_toplevel_keeps_absolute_path() {
    let coverage = parse(vec![
        file(
            "/home/user/.cargo/registry/src/dep/lib.rs",
            line_segments(&[(1, 1)]),
            json!([]),
        ),
        file(
            "/repository-other/src/lib.rs",
            line_segments(&[(1, 1)]),
            json!([]),
        ),
    ])
    .expect("the export parses");
    assert!(
        coverage
            .file("/home/user/.cargo/registry/src/dep/lib.rs")
            .is_some(),
    );
    assert!(coverage.file("/repository-other/src/lib.rs").is_some());
    assert!(coverage.file("-other/src/lib.rs").is_none());
    assert!(coverage.file("src/lib.rs").is_none());
}
