//! Tests for `overly_long_file`'s configuration knobs.
//!
//! The default-config sweep lives in `ui/overly_long_file.rs` and is
//! picked up by `tests/ui.rs`. The `max_lines` knob is covered by a UI
//! fixture under `ui-toml/overly_long_file/` run with a per-rule
//! `dylint.toml`; out-of-line modules and `exempt_tests` need a
//! real crate layout, so they are covered by a minimal Cargo project run
//! through `cargo dylint --all -- --all-targets`, the way
//! `tests/needless_borrowed_parameters.rs` does it.

pub mod _utils;

use _utils::{cargo_manifest_dir, run_project_with_config, shared_target_dir};
use std::collections::BTreeMap;
use text_block_macros::text_block_fnl;

const LINT_NAME: &str = "perfectionist::overly_long_file";

/// Serialisation shim for the rule's `dylint.toml` configuration,
/// which the test crate cannot build from the lint's own private
/// `Config`.
#[derive(Default, serde::Serialize)]
struct RuleConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    max_lines: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    exempt_tests: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    exclude_imports: Option<bool>,
}

/// A crate root of 3 lines of code below a 4-line `use` item.
const IMPORT_SOURCES: &[(&str, &str)] = &[(
    "src/lib.rs",
    include_str!("fixtures/overly_long_file/imports.rs"),
)];

fn dylint_toml(config: RuleConfig) -> String {
    let table: BTreeMap<&str, RuleConfig> = [(LINT_NAME, config)].into_iter().collect();
    toml::to_string(&table).expect("serialise rule config as dylint.toml")
}

#[test]
fn zero_threshold_reports_the_file_count() {
    _utils::ConfiguredUiTest::builder()
        .library_name(env!("CARGO_PKG_NAME"))
        .manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .src_base("ui-toml/overly_long_file/zero_threshold")
        .dylint_toml(dylint_toml(RuleConfig {
            max_lines: Some(0),
            ..RuleConfig::default()
        }))
        .run();
}

/// The one file shape that reaches a count of 1, which is where the
/// noun has to be singular. A fixture needs no attribute preamble
/// unless it names a `perfectionist::` path, so `fn main() {}` alone
/// is a whole one-line file.
#[test]
fn a_file_of_one_line_reads_as_one_line() {
    _utils::ConfiguredUiTest::builder()
        .library_name(env!("CARGO_PKG_NAME"))
        .manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .src_base("ui-toml/overly_long_file/one_line")
        .dylint_toml(dylint_toml(RuleConfig {
            max_lines: Some(0),
            ..RuleConfig::default()
        }))
        .run();
}

#[test]
fn a_file_at_the_limit_is_not_flagged() {
    _utils::ConfiguredUiTest::builder()
        .library_name(env!("CARGO_PKG_NAME"))
        .manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .src_base("ui-toml/overly_long_file/at_the_limit")
        .dylint_toml(dylint_toml(RuleConfig {
            max_lines: Some(5),
            ..RuleConfig::default()
        }))
        .run();
}

/// A crate whose root is 4 lines, and whose `big.rs` module,
/// `#[cfg(test)] mod tests;` file, integration test, and benchmark each
/// hold over 500 lines of code.
///
/// The last two carry no `#[cfg(test)]` gate: they are test code by
/// virtue of the Cargo target they sit in, which `exempt_tests` has to
/// reach through the target rather than through an attribute.
const SOURCES: &[(&str, &str)] = &[
    (
        "src/lib.rs",
        include_str!("fixtures/overly_long_file/lib.rs"),
    ),
    (
        "src/big.rs",
        include_str!("fixtures/overly_long_file/big.rs"),
    ),
    (
        "src/tests.rs",
        include_str!("fixtures/overly_long_file/tests.rs"),
    ),
    (
        "tests/it.rs",
        include_str!("fixtures/overly_long_file/big.rs"),
    ),
    (
        "benches/bench.rs",
        include_str!("fixtures/overly_long_file/big.rs"),
    ),
];

/// Run the fixture and return its stderr, asserting that `cargo dylint`
/// itself succeeded.
fn run(package_name: &str, config: &str) -> String {
    let (_temp, stderr, success) = run_project_with_config(
        package_name,
        cargo_manifest_dir(),
        &shared_target_dir(),
        SOURCES,
        config,
    );
    assert!(success, "`cargo dylint` failed; stderr was:\n{stderr}");
    stderr
}

fn assert_flagged(stderr: &str, file: &str) {
    let expected = format!("{file}` has");
    assert!(
        stderr.contains(&expected),
        "expected `{file}` to be flagged; stderr was:\n{stderr}",
    );
}

fn assert_not_flagged(stderr: &str, file: &str) {
    let unexpected = format!("{file}` has");
    assert!(
        !stderr.contains(&unexpected),
        "expected `{file}` to be exempt; stderr was:\n{stderr}",
    );
}

#[test]
fn out_of_line_modules_are_measured_and_test_files_count_by_default() {
    let stderr = run("fixture_olfile_default", "");
    assert_flagged(&stderr, "big.rs");
    assert_flagged(&stderr, "tests.rs");
    assert_flagged(&stderr, "it.rs");
    assert_flagged(&stderr, "bench.rs");
    assert_not_flagged(&stderr, "lib.rs");
}

#[test]
fn exempt_tests_leaves_test_files_alone() {
    let stderr = run(
        "fixture_olfile_test_exception",
        text_block_fnl! {
            r#"["perfectionist::overly_long_file"]"#
            "exempt_tests = true"
        },
    );
    assert_flagged(&stderr, "big.rs");
    assert_not_flagged(&stderr, "tests.rs");
    assert_not_flagged(&stderr, "it.rs");
    assert_not_flagged(&stderr, "bench.rs");
}

/// Run the import fixture under `config`, with a 3-line limit the
/// fixture is written against, and return its stderr.
fn run_imports(package_name: &str, config: RuleConfig) -> String {
    let (_temp, stderr, success) = run_project_with_config(
        package_name,
        cargo_manifest_dir(),
        &shared_target_dir(),
        IMPORT_SOURCES,
        &dylint_toml(RuleConfig {
            max_lines: Some(3),
            ..config
        }),
    );
    assert!(success, "`cargo dylint` failed; stderr was:\n{stderr}");
    stderr
}

#[test]
fn imports_are_not_counted_by_default() {
    let stderr = run_imports("fixture_olfile_imports_default", RuleConfig::default());
    assert_not_flagged(&stderr, "lib.rs");
}

#[test]
fn exclude_imports_false_counts_import_lines() {
    let stderr = run_imports(
        "fixture_olfile_imports_counted",
        RuleConfig {
            exclude_imports: Some(false),
            ..RuleConfig::default()
        },
    );
    assert_flagged(&stderr, "lib.rs");
}
