//! The crate's error type. Each variant carries what its message needs to
//! say what went wrong and what to do about it.

use super::{diff, report};
use derive_more::Display;
use std::path::PathBuf;
use std::{fmt, io};

/// The advice that ends the message of a report that did not measure the
/// change.
const RUN_AGAIN: &str = "Run the coverage again with a target that does, before reading any hole.";

#[derive(Debug, Display)]
pub(crate) enum RuntimeError {
    #[display("failed to spawn git: {_0}")]
    SpawnGit(io::Error),
    #[display("git exited with status {status:?}: {stderr}")]
    GitFailed {
        status: Option<i32>,
        stderr: String,
    },
    #[display("git printed a line that is not UTF-8")]
    GitNonUtf8,
    #[display("failed to read the report {}: {_1}", _0.display())]
    ReadReport(PathBuf, io::Error),
    #[display("failed to read the untracked file {_0}: {_1}")]
    ReadUntracked(String, io::Error),
    #[display("failed to parse the report {}: {_1}", _0.display())]
    ParseReport(PathBuf, report::ParseError),
    ParseDiff(diff::ParseError),
    #[display(
        "the report did not measure the change, so no hole is printed.\n\
         The report lists no line of these files as run:\n\
         {_0}\
         Either the measurement failed or no target in the run executes these files.\n\
         {RUN_AGAIN}"
    )]
    Idle(PathList),
    #[display(
        "the report did not measure the change, so no hole is printed.\n\
         None of these files the change adds lines to is in the report:\n\
         {_0}\
         Either the measurement failed, no target in the run compiles these files, or\n\
         none of them holds a function, which leaves the change nothing to measure.\n\
         {RUN_AGAIN}"
    )]
    NoneListed(PathList),
}

/// Paths, each on a line of its own, indented by two spaces.
#[derive(Debug)]
pub(crate) struct PathList(pub(crate) Vec<String>);

impl fmt::Display for PathList {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0
            .iter()
            .try_for_each(|path| writeln!(formatter, "  {path}"))
    }
}
