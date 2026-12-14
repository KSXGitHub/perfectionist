//! Writing an export over the top level `/repository`, parsing it, and
//! reading it back.

use super::{Coverage, ParseError};
use serde_json::{Value, json};
use std::path::Path;

const TOPLEVEL: &str = "/repository";

/// A source file of an export, with its segments and its branches written
/// as the export writes them. A relative `path` is written under the top
/// level.
pub(crate) fn file(path: &str, segments: Value, branches: Value) -> Value {
    let filename = if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("{TOPLEVEL}/{path}")
    };
    json!({ "filename": filename, "segments": segments, "branches": branches })
}

/// Segments that give each line the count beside it. Each line's region
/// ends on that line, so no count reaches another line.
pub(crate) fn line_segments(counts: &[(u32, u64)]) -> Value {
    counts
        .iter()
        .flat_map(|&(line, count)| {
            [
                json!([line, 1, count, true, true, false]),
                json!([line, 2, 0, false, false, false]),
            ]
        })
        .collect()
}

/// Parses an export that lists `files`.
pub(crate) fn parse(files: Vec<Value>) -> Result<Coverage, ParseError> {
    parse_text(&json!({ "data": [{ "files": files }] }).to_string())
}

pub(super) fn parse_text(report: &str) -> Result<Coverage, ParseError> {
    Coverage::parse(report, Path::new(TOPLEVEL))
}

/// Whether each of `lines` ran in `path`, as [`Coverage`] answers it.
pub(super) fn ran(coverage: &Coverage, path: &str, lines: &[u32]) -> Vec<Option<bool>> {
    let file = coverage.file(path).expect("the report lists the file");
    lines.iter().map(|&line| file.ran(line)).collect()
}
