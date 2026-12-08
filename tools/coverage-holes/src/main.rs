//! Prints the lines a change adds to Rust files that an LCOV report
//! records as never run, for the `coverage-holes` skill in
//! `.claude/skills/coverage-holes/SKILL.md`.
//!
//! Each hole goes to stdout as `<path>:<line>`, or as
//! `<path>:<first>-<last>` for a run of consecutive lines. Before it
//! prints any, the tool checks that the report measured the change, and
//! fails without printing a hole when it did not.

use clap::Parser;
use pipe_trait::Pipe;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

mod change;
mod diff;
mod error;
mod git;
mod holes;
mod lcov;
mod take;

use change::{added_lines, resolve_base};
use error::{PathList, RuntimeError};
use git::git_line;
use holes::{Outcome, find_holes};
use lcov::Coverage;

#[derive(Parser)]
#[clap(
    about = "Print the lines a change adds to Rust files that an LCOV report records as never run"
)]
struct Cli {
    #[clap(help = "The LCOV report of the coverage run")]
    report: PathBuf,
    #[clap(
        help = "The revision to diff the working tree against (default: where HEAD left origin/master)"
    )]
    base: Option<String>,
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("coverage-holes: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(Cli { report, base }: Cli) -> Result<(), RuntimeError> {
    let report_text =
        fs::read_to_string(&report).map_err(|error| RuntimeError::ReadReport(report, error))?;
    let toplevel = git_line(Path::new("."), ["rev-parse", "--show-toplevel"])?.pipe(PathBuf::from);
    let coverage = Coverage::parse(&report_text, &toplevel).map_err(RuntimeError::ParseReport)?;
    let base = resolve_base(&toplevel, base.as_deref())?;
    let changes = added_lines(&toplevel, &base)?;
    match find_holes(&changes, &coverage) {
        Outcome::Measured { holes, unlisted } => {
            if !unlisted.is_empty() {
                eprint!(
                    "coverage-holes: the report does not list these files, so no hole is printed for them:\n\
                     {}\
                     The report leaves out a file with no function and one its filter drops by name,\n\
                     such as one ending in _tests.rs. Any other file here was not compiled by the run.\n",
                    PathList(unlisted),
                );
            }
            for hole in holes {
                println!("{hole}");
            }
            Ok(())
        }
        Outcome::Idle(files) => files.pipe(PathList).pipe(RuntimeError::Idle).pipe(Err),
        Outcome::NoneListed(files) => files
            .pipe(PathList)
            .pipe(RuntimeError::NoneListed)
            .pipe(Err),
    }
}
