//! The shapes the diff git prints can take: configuration options and
//! environment variables that change its format, paths it quotes, and an
//! added line that looks like a header.

use super::test_fixtures::{REPORT, Repository, assert_holes, binary, run, stdout};
use command_extra::CommandExtra;
use text_block_macros::text_block_fnl;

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
    assert_holes(
        &repository.run(&[]),
        "src/lib.rs:2-3: lines that never ran\n",
    );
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
            "src/new ü.rs:2: a line that never ran",
            r#"src/q"uote.rs:2: a line that never ran"#,
            "src/tab\tname.rs:2: a line that never ran",
            "src/with space.rs:2: a line that never ran",
            "src/ünï.rs:2: a line that never ran",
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
    let expected = text_block_fnl! {
        "src/lib.rs:2: a line that never ran"
        "src/ünï.rs:2: a line that never ran"
        "tools/x.rs:2: a line that never ran"
    };
    assert_holes(&repository.run(&[]), expected);
    let report = repository.path().join(REPORT);
    let report = report.to_str().expect("a UTF-8 path");
    assert_holes(&run(&repository.path().join("src"), &[report]), expected);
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
    assert_holes(
        &repository.run(&[]),
        text_block_fnl! {
            "src/lib.rs:1: a line that never ran"
            "src/lib.rs:5: a line that never ran"
        },
    );
    let output = binary(repository.path())
        .with_env("GIT_DIFF_OPTS", "--unified=3")
        .with_arg(REPORT)
        .output()
        .expect("spawn coverage-holes");
    assert_holes(
        &output,
        text_block_fnl! {
            "src/lib.rs:1: a line that never ran"
            "src/lib.rs:5: a line that never ran"
        },
    );
}
