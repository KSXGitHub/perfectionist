//! The lines the change adds to Rust files, from the base revision to the
//! working tree, the tree the coverage run built.

use super::diff::{AddedLines, parse_diff};
use super::error::RuntimeError;
use super::git::{git_line, git_stdout};
use std::fs;
use std::path::Path;

#[cfg(test)]
mod tests;

/// Resolves the base revision to an object name: `base` when it is given,
/// and otherwise where `HEAD` left `origin/master`. The diff is given the
/// object name rather than `base`, which `git diff` would read as an option
/// when it starts with `-`, and `git rev-parse --verify` refuses as a
/// revision.
pub(crate) fn resolve_base(toplevel: &Path, base: Option<&str>) -> Result<String, RuntimeError> {
    match base {
        Some(base) => git_line(toplevel, ["rev-parse", "--verify", base]),
        None => git_line(toplevel, ["merge-base", "origin/master", "HEAD"]),
    }
}

/// The lines the change from `base` to the working tree adds to the Rust
/// files of the repository at `toplevel`, a Rust file git does not track
/// and does not ignore included as added in full.
pub(crate) fn added_lines(toplevel: &Path, base: &str) -> Result<Vec<AddedLines>, RuntimeError> {
    // The prefixes and the switches override the configuration options
    // that would change the diff's format: `diff.noprefix`,
    // `diff.mnemonicPrefix`, `color.diff`, `diff.external`, and
    // `diff.interHunkContext`, which joins nearby hunks with the lines
    // between them as context.
    let diff = git_stdout(
        toplevel,
        [
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            "-U0",
            "--inter-hunk-context=0",
            base,
            "--",
            "*.rs",
        ],
    )?;
    let mut changes =
        parse_diff(&String::from_utf8_lossy(&diff)).map_err(RuntimeError::ParseDiff)?;
    let untracked = git_stdout(
        toplevel,
        [
            "ls-files",
            "--others",
            "--exclude-standard",
            "-z",
            "--",
            "*.rs",
        ],
    )?;
    for path in untracked
        .split(|&byte| byte == 0)
        .filter(|path| !path.is_empty())
    {
        let path = String::from_utf8_lossy(path).into_owned();
        let content = fs::read(toplevel.join(&path))
            .map_err(|error| RuntimeError::ReadUntracked(path.clone(), error))?;
        let change = AddedLines::whole_file(path, line_count(&content));
        if !change.runs.is_empty() {
            changes.push(change);
        }
    }
    Ok(changes)
}

/// The number of lines in `content`, a last line without a newline
/// included.
fn line_count(content: &[u8]) -> u32 {
    let newlines = content.iter().filter(|&&byte| byte == b'\n').count();
    let unterminated = content.last().is_some_and(|&byte| byte != b'\n');
    let count = newlines + usize::from(unterminated);
    u32::try_from(count).unwrap_or(u32::MAX)
}
