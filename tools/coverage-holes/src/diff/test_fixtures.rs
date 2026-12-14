//! A builder of [`AddedLines`] for tests.

use super::AddedLines;

/// The lines a change adds to `path`, as `(first, last)` runs.
pub(crate) fn added(path: &str, runs: &[(u32, u32)]) -> AddedLines {
    AddedLines {
        path: path.to_owned(),
        runs: runs.iter().map(|&(first, last)| first..=last).collect(),
    }
}
