//! The binary as the `coverage-holes` skill runs it: in a git repository,
//! with an LCOV report and an optional base revision.
//!
//! Each test runs git, and the binary, with the machine's own git
//! configuration switched off, so that only the configuration a test sets
//! on its repository applies.

use command_extra::CommandExtra;
use pipe_trait::Pipe;
use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use tempfile::TempDir;

/// The environment that switches off the global and the system git
/// configuration.
const ISOLATED: [(&str, &str); 2] = [
    ("GIT_CONFIG_GLOBAL", "/dev/null"),
    ("GIT_CONFIG_NOSYSTEM", "1"),
];

/// A fixed identity and no signature, so that a commit needs nothing from
/// the machine's configuration.
const COMMITTER: [&str; 6] = [
    "-c",
    "user.name=test",
    "-c",
    "user.email=test@example.com",
    "-c",
    "commit.gpgsign=false",
];

/// The report's name inside the repository. It is no Rust file, so the
/// change never includes it.
const REPORT: &str = "coverage.lcov";

struct Repository {
    dir: TempDir,
}

impl Repository {
    /// A repository whose one commit holds `files`, with `origin/master`
    /// at that commit.
    fn new(files: &[(&str, &str)]) -> Self {
        let repository = Repository {
            dir: tempfile::tempdir().expect("create a temporary directory"),
        };
        repository.git(&["init", "--quiet"]);
        for (path, content) in files {
            repository.write(path, content);
        }
        repository.commit_all("base");
        repository.git(&["update-ref", "refs/remotes/origin/master", "HEAD"]);
        repository
    }

    fn path(&self) -> &Path {
        self.dir.path()
    }

    fn git(&self, args: &[&str]) -> String {
        let output = "git"
            .pipe(Command::new)
            .with_current_dir(self.path())
            .with_envs(ISOLATED)
            .with_args(COMMITTER)
            .with_args(args)
            .output()
            .expect("spawn git");
        assert!(output.status.success(), "git {args:?} failed: {output:?}");
        String::from_utf8(output.stdout)
            .expect("git prints UTF-8")
            .trim_end()
            .to_owned()
    }

    fn write(&self, path: &str, content: &str) {
        let path = self.path().join(path);
        fs::create_dir_all(path.parent().expect("a parent directory")).expect("create it");
        fs::write(path, content).expect("write the file");
    }

    fn commit_all(&self, message: &str) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "--message", message]);
    }

    /// Writes a report that lists, for each path, the given lines with the
    /// given counts. A relative path is written under the absolute path
    /// llvm-cov would write, from the top level as git prints it.
    fn report(&self, files: &[(&str, &[(u32, u64)])]) {
        let toplevel = self.git(&["rev-parse", "--show-toplevel"]);
        let mut text = String::from("TN:\n");
        for (path, lines) in files {
            if path.starts_with('/') {
                text.push_str(&format!("SF:{path}\n"));
            } else {
                text.push_str(&format!("SF:{toplevel}/{path}\n"));
            }
            for (line, count) in lines.iter() {
                text.push_str(&format!("DA:{line},{count}\n"));
            }
            text.push_str("end_of_record\n");
        }
        self.write(REPORT, &text);
    }

    /// Runs the binary in `dir` with `args`.
    fn run_in(&self, dir: &Path, args: &[&str]) -> Output {
        run(dir, args)
    }

    /// Runs the binary at the top level on the report, with `args` after
    /// it.
    fn run(&self, args: &[&str]) -> Output {
        self.run_in(self.path(), &[&[REPORT], args].concat())
    }
}

/// The binary, to be run in `dir`.
fn binary(dir: &Path) -> Command {
    env!("CARGO_BIN_EXE_coverage-holes")
        .pipe(Command::new)
        .with_current_dir(dir)
        .with_envs(ISOLATED)
}

fn run(dir: &Path, args: &[&str]) -> Output {
    binary(dir)
        .with_args(args)
        .output()
        .expect("spawn coverage-holes")
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Asserts that the run passed and printed `holes` with nothing on stderr.
fn assert_holes(output: &Output, holes: &str) {
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(stdout(output), holes);
    assert_eq!(stderr(output), "");
}

/// Asserts that the run failed with status 1, printed no hole, and said
/// on stderr what `expected` says.
fn assert_failed(output: &Output, expected: &str) {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(stdout(output), "");
    let stderr = stderr(output);
    assert!(
        stderr.contains(expected),
        "expected {expected:?}, got {stderr:?}",
    );
}

#[test]
fn holes_printed_for_the_lines_the_change_adds() {
    let repository = Repository::new(&[("src/lib.rs", "fn one() {}\n")]);
    repository.write(
        "src/lib.rs",
        "fn one() {}\nfn two() {\n    work();\n}\n\nfn three() {}\n",
    );
    repository.report(&[("src/lib.rs", &[(1, 1), (2, 0), (3, 0), (4, 0), (6, 1)])]);
    assert_holes(&repository.run(&[]), "src/lib.rs:2-4\n");
}

/// Lines the branch committed and lines left in the working tree are both
/// part of the change, and so is a change only staged.
#[test]
fn committed_staged_and_unstaged_lines_all_counted() {
    let repository = Repository::new(&[
        ("src/a.rs", "a1\n"),
        ("src/b.rs", "b1\n"),
        ("src/c.rs", "c1\n"),
    ]);
    repository.write("src/a.rs", "a1\na2\n");
    repository.commit_all("branch");
    repository.write("src/b.rs", "b1\nb2\n");
    repository.git(&["add", "src/b.rs"]);
    repository.write("src/c.rs", "c1\nc2\n");
    repository.report(&[
        ("src/a.rs", &[(1, 1), (2, 0)]),
        ("src/b.rs", &[(1, 1), (2, 0)]),
        ("src/c.rs", &[(1, 1), (2, 0)]),
    ]);
    assert_holes(&repository.run(&[]), "src/a.rs:2\nsrc/b.rs:2\nsrc/c.rs:2\n");
}

/// The default base is where `HEAD` left `origin/master`, not
/// `origin/master` itself: a line the branch adds that `origin/master`
/// gained on its own since is still part of the change.
#[test]
fn default_base_is_where_head_left_origin_master() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    let fork = repository.git(&["rev-parse", "HEAD"]);
    repository.write("src/lib.rs", "one\ntwo\n");
    repository.commit_all("master");
    repository.git(&["update-ref", "refs/remotes/origin/master", "HEAD"]);
    repository.git(&["checkout", "--quiet", "-b", "branch", &fork]);
    repository.write("src/lib.rs", "one\ntwo\n");
    repository.commit_all("branch");
    repository.report(&[("src/lib.rs", &[(1, 1), (2, 0)])]);
    assert_holes(&repository.run(&[]), "src/lib.rs:2\n");
    assert_holes(&repository.run(&["origin/master"]), "");
}

#[test]
fn base_argument_replaces_the_default() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    repository.write("src/lib.rs", "one\ntwo\n");
    repository.commit_all("branch");
    repository.write("src/lib.rs", "one\ntwo\nthree\n");
    repository.git(&["update-ref", "-d", "refs/remotes/origin/master"]);
    repository.report(&[("src/lib.rs", &[(1, 1), (2, 0), (3, 0)])]);
    assert_holes(&repository.run(&["HEAD"]), "src/lib.rs:3\n");
    assert_holes(&repository.run(&["HEAD~1"]), "src/lib.rs:2-3\n");
}

/// A Rust file git does not track is added in full, and one it ignores is
/// left out.
#[test]
fn untracked_file_added_in_full_and_ignored_file_left_out() {
    let repository = Repository::new(&[("src/lib.rs", "one\n"), (".gitignore", "/ignored.rs\n")]);
    repository.write("src/new.rs", "a\nb\nc");
    repository.write("ignored.rs", "x\n");
    repository.write("src/empty.rs", "");
    repository.report(&[("src/new.rs", &[(1, 1), (2, 0), (3, 0)])]);
    assert_holes(&repository.run(&[]), "src/new.rs:2-3\n");
}

/// A line the change adds whose text looks like a diff header is still
/// counted as an added line.
#[test]
fn added_line_that_looks_like_a_header() {
    let repository = Repository::new(&[("src/lib.rs", "const TEXT: &str = \"\n\";\n")]);
    repository.write(
        "src/lib.rs",
        "const TEXT: &str = \"\n++ b/fake.rs\n@@ -1 +1 @@\n\";\n",
    );
    repository.report(&[("src/lib.rs", &[(1, 1), (2, 0), (3, 0)])]);
    assert_holes(&repository.run(&[]), "src/lib.rs:2-3\n");
}

/// Paths git quotes, and a path it follows with a tab.
#[test]
fn paths_git_quotes() {
    let paths = [
        r#"src/q"uote.rs"#,
        "src/tab\tname.rs",
        "src/with space.rs",
        "src/ünï.rs",
    ];
    let files: Vec<(&str, &str)> = paths.iter().map(|path| (*path, "one\n")).collect();
    let repository = Repository::new(&files);
    for path in paths {
        repository.write(path, "one\ntwo\n");
    }
    repository.write("src/new ü.rs", "one\ntwo\n");
    let lines: &[(u32, u64)] = &[(1, 1), (2, 0)];
    let report: Vec<(&str, &[(u32, u64)])> = paths
        .iter()
        .chain(&["src/new ü.rs"])
        .map(|path| (*path, lines))
        .collect();
    repository.report(&report);
    let output = repository.run(&[]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let mut holes: Vec<String> = stdout(&output).lines().map(str::to_owned).collect();
    holes.sort();
    assert_eq!(
        holes,
        [
            "src/new ü.rs:2",
            r#"src/q"uote.rs:2"#,
            "src/tab\tname.rs:2",
            "src/with space.rs:2",
            "src/ünï.rs:2",
        ],
    );
}

/// The configuration options that change the diff's format, and
/// `diff.relative`, which would limit it to the directory git runs in.
#[test]
fn diff_format_configuration_ignored() {
    let repository = Repository::new(&[
        ("src/lib.rs", "one\n"),
        ("tools/x.rs", "one\n"),
        ("src/ünï.rs", "one\n"),
    ]);
    for setting in [
        "diff.noprefix=true",
        "diff.mnemonicPrefix=true",
        "diff.relative=true",
        "color.diff=always",
        "color.ui=always",
        "core.quotePath=false",
        "diff.external=false",
    ] {
        let (key, value) = setting.split_once('=').expect("key=value");
        repository.git(&["config", key, value]);
    }
    repository.write("src/lib.rs", "one\ntwo\n");
    repository.write("tools/x.rs", "one\ntwo\n");
    repository.write("src/ünï.rs", "one\ntwo\n");
    repository.report(&[
        ("src/lib.rs", &[(1, 1), (2, 0)]),
        ("tools/x.rs", &[(1, 1), (2, 0)]),
        ("src/ünï.rs", &[(1, 1), (2, 0)]),
    ]);
    let expected = "src/lib.rs:2\nsrc/ünï.rs:2\ntools/x.rs:2\n";
    assert_holes(&repository.run(&[]), expected);
    let report = repository.path().join(REPORT);
    let report = report.to_str().expect("a UTF-8 path");
    assert_holes(
        &repository.run_in(&repository.path().join("src"), &[report]),
        expected,
    );
}

/// `diff.interHunkContext` and `GIT_DIFF_OPTS` are switched off. Each would
/// add context lines to the diff, and a hunk's counts include its context
/// lines, which would then read as added.
#[test]
fn diff_context_switched_off() {
    let repository = Repository::new(&[("src/lib.rs", "a\nb\nc\n")]);
    repository.git(&["config", "diff.interHunkContext", "10"]);
    repository.write("src/lib.rs", "x\na\nb\nc\ny\n");
    repository.report(&[("src/lib.rs", &[(1, 0), (2, 1), (3, 0), (4, 0), (5, 0)])]);
    assert_holes(&repository.run(&[]), "src/lib.rs:1\nsrc/lib.rs:5\n");
    let output = binary(repository.path())
        .with_env("GIT_DIFF_OPTS", "--unified=3")
        .with_arg(REPORT)
        .output()
        .expect("spawn coverage-holes");
    assert_holes(&output, "src/lib.rs:1\nsrc/lib.rs:5\n");
}

/// A run from a subdirectory covers the whole repository, untracked files
/// inside and outside the subdirectory included.
#[test]
fn run_from_a_subdirectory() {
    let repository = Repository::new(&[("src/lib.rs", "one\n"), ("tools/x/main.rs", "one\n")]);
    repository.write("src/lib.rs", "one\ntwo\n");
    repository.write("tools/x/main.rs", "one\ntwo\n");
    repository.write("src/new.rs", "one\ntwo\n");
    repository.write("tools/x/new.rs", "one\ntwo\n");
    repository.report(&[
        ("src/lib.rs", &[(1, 1), (2, 0)]),
        ("tools/x/main.rs", &[(1, 1), (2, 0)]),
        ("src/new.rs", &[(1, 1), (2, 0)]),
        ("tools/x/new.rs", &[(1, 1), (2, 0)]),
    ]);
    let output = repository.run_in(&repository.path().join("src"), &["../coverage.lcov"]);
    assert_holes(
        &output,
        "src/lib.rs:2\ntools/x/main.rs:2\nsrc/new.rs:2\ntools/x/new.rs:2\n",
    );
}

/// A file other than a Rust file is no part of the change, whether git
/// tracks it or not.
#[test]
fn files_other_than_rust_left_out() {
    let repository = Repository::new(&[("src/lib.rs", "one\n"), ("README.md", "one\n")]);
    repository.write("src/lib.rs", "one\ntwo\n");
    repository.write("README.md", "one\ntwo\n");
    repository.write("notes.txt", "one\n");
    repository.report(&[("src/lib.rs", &[(1, 1), (2, 0)])]);
    assert_holes(&repository.run(&[]), "src/lib.rs:2\n");
}

#[test]
fn file_the_report_does_not_list_named_on_stderr() {
    let repository = Repository::new(&[("src/lib.rs", "one\n"), ("src/rules.rs", "mod a;\n")]);
    repository.write("src/lib.rs", "one\ntwo\n");
    repository.write("src/rules.rs", "mod a;\nmod b;\n");
    repository.report(&[
        ("src/lib.rs", &[(1, 1), (2, 0)]),
        ("/elsewhere/dependency.rs", &[(1, 0)]),
    ]);
    let output = repository.run(&[]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(stdout(&output), "src/lib.rs:2\n");
    assert_eq!(
        stderr(&output),
        "coverage-holes: the report does not list these files, so no hole is printed for them:\n\
         \x20 src/rules.rs\n\
         The report leaves out a file with no function and one its filter drops by name,\n\
         such as one ending in _tests.rs. Any other file here was not compiled by the run.\n",
    );
}

#[test]
fn empty_report_fails_the_check() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    repository.write("src/lib.rs", "one\ntwo\n");
    repository.write(REPORT, "");
    let output = repository.run(&[]);
    assert_failed(
        &output,
        "None of these files the change adds lines to is in the report:\n  src/lib.rs\n",
    );
    assert_eq!(
        stderr(&output),
        "coverage-holes: the report did not measure the change, so no hole is printed.\n\
         None of these files the change adds lines to is in the report:\n\
         \x20 src/lib.rs\n\
         Either the measurement failed, no target in the run compiles these files, or\n\
         none of them holds a function, which leaves the change nothing to measure.\n\
         Run the coverage again with a target that does, before reading any hole.\n",
    );
}

#[test]
fn idle_file_fails_the_check() {
    let repository = Repository::new(&[("src/busy.rs", "one\n"), ("src/idle.rs", "one\n")]);
    repository.write("src/busy.rs", "one\ntwo\n");
    repository.write("src/idle.rs", "one\ntwo\n");
    repository.report(&[
        ("src/busy.rs", &[(1, 1), (2, 0)]),
        ("src/idle.rs", &[(1, 0), (2, 0)]),
    ]);
    let output = repository.run(&[]);
    assert_failed(
        &output,
        "The report lists no line of these files as run:\n  src/idle.rs\n",
    );
    assert_eq!(
        stderr(&output),
        "coverage-holes: the report did not measure the change, so no hole is printed.\n\
         The report lists no line of these files as run:\n\
         \x20 src/idle.rs\n\
         Either the measurement failed or no target in the run executes these files.\n\
         Run the coverage again with a target that does, before reading any hole.\n",
    );
}

#[test]
fn change_to_tests_and_fixtures_alone_passes() {
    let repository = Repository::new(&[
        ("tests/cli.rs", "one\n"),
        ("ui/fixture.rs", "one\n"),
        ("src/x/tests.rs", "one\n"),
    ]);
    repository.write("tests/cli.rs", "one\ntwo\n");
    repository.write("ui/fixture.rs", "one\ntwo\n");
    repository.write("src/x/tests.rs", "one\ntwo\n");
    repository.write(REPORT, "");
    assert_holes(&repository.run(&[]), "");
}

#[test]
fn change_that_only_removes_lines_passes() {
    let repository = Repository::new(&[("src/lib.rs", "one\ntwo\n"), ("src/gone.rs", "one\n")]);
    repository.write("src/lib.rs", "one\n");
    fs::remove_file(repository.path().join("src/gone.rs")).expect("delete the file");
    repository.write(REPORT, "");
    assert_holes(&repository.run(&[]), "");
}

/// An untracked Rust file the tool cannot read, here a symbolic link to a
/// file that does not exist, fails the run rather than leaving the file
/// out.
#[cfg(unix)]
#[test]
fn unreadable_untracked_file_fails() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    std::os::unix::fs::symlink("missing.rs", repository.path().join("src/link.rs"))
        .expect("create the link");
    repository.write(REPORT, "");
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
        "failed to read the LCOV report coverage.lcov",
    );
}

#[test]
fn malformed_report_fails() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    repository.write(REPORT, "SF:/src/lib.rs\nDA:1\n");
    assert_failed(
        &repository.run(&[]),
        "coverage-holes: line 2 of the LCOV report: a `DA:` record that is not",
    );
}

#[test]
fn unknown_base_fails() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    repository.write(REPORT, "");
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
    repository.write(REPORT, "");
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
    repository.write(REPORT, "");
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
    repository.write(REPORT, "");
    assert_failed(&repository.run(&[]), "git exited with status Some(128)");
}

#[test]
fn outside_a_repository_fails() {
    let dir = tempfile::tempdir().expect("create a temporary directory");
    fs::write(dir.path().join(REPORT), "").expect("write the report");
    assert_failed(
        &run(dir.path(), &[REPORT]),
        "git exited with status Some(128)",
    );
}

#[test]
fn missing_git_fails() {
    let repository = Repository::new(&[("src/lib.rs", "one\n")]);
    repository.write(REPORT, "");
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
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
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
    fs::write(toplevel.join(REPORT), "").expect("write the report");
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
