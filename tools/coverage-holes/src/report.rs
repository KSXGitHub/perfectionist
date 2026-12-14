//! The report this tool reads, which is llvm-cov's JSON export, and what
//! it derives from it: how often each line ran, the regions that never ran
//! on a line that did, and the conditions on such a line that never had
//! one of their values.
//!
//! The export lists each source file with its segments and its branches.
//! A segment marks where a region starts, or where the code returns to the
//! region around it, and a branch counts how often a condition was true
//! and how often it was false. Every other key is skipped.
//!
//! A line's count is the one llvm-cov's LCOV export gives it, and a region
//! read as never run is one llvm-cov's text report marks `^0`. Both follow
//! llvm-cov's own rules, `LineCoverageStats` in LLVM's
//! `CoverageMapping.cpp` for the count and the text renderer's region
//! markers for the region.

#[cfg(test)]
pub(crate) mod test_fixtures;

use derive_more::Display;
use serde::Deserialize;
use serde::de::IgnoredAny;
use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

#[cfg(test)]
mod test_branches;
#[cfg(test)]
mod test_export;
#[cfg(test)]
mod test_lines;
#[cfg(test)]
mod test_paths;
#[cfg(test)]
mod test_regions;

#[derive(Deserialize)]
struct Export {
    data: Vec<ExportData>,
}

#[derive(Deserialize)]
struct ExportData {
    files: Vec<ExportFile>,
}

#[derive(Deserialize)]
struct ExportFile {
    filename: String,
    /// In the order the export writes them, which is by position.
    segments: Vec<Segment>,
    branches: Vec<Branch>,
}

/// The export writes a segment as an array of these fields, in this order.
#[derive(Deserialize)]
struct Segment {
    line: u32,
    column: u32,
    count: u64,
    has_count: bool,
    is_region_entry: bool,
    is_gap_region: bool,
}

/// The export writes a branch as an array of these fields, in this order.
/// The fields this tool does not read are still named, since an array
/// holds them all.
///
/// A condition can have more than one branch at its span: one for each
/// instantiation of a generic function, and one for each binary that
/// compiles the file. The condition's counts are their sums.
#[derive(Deserialize)]
struct Branch {
    line: u32,
    column: u32,
    last_line: u32,
    last_column: u32,
    true_count: u64,
    false_count: u64,
    _file_id: IgnoredAny,
    _expanded_file_id: IgnoredAny,
    _kind: IgnoredAny,
}

/// The source files a report lists, each by its path relative to the
/// repository's top level, or by its absolute path when it lies outside
/// the repository.
#[derive(Debug, Default)]
pub(crate) struct Coverage {
    files: HashMap<String, FileCoverage>,
}

/// What a report records for one source file.
#[derive(Debug, Default)]
pub(crate) struct FileCoverage {
    /// How often each line that holds code ran.
    lines: HashMap<u32, u64>,
    /// Where each region starts that never ran on a line that did, in
    /// order.
    unrun_regions: Vec<Position>,
    /// The conditions that start on a line that ran and never had one of
    /// their values, in order of where they start.
    conditions: Vec<Condition>,
}

/// Where a region or a condition starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Position {
    pub(crate) line: u32,
    pub(crate) column: u32,
}

/// A condition that never had one of its values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Condition {
    pub(crate) start: Position,
    /// The line the condition ends on.
    pub(crate) last_line: u32,
    pub(crate) never: Never,
}

/// What a condition never was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Never {
    True,
    False,
    /// Neither value, as when the left operand of `||` is always true.
    Evaluated,
}

#[derive(Debug, Display)]
pub(crate) enum ParseError {
    Json(serde_json::Error),
    #[display("the report lists the source file {_0} more than once")]
    RepeatedFile(String),
}

impl Coverage {
    /// Parses `report`, naming each source file relative to `toplevel`.
    pub(crate) fn parse(report: &str, toplevel: &Path) -> Result<Self, ParseError> {
        let export: Export = serde_json::from_str(report).map_err(ParseError::Json)?;
        let mut files = HashMap::new();
        for file in export.data.into_iter().flat_map(|data| data.files) {
            match files.entry(relative_path(&file.filename, toplevel)) {
                Entry::Occupied(_) => return Err(ParseError::RepeatedFile(file.filename)),
                Entry::Vacant(entry) => {
                    entry.insert(FileCoverage::new(&file));
                }
            }
        }
        Ok(Coverage { files })
    }

    /// What the report records for `path`, or `None` when the report does
    /// not list the file.
    pub(crate) fn file(&self, path: &str) -> Option<&FileCoverage> {
        self.files.get(path)
    }
}

impl FileCoverage {
    fn new(file: &ExportFile) -> Self {
        let mut coverage = FileCoverage::default();
        let mut wrapped: Option<&Segment> = None;
        let mut next_line = 1;
        for on_line in file
            .segments
            .chunk_by(|left, right| left.line == right.line)
        {
            let line = on_line[0].line;
            if let Some(region) = wrapped.filter(|segment| segment.has_count) {
                coverage
                    .lines
                    .extend((next_line..line).map(|gap| (gap, region.count)));
            }
            coverage.add_line(line, on_line, wrapped);
            wrapped = on_line.last();
            next_line = line.saturating_add(1);
        }
        let mut counts: BTreeMap<(Position, Position), (u64, u64)> = BTreeMap::new();
        for branch in &file.branches {
            let (true_count, false_count) = counts.entry(branch.span()).or_default();
            *true_count = true_count.saturating_add(branch.true_count);
            *false_count = false_count.saturating_add(branch.false_count);
        }
        coverage.conditions = counts
            .into_iter()
            .filter_map(|((start, end), (true_count, false_count))| {
                let never = match (true_count, false_count) {
                    (0, 0) => Never::Evaluated,
                    (0, _) => Never::True,
                    (_, 0) => Never::False,
                    _ => return None,
                };
                Some(Condition {
                    start,
                    last_line: end.line,
                    never,
                })
            })
            .filter(|condition| coverage.reports(condition))
            .collect();
        coverage
    }

    /// Whether `condition` is a hole of its own: it starts on a line that
    /// ran, and it was evaluated or no region that never ran starts where
    /// it does. A condition on a line that never ran was never evaluated,
    /// and that line is the hole.
    fn reports(&self, condition: &Condition) -> bool {
        self.ran(condition.start.line).unwrap_or(false)
            && (condition.never != Never::Evaluated
                || !self.unrun_regions.contains(&condition.start))
    }

    /// Adds `line`, which holds the segments `on_line` and which the
    /// segment `wrapped` reaches from an earlier line, when it holds code.
    fn add_line(&mut self, line: u32, on_line: &[Segment], wrapped: Option<&Segment>) {
        let starts = || on_line.iter().filter(|segment| segment.starts_region());
        let skipped = on_line
            .first()
            .is_some_and(|segment| !segment.has_count && segment.is_region_entry);
        let mapped = (!skipped
            && (wrapped.is_some_and(|segment| segment.has_count) || starts().next().is_some()))
            || on_line
                .iter()
                .any(|segment| segment.is_region_entry && segment.has_count);
        if !mapped {
            return;
        }
        let count = wrapped
            .map(|segment| segment.count)
            .into_iter()
            .chain(starts().map(|segment| segment.count))
            .max()
            .unwrap_or(0);
        self.lines.insert(line, count);
        if count == 0 {
            return;
        }
        // The last segment on the line ends on a later one, so the text
        // report marks none.
        let ending_on_line = &on_line[..on_line.len().saturating_sub(1)];
        self.unrun_regions.extend(
            ending_on_line
                .iter()
                .filter(|segment| {
                    segment.is_region_entry && segment.has_count && segment.count == 0
                })
                .map(|segment| Position {
                    line,
                    column: segment.column,
                }),
        );
    }

    /// Whether `line` ran, or `None` when the report records no code on
    /// it.
    pub(crate) fn ran(&self, line: u32) -> Option<bool> {
        self.lines.get(&line).map(|&count| count > 0)
    }

    /// Whether any line of the file ran.
    pub(crate) fn any_ran(&self) -> bool {
        self.lines.values().any(|&count| count > 0)
    }

    pub(crate) fn unrun_regions(&self) -> &[Position] {
        &self.unrun_regions
    }

    pub(crate) fn conditions(&self) -> &[Condition] {
        &self.conditions
    }
}

impl Segment {
    /// Whether the segment starts a region the line's count is taken from.
    fn starts_region(&self) -> bool {
        self.has_count && self.is_region_entry && !self.is_gap_region
    }
}

impl Branch {
    /// Where the condition starts and where it ends.
    fn span(&self) -> (Position, Position) {
        let start = Position {
            line: self.line,
            column: self.column,
        };
        let end = Position {
            line: self.last_line,
            column: self.last_column,
        };
        (start, end)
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
