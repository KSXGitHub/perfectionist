//! Running git and reading what it prints.

use super::error::RuntimeError;
use command_extra::CommandExtra;
use pipe_trait::Pipe;
use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

/// Runs git in `dir` and returns what it prints on stdout, failing when it
/// exits with any status but 0.
///
/// git runs without `GIT_DIFF_OPTS`, which would override the `-U0` that
/// `added_lines` runs the diff with.
pub(crate) fn git_stdout<Args>(dir: &Path, args: Args) -> Result<Vec<u8>, RuntimeError>
where
    Args: IntoIterator,
    Args::Item: AsRef<OsStr>,
{
    let output = "git"
        .pipe(Command::new)
        .with_current_dir(dir)
        .without_env("GIT_DIFF_OPTS")
        .with_args(args)
        .output()
        .map_err(RuntimeError::SpawnGit)?;
    if !output.status.success() {
        return Err(RuntimeError::GitFailed {
            status: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr)
                .trim_end()
                .to_owned(),
        });
    }
    Ok(output.stdout)
}

/// Runs git in `dir` and returns the line it prints on stdout.
pub(crate) fn git_line<Args>(dir: &Path, args: Args) -> Result<String, RuntimeError>
where
    Args: IntoIterator,
    Args::Item: AsRef<OsStr>,
{
    let stdout = git_stdout(dir, args)?;
    let line = String::from_utf8(stdout).map_err(|_| RuntimeError::GitNonUtf8)?;
    Ok(line.trim_end().to_owned())
}
