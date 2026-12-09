//! The tests and fixtures that the check leaves out.

use super::test_fixtures::{hole, paths, report};
use super::{Outcome, find_holes, holds_tests};
use crate::diff::test_fixtures::added;

/// Tests and fixtures are left out of the check: a change to them alone
/// passes with an empty report, and a change that also leaves a file idle
/// fails the check even when the report lists the test file as run.
#[test]
fn tests_and_fixtures_left_out_of_the_check() {
    let changes = [
        added("tests/cli.rs", &[(1, 1)]),
        added("ui/fixture.rs", &[(1, 1)]),
        added("src/rules/x/tests.rs", &[(1, 1)]),
    ];
    assert_eq!(
        find_holes(&changes, &report(&[])),
        Outcome::Measured {
            holes: Vec::new(),
            unlisted: Vec::new(),
        },
    );
    let coverage = report(&[("tests/cli.rs", &[(1, 1)]), ("src/idle.rs", &[(1, 0)])]);
    let changes = [
        added("tests/cli.rs", &[(1, 1)]),
        added("src/idle.rs", &[(1, 1)]),
    ];
    assert_eq!(
        find_holes(&changes, &coverage),
        Outcome::Idle(paths(&["src/idle.rs"])),
    );
}

/// A test file the report does list still has its holes found; only the
/// check leaves it out.
#[test]
fn listed_test_file_still_has_holes() {
    let coverage = report(&[("src/lib.rs", &[(1, 1)]), ("tests/cli.rs", &[(1, 0)])]);
    let changes = [
        added("src/lib.rs", &[(1, 1)]),
        added("tests/cli.rs", &[(1, 1)]),
    ];
    assert_eq!(
        find_holes(&changes, &coverage),
        Outcome::Measured {
            holes: vec![hole("tests/cli.rs", 1, 1)],
            unlisted: Vec::new(),
        },
    );
}

#[test]
fn tests_and_fixtures_recognised_by_path() {
    for path in [
        "tests/cli.rs",
        "tests/fixtures/autofix/plain/src/lib.rs",
        "utils/tests/integration.rs",
        "tools/x/tests/cli.rs",
        "tests.rs",
        "src/rules/x/tests.rs",
        "ui/fixture.rs",
        "ui-toml/rule/fixture.rs",
    ] {
        assert!(holds_tests(path), "{path:?} holds tests");
    }
    for path in [
        "src/lib.rs",
        "src/tests_helper.rs",
        "src/rules/excessive_inline_tests.rs",
        "src/contests/a.rs",
        "src/testsuite/a.rs",
        "src/ui/widget.rs",
        "ui.rs",
        "ui-toml.rs",
        "tests",
        "src/tests",
        "",
    ] {
        assert!(!holds_tests(path), "{path:?} holds no tests");
    }
}
