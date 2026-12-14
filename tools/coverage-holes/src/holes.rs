//! The holes a change adds, and the check that the report measured the
//! change before any hole is read.

use super::diff::AddedLines;
use super::report::{Condition, Coverage, FileCoverage, Never, Position};
use std::fmt;

#[cfg(test)]
mod test_check;
#[cfg(test)]
mod test_fixtures;
#[cfg(test)]
mod test_holes;
#[cfg(test)]
mod test_tests_and_fixtures;

/// Code the change adds that the report records as never run, or a
/// condition the change adds that never had one of its values.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Hole {
    path: String,
    kind: HoleKind,
}

#[derive(Debug, PartialEq, Eq)]
enum HoleKind {
    /// A run of consecutive lines that never ran.
    Lines {
        first: u32,
        last: u32,
    },
    /// A region that never ran, on a line that did.
    Region(Position),
    Condition {
        start: Position,
        never: Never,
    },
}

impl HoleKind {
    /// Where the hole starts. No region or condition the report reads as a
    /// hole starts on a line that never ran, so the column given to a run
    /// of lines decides no order.
    fn start(&self) -> Position {
        match *self {
            HoleKind::Lines { first, .. } => Position {
                line: first,
                column: 0,
            },
            HoleKind::Region(start) | HoleKind::Condition { start, .. } => start,
        }
    }
}

impl fmt::Display for Hole {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Hole { path, kind } = self;
        match kind {
            HoleKind::Lines { first, last } if first == last => {
                write!(formatter, "{path}:{first}: a line that never ran")
            }
            HoleKind::Lines { first, last } => {
                write!(formatter, "{path}:{first}-{last}: lines that never ran")
            }
            HoleKind::Region(Position { line, column }) => {
                write!(formatter, "{path}:{line}:{column}: a region that never ran")
            }
            HoleKind::Condition {
                start: Position { line, column },
                never,
            } => {
                let never = match never {
                    Never::True => "true",
                    Never::False => "false",
                    Never::Evaluated => "evaluated",
                };
                write!(
                    formatter,
                    "{path}:{line}:{column}: a condition that was never {never}",
                )
            }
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
/// The check leaves out tests and fixtures. It fails with
/// [`Outcome::Idle`] or [`Outcome::NoneListed`], since in either case every
/// line of the files they name would read as a hole.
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

/// The holes `change` adds to a file the report lists as `file`, in order
/// of where they start. A region is the change's when it starts on a line
/// the change adds, and a condition is the change's when any line it
/// covers is added.
fn file_holes(change: &AddedLines, file: &FileCoverage) -> Vec<Hole> {
    let mut kinds = line_holes(change, file);
    kinds.extend(
        file.unrun_regions()
            .iter()
            .filter(|region| change.adds_any(region.line..=region.line))
            .map(|&region| HoleKind::Region(region)),
    );
    kinds.extend(
        file.conditions()
            .iter()
            .filter(|condition| change.adds_any(condition.start.line..=condition.last_line))
            .map(|&Condition { start, never, .. }| HoleKind::Condition { start, never }),
    );
    kinds.sort_by_key(HoleKind::start);
    kinds
        .into_iter()
        .map(|kind| Hole {
            path: change.path.clone(),
            kind,
        })
        .collect()
}

/// The runs of consecutive lines `change` adds that never ran. A line the
/// report records no code on, such as a blank line, a comment or a closing
/// brace, is no hole, and ends a run.
fn line_holes(change: &AddedLines, file: &FileCoverage) -> Vec<HoleKind> {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for line in change
        .lines()
        .filter(|&line| !file.ran(line).unwrap_or(true))
    {
        match runs.last_mut() {
            Some((_, last)) if *last + 1 == line => *last = line,
            _ => runs.push((line, line)),
        }
    }
    runs.into_iter()
        .map(|(first, last)| HoleKind::Lines { first, last })
        .collect()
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
