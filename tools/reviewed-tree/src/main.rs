//! Records the staged tree the `review-prose` skill has reviewed, and
//! refuses a commit of any other tree.
//!
//! * `reviewed-tree record`: run by the skill once its fixes are staged.
//! * `reviewed-tree check`: run by the `PreToolUse` hook in
//!   `.claude/settings.json` before Claude Code runs a `git commit`. It
//!   reads the hook's input from stdin and fails when the staged tree is
//!   not the recorded one.
//!
//! Claude Code reads exit status 2 from the hook as blocking the call,
//! and shows the model the hook's stderr as the reason. The hook command
//! in `.claude/settings.json` turns every other failure into exit status
//! 2, a failure to build this tool included, so the hook refuses a commit
//! it could not check rather than letting it through.

use clap::{Parser, Subcommand};
use pipe_trait::Pipe;
use std::io;
use std::path::Path;
use std::process::ExitCode;

mod error;
mod git;
mod review;

#[cfg(test)]
mod tests;

use error::RuntimeError;
use review::{HookInput, check, record};

#[derive(Parser)]
#[clap(about = "Record the tree the review-prose skill reviewed, and refuse a commit of any other")]
struct Cli {
    #[clap(subcommand)]
    command: Sub,
}

#[derive(Subcommand)]
enum Sub {
    #[clap(about = "Record the staged tree of the current directory's repository as reviewed")]
    Record,
    #[clap(about = "Claude Code PreToolUse hook entry point (reads the hook's input from stdin)")]
    Check,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("reviewed-tree: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(Cli { command }: Cli) -> Result<(), RuntimeError> {
    match command {
        Sub::Record => {
            let tree = record(Path::new("."))?;
            eprintln!("Recorded the staged tree {tree} as reviewed.");
            Ok(())
        }
        Sub::Check => {
            let input: HookInput = io::stdin()
                .lock()
                .pipe(serde_json::from_reader)
                .map_err(RuntimeError::ParseHookInput)?;
            check(&input)
        }
    }
}
