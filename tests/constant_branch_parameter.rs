//! Integration tests for `constant_branch_parameter`. Whether a function
//! is reachable from the crate's public API, and whether it is test
//! code, both need a real crate layout, so these run a minimal Cargo
//! project through `cargo dylint --all -- --all-targets`, the way
//! `tests/needless_borrowed_parameters.rs` does it. The default-config
//! sweep lives in `ui/constant_branch_parameter.rs`.

pub mod _utils;

use _utils::{cargo_manifest_dir, run_project_with_config, shared_target_dir};
use text_block_macros::text_block_fnl;

/// A library with an exported function, a private one, and a
/// `#[cfg(test)]` helper, each with a `verbose: bool` that every call
/// site passes as a literal.
const LIB: &str = include_str!("fixtures/constant_branch_parameter/lib.rs");

fn run(package_name: &str, config: &str) -> String {
    let (_temp, stderr, success) = run_project_with_config(
        package_name,
        cargo_manifest_dir(),
        &shared_target_dir(),
        &[("src/lib.rs", LIB)],
        config,
    );
    assert!(success, "`cargo dylint` failed; stderr was:\n{stderr}");
    stderr
}

fn assert_flagged(stderr: &str, function: &str) {
    let expected = format!("of `{function}` is");
    assert!(
        stderr.contains(&expected),
        "expected `{function}` to be flagged; stderr was:\n{stderr}",
    );
}

fn assert_not_flagged(stderr: &str, function: &str) {
    let unexpected = format!("of `{function}` is");
    assert!(
        !stderr.contains(&unexpected),
        "expected `{function}` to be exempt; stderr was:\n{stderr}",
    );
}

/// A call from test code still counts as a call site, which is why
/// `private` is flagged although one of its three calls is in the
/// `#[cfg(test)]` module.
#[test]
fn private_functions_are_judged_and_exported_ones_are_not() {
    let stderr = run("fixture_cbp_default", "");
    assert_flagged(&stderr, "private");
    assert_not_flagged(&stderr, "exported");
    assert_not_flagged(&stderr, "probe");
    assert_not_flagged(&stderr, "cfg_test_helper");
}

/// `--all-targets` compiles the library twice, and the build with
/// `cfg(test)` on sees one call site the other does not. Both builds
/// see the same set of literals here, since the fixture's production
/// code already passes `true` and `false`, so the two renderings are
/// identical and cargo collapses them. A count would differ between
/// them even so, which is what naming the literals instead buys.
/// Where the sets themselves differ the two builds read the parameter
/// differently and both readings are reported, as the rustdoc says.
#[test]
fn a_parameter_is_reported_once_across_both_targets() {
    let stderr = run("fixture_cbp_once", "");
    let reports = stderr.matches("of `private` is").count();
    assert_eq!(reports, 1, "expected one report; stderr was:\n{stderr}");
}

#[test]
fn exempt_tests_false_judges_test_code() {
    let stderr = run(
        "fixture_cbp_test_judged",
        text_block_fnl! {
            r#"["perfectionist::constant_branch_parameter"]"#
            "exempt_tests = false"
        },
    );
    assert_flagged(&stderr, "private");
    assert_flagged(&stderr, "cfg_test_helper");
}

#[test]
fn calls_before_declarations_are_counted() {
    let (_temp, stderr, success) = run_project_with_config(
        "fixture_cbp_forward_calls",
        cargo_manifest_dir(),
        &shared_target_dir(),
        &[(
            "src/lib.rs",
            include_str!("fixtures/constant_branch_parameter/forward_calls.rs"),
        )],
        "",
    );
    assert!(success, "{stderr}");
    assert_flagged(&stderr, "literal_bool");
    for function in [
        "computed_bool",
        "computed_option",
        "computed_method",
        "escaped",
    ] {
        assert_not_flagged(&stderr, function);
    }
}
