//! The part of an LCOV report this tool reads.
//!
//! `SF:<path>` opens a source file, `DA:<line>,<count>` under it gives how
//! often a line ran, optionally followed by `,<checksum>`, and
//! `end_of_record` closes the file. Every other record is skipped.

use super::take::take_number;
use derive_more::Display;
use std::collections::HashMap;
use std::path::Path;

#[cfg(test)]
mod test_fixtures;
#[cfg(test)]
mod test_lines;
#[cfg(test)]
mod test_paths;
#[cfg(test)]
mod test_records;

/// The source files an LCOV report lists, each by its path relative to
/// the repository's top level, or by its absolute path when it lies
/// outside the repository.
#[derive(Debug, Default)]
pub(crate) struct Coverage {
    files: HashMap<String, FileCoverage>,
}

/// The lines the report lists for one source file, each with whether it
/// ran.
#[derive(Debug, Default)]
pub(crate) struct FileCoverage {
    lines: HashMap<u32, bool>,
}

#[derive(Debug, Display, PartialEq, Eq)]
#[display("line {line} of the LCOV report: {kind}")]
pub(crate) struct ParseError {
    line: usize,
    kind: ParseErrorKind,
}

#[derive(Debug, Display, PartialEq, Eq)]
pub(crate) enum ParseErrorKind {
    #[display("a `DA:` record outside a source file's `SF:` record")]
    LineOutsideFile,
    #[display("a `DA:` record that is not `DA:<line>,<count>[,<checksum>]`")]
    MalformedLine,
}

impl Coverage {
    /// Parses `report`, naming each source file relative to `toplevel`.
    pub(crate) fn parse(report: &str, toplevel: &Path) -> Result<Self, ParseError> {
        let mut coverage = Coverage::default();
        let mut current = None;
        for (index, record) in report.lines().enumerate() {
            let error = |kind| ParseError {
                line: index + 1,
                kind,
            };
            if let Some(path) = record.strip_prefix("SF:") {
                let path = relative_path(path, toplevel);
                coverage.files.entry(path.clone()).or_default();
                current = Some(path);
            } else if let Some(fields) = record.strip_prefix("DA:") {
                let path = current
                    .as_ref()
                    .ok_or(ParseErrorKind::LineOutsideFile)
                    .map_err(error)?;
                let (line, count) = parse_line_record(fields)
                    .ok_or(ParseErrorKind::MalformedLine)
                    .map_err(error)?;
                let ran = coverage
                    .files
                    .entry(path.clone())
                    .or_default()
                    .lines
                    .entry(line)
                    .or_default();
                *ran |= count > 0;
            } else if record == "end_of_record" {
                current = None;
            }
        }
        Ok(coverage)
    }

    /// The lines the report lists for `path`, or `None` when the report
    /// does not list the file.
    pub(crate) fn file(&self, path: &str) -> Option<&FileCoverage> {
        self.files.get(path)
    }
}

impl FileCoverage {
    /// Whether `line` ran, or `None` when the report does not list it.
    pub(crate) fn ran(&self, line: u32) -> Option<bool> {
        self.lines.get(&line).copied()
    }

    /// Whether any line of the file ran.
    pub(crate) fn any_ran(&self) -> bool {
        self.lines.values().any(|&ran| ran)
    }
}

/// `path` relative to `toplevel`, or `path` itself when it lies outside.
fn relative_path(path: &str, toplevel: &Path) -> String {
    Path::new(path)
        .strip_prefix(toplevel)
        .ok()
        .and_then(Path::to_str)
        .unwrap_or(path)
        .to_owned()
}

/// Parses the fields after `DA:` into the line and how often it ran.
fn parse_line_record(fields: &str) -> Option<(u32, u64)> {
    let (line, rest) = take_number(fields)?;
    let rest = rest.strip_prefix(',')?;
    let (count, rest) = take_number(rest)?;
    let checksum_ok = rest.is_empty()
        || rest
            .strip_prefix(',')
            .is_some_and(|checksum| !checksum.is_empty());
    checksum_ok.then_some((line, count))
}
