//! A repository to run the binary in, and the assertions on what it
//! prints.

use command_extra::CommandExtra;
use pipe_trait::Pipe;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use std::process::{Command, Output};
use tempfile::TempDir;

/// The environment that switches off the global and the system git
/// configuration.
pub(super) const ISOLATED: [(&str, &str); 2] = [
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
pub(super) const REPORT: &str = "coverage.json";

/// A report that lists no source file.
pub(super) const EMPTY_REPORT: &str = r#"{"data": []}"#;

pub(super) struct Repository {
    dir: TempDir,
}

impl Repository {
    /// A repository whose one commit holds `files`, with `origin/master`
    /// at that commit.
    pub(super) fn new(files: &[(&str, &str)]) -> Self {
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

    pub(super) fn path(&self) -> &Path {
        self.dir.path()
    }

    pub(super) fn git(&self, args: &[&str]) -> String {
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

    pub(super) fn write(&self, path: &str, content: &str) {
        let path = self.path().join(path);
        fs::create_dir_all(path.parent().expect("a parent directory")).expect("create it");
        fs::write(path, content).expect("write the file");
    }

    pub(super) fn commit_all(&self, message: &str) {
        self.git(&["add", "--all"]);
        self.git(&["commit", "--quiet", "--allow-empty", "--message", message]);
    }

    /// Writes a report that lists, for each path, the given lines with the
    /// given counts. Each line's region ends on that line, so no count
    /// reaches another line.
    pub(super) fn report(&self, files: &[(&str, &[(u32, u64)])]) {
        let files = files
            .iter()
            .map(|&(path, lines)| {
                let segments: Value = lines
                    .iter()
                    .flat_map(|&(line, count)| {
                        [
                            json!([line, 1, count, true, true, false]),
                            json!([line, 2, 0, false, false, false]),
                        ]
                    })
                    .collect();
                (path, segments, json!([]))
            })
            .collect();
        self.export(files);
    }

    /// Writes a report that lists, for each path, the given segments and
    /// branches, as llvm-cov's JSON export writes them. A relative path is
    /// written under the absolute path llvm-cov would write, from the top
    /// level as git prints it.
    pub(super) fn export(&self, files: Vec<(&str, Value, Value)>) {
        let toplevel = self.git(&["rev-parse", "--show-toplevel"]);
        let files: Vec<Value> = files
            .into_iter()
            .map(|(path, segments, branches)| {
                let filename = if path.starts_with('/') {
                    path.to_owned()
                } else {
                    format!("{toplevel}/{path}")
                };
                json!({ "filename": filename, "segments": segments, "branches": branches })
            })
            .collect();
        self.write(REPORT, &json!({ "data": [{ "files": files }] }).to_string());
    }

    /// Runs the binary at the top level on the report, with `args` after
    /// it.
    pub(super) fn run(&self, args: &[&str]) -> Output {
        run(self.path(), &[&[REPORT], args].concat())
    }
}

/// The binary, to be run in `dir`.
pub(super) fn binary(dir: &Path) -> Command {
    env!("CARGO_BIN_EXE_coverage-holes")
        .pipe(Command::new)
        .with_current_dir(dir)
        .with_envs(ISOLATED)
}

pub(super) fn run(dir: &Path, args: &[&str]) -> Output {
    binary(dir)
        .with_args(args)
        .output()
        .expect("spawn coverage-holes")
}

pub(super) fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub(super) fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

/// Asserts that the run passed and printed `holes` with nothing on stderr.
pub(super) fn assert_holes(output: &Output, holes: &str) {
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(stdout(output), holes);
    assert_eq!(stderr(output), "");
}

/// Asserts that the run failed with status 1, printed no hole, and said
/// on stderr what `expected` says.
pub(super) fn assert_failed(output: &Output, expected: &str) {
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert_eq!(stdout(output), "");
    let stderr = stderr(output);
    assert!(
        stderr.contains(expected),
        "expected {expected:?}, got {stderr:?}",
    );
}
