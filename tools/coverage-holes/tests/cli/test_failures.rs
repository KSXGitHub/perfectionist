//! Runs that stop on an error before the report is checked against the
//! change: an input that cannot be read or parsed, git failing or printing
//! a line that is not UTF-8, and a wrong command line.

use super::test_fixtures::{EMPTY_REPORT, REPORT, Repository, assert_failed, binary, run, stderr};
use command_extra::CommandExtra;
use std::fs;

/// An untracked Rust file the tool cannot read, here a symbolic link to a
/// file that does not exist, fails the run rather than leaving the file
/// out.
#[cfg(unix)]
#[test]
fn unreadable_untracked_file_fails() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    std::os::unix::fs::symlink("missing.rs", repository.path().join("src/link.rs"))
        .expect("create the link");
    repository.report(&[]);
    assert_failed(
        &repository.run(&[]),
        "failed to read the untracked file src/link.rs:",
    );
}

#[test]
fn missing_report_fails() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    assert_failed(
        &repository.run(&[]),
        "failed to read the report coverage.json",
    );
}

/// A report in another format, here LCOV, fails.
#[test]
fn report_in_another_format_fails() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    repository.write(REPORT, "SF:/src/lib.rs\nDA:1\n");
    assert_failed(
        &repository.run(&[]),
        "coverage-holes: failed to parse the report coverage.json: expected value at line 1 column 1",
    );
}

#[test]
fn unknown_base_fails() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    repository.report(&[]);
    assert_failed(
        &repository.run(&["no-such-revision"]),
        "git exited with status Some(128)",
    );
}

/// A base that names a blob passes `git rev-parse --verify`, and fails
/// when `git diff` reads it.
#[test]
fn base_that_names_a_blob_fails() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    repository.report(&[]);
    assert_failed(
        &repository.run(&["HEAD:src/lib.rs"]),
        "git exited with status Some(128)",
    );
}

/// A base that `git diff` would read as an option, passed after `--`, is
/// refused as a revision before any diff runs.
#[test]
fn base_that_looks_like_an_option_fails() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    repository.report(&[]);
    let written = repository.path().join("written");
    let option = format!("--output={}", written.display());
    assert_failed(
        &repository.run(&["--", &option]),
        "git exited with status Some(128)",
    );
    assert!(!written.exists());
}

#[test]
fn missing_origin_master_fails_without_a_base() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    repository.git(&["update-ref", "-d", "refs/remotes/origin/master"]);
    repository.report(&[]);
    assert_failed(&repository.run(&[]), "git exited with status Some(128)");
}

#[test]
fn outside_a_repository_fails() {
    let dir = tempfile::tempdir().expect("create a temporary directory");
    fs::write(dir.path().join(REPORT), EMPTY_REPORT).expect("write the report");
    assert_failed(
        &run(dir.path(), &[REPORT]),
        "git exited with status Some(128)",
    );
}

#[test]
fn missing_git_fails() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    repository.report(&[]);
    let empty = tempfile::tempdir().expect("create a temporary directory");
    let output = binary(repository.path())
        .with_env("PATH", empty.path())
        .with_arg(REPORT)
        .output()
        .expect("spawn coverage-holes");
    assert_failed(&output, "failed to spawn git:");
}

/// A repository whose path is not UTF-8 fails, since the report names its
/// files in UTF-8.
#[cfg(unix)]
#[test]
fn toplevel_outside_utf8_fails() {
    use super::test_fixtures::ISOLATED;
    use pipe_trait::Pipe;
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    use std::process::Command;
    let dir = tempfile::tempdir().expect("create a temporary directory");
    let toplevel = dir.path().join(OsStr::from_bytes(b"repository-\xff"));
    fs::create_dir(&toplevel).expect("create the repository's directory");
    let init = "git"
        .pipe(Command::new)
        .with_current_dir(&toplevel)
        .with_envs(ISOLATED)
        .with_args(["init", "--quiet"])
        .output()
        .expect("spawn git");
    assert!(init.status.success(), "{init:?}");
    fs::write(toplevel.join(REPORT), EMPTY_REPORT).expect("write the report");
    assert_failed(
        &run(&toplevel, &[REPORT]),
        "git printed a line that is not UTF-8",
    );
}

#[test]
fn wrong_number_of_arguments_is_a_usage_error() {
    let dir = tempfile::tempdir().expect("create a temporary directory");
    for args in [&[][..], &["a", "b", "c"][..]] {
        let output = run(dir.path(), args);
        assert_eq!(output.status.code(), Some(2), "{args:?}: {output:?}");
        assert!(
            stderr(&output).contains("Usage: coverage-holes"),
            "{output:?}",
        );
    }
}
