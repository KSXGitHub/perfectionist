//! Run `git` as a child process and read what it reports.

use super::error::RuntimeError;
use command_extra::CommandExtra;
use pipe_trait::Pipe;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

fn git_output<Args, Arg>(dir: &Path, args: Args) -> Result<Output, RuntimeError>
where
    Args: IntoIterator<Item = Arg>,
    Arg: AsRef<OsStr>,
{
    "git"
        .pipe(Command::new)
        .with_current_dir(dir)
        .with_args(args)
        .output()
        .map_err(RuntimeError::SpawnGit)
}

fn stdout_line(output: Output) -> Result<String, RuntimeError> {
    let stdout = String::from_utf8(output.stdout).map_err(|_| RuntimeError::GitNonUtf8)?;
    stdout.trim_end().to_owned().pipe(Ok)
}

/// What `git` printed, without the trailing newline, or an error when it
/// failed.
pub(crate) fn git_capture<Args, Arg>(dir: &Path, args: Args) -> Result<String, RuntimeError>
where
    Args: IntoIterator<Item = Arg>,
    Arg: AsRef<OsStr>,
{
    let output = git_output(dir, args)?;
    if !output.status.success() {
        return Err(RuntimeError::GitFailed {
            status: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    stdout_line(output)
}

/// The top level of the working tree that holds `dir`, or `None` when no
/// working tree holds it.
///
/// `rev-parse --show-toplevel` exits non-zero outside a working tree,
/// which [`git_capture`] would report as a failed git run, so this reads
/// the exit status instead.
pub(crate) fn git_toplevel(dir: &Path) -> Result<Option<PathBuf>, RuntimeError> {
    let output = git_output(dir, ["rev-parse", "--show-toplevel"])?;
    if !output.status.success() {
        return Ok(None);
    }
    stdout_line(output)?.pipe(PathBuf::from).pipe(Some).pipe(Ok)
}
