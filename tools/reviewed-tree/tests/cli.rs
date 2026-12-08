//! The binary as the skill and the hook run it: `reviewed-tree record`
//! in the repository, and `reviewed-tree check` with the hook's input on
//! stdin.

use command_extra::CommandExtra;
use pipe_trait::Pipe;
use std::fs;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use tempfile::TempDir;

/// The path of the `review-prose` skill inside the repository, which the
/// binary looks for. An integration test cannot import the binary's own
/// constant for it.
const SKILL_PATH: &str = ".claude/skills/review-prose/SKILL.md";

fn git_output(dir: &Path, args: &[&str]) -> Output {
    "git"
        .pipe(Command::new)
        .with_current_dir(dir)
        .with_args(args)
        .output()
        .expect("spawn git")
}

fn git(dir: &Path, args: &[&str]) -> String {
    let output = git_output(dir, args);
    assert!(output.status.success(), "git {args:?} failed");
    String::from_utf8(output.stdout)
        .expect("git prints UTF-8")
        .trim_end()
        .to_owned()
}

/// A repository with `file.txt` staged, holding the `review-prose` skill
/// when `with_skill` is set.
fn repository(with_skill: bool) -> TempDir {
    let dir = tempfile::tempdir().expect("create a temporary directory");
    git(dir.path(), &["init", "--quiet"]);
    if with_skill {
        let skill = dir.path().join(SKILL_PATH);
        fs::create_dir_all(skill.parent().expect("the skill's directory")).expect("create it");
        fs::write(&skill, "skill\n").expect("write the skill");
    }
    stage(dir.path(), "first\n");
    dir
}

fn stage(dir: &Path, content: &str) {
    fs::write(dir.join("file.txt"), content).expect("write file.txt");
    git(dir, &["add", "--all"]);
}

/// A fixed identity and no signature, so that the git configuration of the
/// machine running the test, which may have neither an identity nor a key,
/// cannot fail a commit or a merge.
const COMMITTER: [&str; 6] = [
    "-c",
    "user.name=test",
    "-c",
    "user.email=test@example.com",
    "-c",
    "commit.gpgsign=false",
];

/// Runs git as [`COMMITTER`].
fn git_as_committer(dir: &Path, args: &[&str]) -> Output {
    git_output(dir, &[&COMMITTER[..], args].concat())
}

/// Commits the staged tree as [`COMMITTER`], with no hooks.
fn commit_staged(dir: &Path, message: &str) {
    let output = git_as_committer(
        dir,
        &["commit", "--quiet", "--no-verify", "--message", message],
    );
    assert!(output.status.success(), "git commit failed: {output:?}");
}

fn reviewed_tree(dir: &Path, args: &[&str], stdin: &str) -> Output {
    let mut child = env!("CARGO_BIN_EXE_reviewed-tree")
        .pipe(Command::new)
        .with_current_dir(dir)
        .with_args(args)
        .with_stdin(Stdio::piped())
        .with_stdout(Stdio::piped())
        .with_stderr(Stdio::piped())
        .spawn()
        .expect("spawn reviewed-tree");
    child
        .stdin
        .take()
        .expect("the child's stdin")
        .write_all(stdin.as_bytes())
        .expect("write the child's stdin");
    child.wait_with_output().expect("wait for reviewed-tree")
}

fn run_record(dir: &Path) -> Output {
    reviewed_tree(dir, &["record"], "")
}

/// Runs `check` from the project directory, as the hook does, on a
/// `command` that Claude Code runs in `cwd`. The input holds every field
/// Claude Code sends, the ones `check` does not read included, so each
/// test that calls this pins that those fields are ignored.
fn run_check(cwd: &Path, command: &str) -> Output {
    let input = serde_json::json!({
        "session_id": "session",
        "transcript_path": "/transcript.jsonl",
        "cwd": cwd,
        "hook_event_name": "PreToolUse",
        "tool_name": "Bash",
        "tool_input": { "command": command, "description": "Commit" },
    });
    reviewed_tree(
        Path::new(env!("CARGO_MANIFEST_DIR")),
        &["check"],
        &input.to_string(),
    )
}

fn check_commit(cwd: &Path) -> Output {
    run_check(cwd, "git commit -m 'docs: change'")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn assert_passed(output: &Output) {
    assert!(output.status.success(), "expected a pass, got {output:?}");
}

/// Asserts that `check` refused the commit, naming the tree staged in
/// `dir`.
fn assert_refused(output: &Output, dir: &Path) {
    let staged = git(dir, &["write-tree"]);
    let stderr = stderr(output);
    assert!(
        !output.status.success(),
        "expected a refusal, got {output:?}",
    );
    assert!(
        stderr.contains(&format!("the staged tree {staged} has not been through")),
        "expected a refusal of {staged}, got {stderr}",
    );
}

#[test]
fn unrecorded_tree_refused() {
    let dir = repository(true);
    assert_refused(&check_commit(dir.path()), dir.path());
}

#[test]
fn recorded_tree_passes() {
    let dir = repository(true);
    let recorded = run_record(dir.path());
    assert_passed(&recorded);
    let staged = git(dir.path(), &["write-tree"]);
    assert!(stderr(&recorded).contains(&format!("Recorded the staged tree {staged}")));
    assert_passed(&check_commit(dir.path()));
}

#[test]
fn change_staged_after_record_refused() {
    let dir = repository(true);
    assert_passed(&run_record(dir.path()));
    stage(dir.path(), "second\n");
    assert_refused(&check_commit(dir.path()), dir.path());
}

/// `git commit` without `-a` or a path commits the staged tree, so an
/// edit left unstaged does not change what is committed.
#[test]
fn change_left_unstaged_after_record_passes() {
    let dir = repository(true);
    assert_passed(&run_record(dir.path()));
    fs::write(dir.path().join("file.txt"), "unstaged\n").expect("edit file.txt");
    assert_passed(&check_commit(dir.path()));
}

/// `check` runs git in the directory the command runs in, so a commit
/// from a subdirectory is checked against the repository's record.
#[test]
fn commit_from_subdirectory_refused() {
    let dir = repository(true);
    let subdirectory = dir.path().join("nested");
    fs::create_dir(&subdirectory).expect("create the subdirectory");
    assert_refused(&check_commit(&subdirectory), dir.path());
}

#[test]
fn other_command_passes_unrecorded_tree() {
    let dir = repository(true);
    assert_passed(&run_check(dir.path(), "git status"));
}

#[test]
fn other_repository_passes() {
    let dir = repository(false);
    assert_passed(&check_commit(dir.path()));
}

#[test]
fn directory_outside_any_repository_passes() {
    let dir = tempfile::tempdir().expect("create a temporary directory");
    assert_passed(&check_commit(dir.path()));
}

/// A hook input `check` cannot read fails the check, which the hook
/// turns into a refusal, rather than letting the commit through.
#[test]
fn malformed_hook_input_fails() {
    let output = reviewed_tree(Path::new(env!("CARGO_MANIFEST_DIR")), &["check"], "{");
    assert!(
        !output.status.success(),
        "expected a failure, got {output:?}",
    );
    assert!(stderr(&output).contains("failed to read the hook's input"));
}

#[test]
fn record_outside_any_repository_fails() {
    let dir = tempfile::tempdir().expect("create a temporary directory");
    let output = run_record(dir.path());
    assert!(
        !output.status.success(),
        "expected a failure, got {output:?}",
    );
    assert!(stderr(&output).contains("git exited with status"));
}

/// A merge stopped by a conflict leaves the index unmerged, where
/// `git write-tree` fails, so `check` cannot compare the staged tree with
/// the record. It refuses the commit rather than letting it through.
#[test]
fn unmerged_index_refused() {
    let dir = repository(true);
    commit_staged(dir.path(), "first");
    git(dir.path(), &["checkout", "--quiet", "-b", "side"]);
    stage(dir.path(), "side\n");
    commit_staged(dir.path(), "side");
    git(dir.path(), &["checkout", "--quiet", "-"]);
    stage(dir.path(), "main\n");
    commit_staged(dir.path(), "main");
    let merge = git_as_committer(dir.path(), &["merge", "side"]);
    assert!(
        String::from_utf8_lossy(&merge.stdout).contains("CONFLICT"),
        "expected a conflict, got {merge:?}",
    );
    let output = check_commit(dir.path());
    let stderr = stderr(&output);
    assert!(
        !output.status.success() && stderr.contains("git exited with status"),
        "expected a refusal from a failed git run, got {output:?}",
    );
}
