//! Which lines make up the change, and the base revision it starts from.

use super::test_fixtures::{REPORT, Repository, assert_holes, run};
use text_block_macros::text_block_fnl;

#[test]
fn holes_printed_for_the_lines_the_change_adds() {
    let repository = Repository::new(&[("src/lib.rs", "fn one() {}\n")]);
    repository.write(
        "src/lib.rs",
        "fn one() {}\nfn two() {\n    work();\n}\n\nfn three() {}\n",
    );
    repository.report(&[("src/lib.rs", &[(1, 1), (2, 0), (3, 0), (4, 0), (6, 1)])]);
    assert_holes(
        &repository.run(&[]),
        "src/lib.rs:2-4: lines that never ran\n",
    );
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
    assert_holes(
        &repository.run(&[]),
        text_block_fnl! {
            "src/a.rs:2: a line that never ran"
            "src/b.rs:2: a line that never ran"
            "src/c.rs:2: a line that never ran"
        },
    );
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
    assert_holes(
        &repository.run(&[]),
        "src/lib.rs:2: a line that never ran\n",
    );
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
    assert_holes(
        &repository.run(&["HEAD"]),
        "src/lib.rs:3: a line that never ran\n",
    );
    assert_holes(
        &repository.run(&["HEAD~1"]),
        "src/lib.rs:2-3: lines that never ran\n",
    );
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
    assert_holes(
        &repository.run(&[]),
        "src/new.rs:2-3: lines that never ran\n",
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
    assert_holes(
        &repository.run(&[]),
        "src/lib.rs:2: a line that never ran\n",
    );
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
    let output = run(&repository.path().join("src"), &[&format!("../{REPORT}")]);
    assert_holes(
        &output,
        text_block_fnl! {
            "src/lib.rs:2: a line that never ran"
            "tools/x/main.rs:2: a line that never ran"
            "src/new.rs:2: a line that never ran"
            "tools/x/new.rs:2: a line that never ran"
        },
    );
}
