//! The holes a change adds, and the check that the report measured the
//! change before any hole is read.

use super::diff::AddedLines;
use super::lcov::{Coverage, FileCoverage};
use std::fmt;

#[cfg(test)]
mod tests;

/// A run of consecutive lines the change adds and the report records as
/// never run. It prints as `<path>:<line>` for a run of one line, and as
/// `<path>:<first>-<last>` otherwise.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Hole {
    path: String,
    first: u32,
    last: u32,
}

impl fmt::Display for Hole {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Hole { path, first, last } = self;
        if first == last {
            write!(formatter, "{path}:{first}")
        } else {
            write!(formatter, "{path}:{first}-{last}")
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The report measured the change.
    Measured {
        holes: Vec<Hole>,
        /// The files the change adds lines to that the report does not
        /// list, with the tests and fixtures left out.
        unlisted: Vec<String>,
    },
    /// The report lists these files the change adds lines to without any
    /// line of them run.
    Idle(Vec<String>),
    /// The report lists none of the files the change adds lines to, with
    /// the tests and fixtures left out, and these are those files.
    NoneListed(Vec<String>),
}

/// Finds the holes `changes` add, and checks that `coverage` measured
/// them.
///
/// The check leaves out tests and fixtures, which no report lists. It
/// fails when the report lists a file the change adds lines to without any
/// line of it run, or lists none of those files, since either way every
/// line of them would read as a hole.
pub(crate) fn find_holes(changes: &[AddedLines], coverage: &Coverage) -> Outcome {
    let mut holes = Vec::new();
    let mut unlisted = Vec::new();
    let mut idle = Vec::new();
    let mut measured = false;
    for change in changes {
        let file = coverage.file(&change.path);
        if let Some(file) = file {
            holes.extend(file_holes(change, file));
        }
        if holds_tests(&change.path) {
            continue;
        }
        match file {
            None => unlisted.push(change.path.clone()),
            Some(file) if file.any_ran() => measured = true,
            Some(_) => idle.push(change.path.clone()),
        }
    }
    if !idle.is_empty() {
        Outcome::Idle(idle)
    } else if !measured && !unlisted.is_empty() {
        Outcome::NoneListed(unlisted)
    } else {
        Outcome::Measured { holes, unlisted }
    }
}

/// The holes `change` adds to a file the report lists as `file`. A line
/// the report does not list, such as a blank line, a comment or a closing
/// brace, holds no code, is no hole, and ends a run.
fn file_holes(change: &AddedLines, file: &FileCoverage) -> Vec<Hole> {
    let mut holes: Vec<Hole> = Vec::new();
    for line in change
        .lines()
        .filter(|&line| !file.ran(line).unwrap_or(true))
    {
        match holes.last_mut() {
            Some(hole) if hole.last + 1 == line => hole.last = line,
            _ => holes.push(Hole {
                path: change.path.clone(),
                first: line,
                last: line,
            }),
        }
    }
    holes
}

/// Whether `path` holds tests or fixtures, which no report lists: an
/// integration test under a `tests/` directory, a unit-test module in a
/// `tests.rs`, or a fixture under `ui/` or `ui-toml/`, which the dylint
/// driver compiles without coverage.
pub(crate) fn holds_tests(path: &str) -> bool {
    let Some((directories, file_name)) = path.rsplit_once('/') else {
        return path == "tests.rs";
    };
    file_name == "tests.rs"
        || matches!(directories.split('/').next(), Some("ui" | "ui-toml"))
        || directories.split('/').any(|directory| directory == "tests")
}
