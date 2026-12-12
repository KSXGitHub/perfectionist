//! Parsing a report over the top level `/repository`, and reading it
//! back.

use super::{Coverage, ParseError};
use std::path::Path;

const TOPLEVEL: &str = "/repository";

pub(super) fn parse(report: &str) -> Result<Coverage, ParseError> {
    Coverage::parse(report, Path::new(TOPLEVEL))
}

/// Whether each of `lines` ran in `path`, as [`Coverage`] answers it.
pub(super) fn ran(coverage: &Coverage, path: &str, lines: &[u32]) -> Vec<Option<bool>> {
    let file = coverage.file(path).expect("the report lists the file");
    lines.iter().map(|&line| file.ran(line)).collect()
}
