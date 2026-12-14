//! Integration tests for `conversion_for_accepting_position`'s
//! configuration.
//!
//! `include_path_comparisons` has a UI fixture under
//! `ui-toml/conversion_for_accepting_position/`, run with a per-rule
//! `dylint.toml`. The version gate on that knob needs a crate with a
//! `rust-version` to read, so it runs a minimal Cargo project through
//! `cargo dylint`, the way `tests/cloning_getter.rs` does it. The
//! default-config sweep lives in
//! `ui/conversion_for_accepting_position.rs`.

pub mod _utils;

use _utils::{cargo_manifest_dir, run_project_with_config, shared_target_dir};
use std::collections::BTreeMap;
use text_block_macros::text_block_fnl;

const LINT_NAME: &str = "perfectionist::conversion_for_accepting_position";

/// Serialisation shim for the rule's `dylint.toml` configuration, which
/// the test crate cannot build from the lint's own private `Config`.
#[derive(serde::Serialize)]
struct RuleConfig {
    include_path_comparisons: bool,
}

fn dylint_toml(include_path_comparisons: bool) -> String {
    let config = RuleConfig {
        include_path_comparisons,
    };
    let table: BTreeMap<&str, RuleConfig> = [(LINT_NAME, config)].into_iter().collect();
    toml::to_string(&table).expect("serialise rule config as dylint.toml")
}

/// A path measured against a wrapped literal, which the knob reports
/// and the default leaves alone.
const LIB_WITH_PATH_COMPARISON: &str = text_block_fnl! {
    "use std::path::Path;"
    ""
    "pub fn chosen(path: &Path) -> bool {"
    r#"    path == Path::new("a/b")"#
    "}"
};

/// A manifest carrying the one thing the generated fixture manifest
/// does not, which is why this fixture writes its own: a
/// `rust-version` for the version gate to read. The package name is
/// the caller's, since cargo fingerprints the build by the manifest's
/// and two fixtures of one name share that fingerprint.
fn manifest(package_name: &str, rust_version: &str) -> String {
    text_block_fnl! {
        "[package]"
        r#"name = "{package_name}""#
        r#"version = "0.0.0""#
        r#"edition = "2024""#
        r#"rust-version = "{rust_version}""#
        ""
        "[lib]"
        r#"path = "src/lib.rs""#
        ""
        "# Declared empty so cargo does not enroll the fixture into the"
        "# perfectionist workspace it is nested inside."
        "[workspace]"
    }
    .replace("{package_name}", package_name)
    .replace("{rust_version}", rust_version)
}

fn run_with_rust_version(package_name: &str, rust_version: &str) -> String {
    let (_temp, stderr, success) = run_project_with_config(
        package_name,
        cargo_manifest_dir(),
        &shared_target_dir(),
        &[
            ("Cargo.toml", &manifest(package_name, rust_version)),
            ("src/lib.rs", LIB_WITH_PATH_COMPARISON),
        ],
        &dylint_toml(true),
    );
    assert!(success, "`cargo dylint` failed; stderr was:\n{stderr}");
    stderr
}

fn reported(stderr: &str) -> bool {
    stderr.contains("converts a value this comparison already accepts")
}

#[test]
fn the_knob_reports_a_path_against_a_wrapped_literal() {
    _utils::ConfiguredUiTest::builder()
        .library_name(env!("CARGO_PKG_NAME"))
        .manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .src_base("ui-toml/conversion_for_accepting_position/path_comparisons")
        .dylint_toml(dylint_toml(true))
        .run();
}

/// `Path` gained its comparison against `str` in 1.91, so a crate
/// declaring less than that cannot take the rewrite the knob asks for.
#[test]
fn a_rust_version_below_the_comparison_declines_the_knob() {
    let stderr = run_with_rust_version("fixture_cfap_old", "1.90");
    assert!(
        !reported(&stderr),
        "expected no report under `rust-version = \"1.90\"`; stderr was:\n{stderr}",
    );
}

#[test]
fn a_rust_version_at_the_comparison_takes_the_knob() {
    let stderr = run_with_rust_version("fixture_cfap_new", "1.91");
    assert!(
        reported(&stderr),
        "expected a report under `rust-version = \"1.91\"`; stderr was:\n{stderr}",
    );
}
