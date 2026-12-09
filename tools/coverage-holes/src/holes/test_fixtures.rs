//! Builders of coverage reports and holes for tests.

use super::Hole;
use crate::lcov::Coverage;
use std::path::Path;

/// A report over the top level `/repository` that lists, for each path,
/// the given lines with the given counts.
pub(super) fn report(files: &[(&str, &[(u32, u64)])]) -> Coverage {
    let mut text = String::new();
    for (path, lines) in files {
        text.push_str(&format!("SF:/repository/{path}\n"));
        for (line, count) in lines.iter() {
            text.push_str(&format!("DA:{line},{count}\n"));
        }
        text.push_str("end_of_record\n");
    }
    Coverage::parse(&text, Path::new("/repository")).expect("the report parses")
}

pub(super) fn hole(path: &str, first: u32, last: u32) -> Hole {
    Hole {
        path: path.to_owned(),
        first,
        last,
    }
}

pub(super) fn paths(paths: &[&str]) -> Vec<String> {
    paths.iter().map(|path| (*path).to_owned()).collect()
}
