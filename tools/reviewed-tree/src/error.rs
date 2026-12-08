//! The crate's single error type. The hook shows the model its
//! [`Display`](core::fmt::Display) output as the reason a commit was
//! refused, so a refusal says what to do next.

use super::review::SKILL_PATH;
use derive_more::Display;
use std::io;
use std::path::PathBuf;

#[derive(Display, Debug)]
pub(crate) enum RuntimeError {
    #[display("failed to spawn git: {_0}")]
    SpawnGit(io::Error),
    #[display("git exited with status {status:?}: {stderr}")]
    GitFailed { status: Option<i32>, stderr: String },
    #[display("git produced non-UTF-8 output")]
    GitNonUtf8,
    #[display("failed to read the hook's input: {_0}")]
    ParseHookInput(serde_json::Error),
    #[display("failed to write the record {}: {_1}", _0.display())]
    WriteRecord(PathBuf, io::Error),
    #[display("failed to read the record {}: {_1}", _0.display())]
    ReadRecord(PathBuf, io::Error),
    #[display(
        "the staged tree {_0} has not been through the review-prose skill.\n\
         Run the skill over the staged diff, stage its fixes and record the review as\n\
         {SKILL_PATH} says, then commit again.\n\
         `git commit -a` and `git commit <path>` commit a tree other than the staged\n\
         one, so stage the changes and commit without them."
    )]
    Unreviewed(String),
}
