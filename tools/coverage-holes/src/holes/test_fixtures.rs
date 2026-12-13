//! Builders of coverage reports and holes for tests.

use super::{Hole, HoleKind};
use crate::report::test_fixtures::{file, line_segments, parse};
use crate::report::{Coverage, Never, Position};
use pipe_trait::Pipe;
use serde_json::json;

/// A report that lists, for each path, the given lines with the given
/// counts.
pub(super) fn report(files: &[(&str, &[(u32, u64)])]) -> Coverage {
    files
        .iter()
        .map(|(path, counts)| file(path, line_segments(counts), json!([])))
        .collect::<Vec<_>>()
        .pipe(parse)
        .expect("the report parses")
}

pub(super) fn hole(path: &str, first: u32, last: u32) -> Hole {
    Hole {
        path: path.to_owned(),
        kind: HoleKind::Lines { first, last },
    }
}

pub(super) fn region(path: &str, line: u32, column: u32) -> Hole {
    Hole {
        path: path.to_owned(),
        kind: HoleKind::Region(Position { line, column }),
    }
}

pub(super) fn condition(path: &str, line: u32, column: u32, never: Never) -> Hole {
    Hole {
        path: path.to_owned(),
        kind: HoleKind::Condition {
            start: Position { line, column },
            never,
        },
    }
}

pub(super) fn paths(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}
