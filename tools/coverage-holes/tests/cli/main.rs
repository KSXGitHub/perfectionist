//! The binary as the `coverage-holes` skill runs it: in a git repository,
//! with llvm-cov's JSON export and an optional base revision.
//!
//! Each test runs git, and the binary, with the machine's own git
//! configuration switched off, so that only the configuration a test sets
//! on its repository applies.

mod test_change;
mod test_failures;
mod test_fixtures;
mod test_git_output;
mod test_hole_kinds;
mod test_report_check;
