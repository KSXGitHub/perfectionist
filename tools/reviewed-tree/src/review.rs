//! The record of the reviewed tree, and the hook's comparison of the
//! staged tree with it.

use super::error::RuntimeError;
use super::git::{git_capture, git_toplevel};
use pipe_trait::Pipe;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::{fs, io};

/// Where the record lives, relative to the git directory. `--git-path`
/// resolves it per worktree, as the index it describes is.
const RECORD_NAME: &str = "perfectionist-reviewed-tree";

/// The `review-prose` skill's path inside the repository, which tells a
/// checkout of this repository from a checkout of any other.
pub(crate) const SKILL_PATH: &str = ".claude/skills/review-prose/SKILL.md";

/// The part of the hook's input that [`check`] reads. Claude Code writes
/// the input to the hook's stdin as JSON.
#[derive(Debug, Deserialize)]
pub(crate) struct HookInput {
    /// The directory Claude Code runs the command in.
    cwd: PathBuf,
    tool_input: ToolInput,
}

#[derive(Debug, Deserialize)]
struct ToolInput {
    /// The shell command the Bash tool is about to run.
    command: String,
}

fn staged_tree(dir: &Path) -> Result<String, RuntimeError> {
    git_capture(dir, ["write-tree"])
}

fn record_path(dir: &Path) -> Result<PathBuf, RuntimeError> {
    git_capture(
        dir,
        [
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            RECORD_NAME,
        ],
    )?
    .pipe(PathBuf::from)
    .pipe(Ok)
}

fn recorded_tree(dir: &Path) -> Result<Option<String>, RuntimeError> {
    let path = record_path(dir)?;
    match fs::read_to_string(&path) {
        Ok(content) => content.trim_end().to_owned().pipe(Some).pipe(Ok),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(RuntimeError::ReadRecord(path, error)),
    }
}

/// Records the staged tree of the repository that holds `dir` as
/// reviewed, and returns that tree.
pub(crate) fn record(dir: &Path) -> Result<String, RuntimeError> {
    let tree = staged_tree(dir)?;
    let path = record_path(dir)?;
    fs::write(&path, format!("{tree}\n"))
        .map_err(|error| RuntimeError::WriteRecord(path, error))?;
    Ok(tree)
}

/// Whether `command` runs `git commit`, read as the words `git` and
/// `commit` next to each other.
///
/// The hook's `if` filter in `.claude/settings.json` passes only a
/// `git commit`, but Claude Code runs the hook for any command it cannot
/// split into subcommands, so [`check`] tests the command again.
pub(crate) fn runs_git_commit(command: &str) -> bool {
    command
        .split_whitespace()
        .collect::<Vec<_>>()
        .windows(2)
        .any(|words| words == ["git", "commit"])
}

/// Refuses a `git commit` in a checkout of this repository whose staged
/// tree is not the recorded one.
pub(crate) fn check(input: &HookInput) -> Result<(), RuntimeError> {
    if !runs_git_commit(&input.tool_input.command) {
        return Ok(());
    }
    let Some(toplevel) = git_toplevel(&input.cwd)? else {
        return Ok(());
    };
    if !toplevel.join(SKILL_PATH).is_file() {
        return Ok(());
    }
    let tree = staged_tree(&toplevel)?;
    if recorded_tree(&toplevel)?.as_deref() == Some(tree.as_str()) {
        return Ok(());
    }
    Err(RuntimeError::Unreviewed(tree))
}
