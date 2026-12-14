//! The `map_or_default` rewrite is gated on the linted crate's
//! `rust-version`, and only a real Cargo project carries one. The
//! `ui/` sweep compiles its fixtures without cargo, which leaves
//! `CARGO_PKG_RUST_VERSION` unset and `Msrv` answering for every
//! release, so the fallback is unreachable there however the gate is
//! written.
//!
//! These materialise a project either side of the release
//! `map_or_default` arrived in. Together they pin the version itself:
//! one says the rewrite is withheld below it, the other that it is
//! offered at it, so moving the constant either way turns one of them
//! red.

pub mod _utils;

use _utils::{
    Inheritable, cargo_manifest_dir, fixture_cargo_toml, run_project_with_sources,
    shared_target_dir,
};
use pipe_trait::Pipe;
use text_block_macros::text_block_fnl;

/// The release `Option::map_or_default` and `Result::map_or_default`
/// stabilised in, which the rules carry as a constant of their own.
const ARRIVED: &str = "1.99";

/// A release old enough to predate [`ARRIVED`] and new enough for the
/// edition the fixture declares.
const PREDATES: &str = "1.85";

/// The text of the rewrite. `unwrap_or_default` is a different string,
/// so the help text the gate falls back to does not match this one.
const REWRITE: &str = "map_or_default(";

/// The help text the gate falls back to.
const HELP: &str = "the default is the mapped type's own: `map(...).unwrap_or_default()`";

/// One call per rule, each with the default that earns the rewrite
/// where the crate is new enough. Neither is a default
/// `exempt_simple_default` takes: `Default::default()` is a call, and
/// `|| 0` is a closure.
const SOURCE: &str = text_block_fnl! {
    r##"#![allow(dead_code, reason = "fixture")]"##
    ""
    "pub fn value_default(width: Option<u32>) -> u32 {"
    "    width.map_or(Default::default(), |width| width + 1)"
    "}"
    ""
    "pub fn closure_default(width: Option<u32>) -> u32 {"
    "    width.map_or_else(|| 0, |width| width + 1)"
    "}"
};

/// Lint [`SOURCE`] as a crate pinned to `rust_version` and hand back
/// the diagnostics.
fn lint_at(package_name: &str, rust_version: &str) -> String {
    let rust_version = rust_version.to_owned().pipe(Inheritable::Set).pipe(Some);
    let manifest = fixture_cargo_toml(package_name, |mut manifest| {
        manifest
            .package
            .as_mut()
            .expect("the generated manifest carries a package")
            .rust_version = rust_version;
        manifest
    });
    let (_temp, stderr, success) = run_project_with_sources(
        package_name,
        cargo_manifest_dir(),
        &shared_target_dir(),
        &[("Cargo.toml", &manifest), ("src/lib.rs", SOURCE)],
    );
    assert!(success, "`cargo dylint` failed; stderr was:\n{stderr}");
    // Both rules have to reach their call at all, or what the
    // assertions below find or miss says nothing about the gate.
    for lint in ["perfectionist::map_or", "perfectionist::map_or_else"] {
        assert!(
            stderr.contains(lint),
            "expected `{lint}` to flag its call; stderr was:\n{stderr}",
        );
    }
    stderr
}

#[test]
fn a_crate_predating_map_or_default_is_offered_the_help_text() {
    let stderr = lint_at("map_or_msrv_predates", PREDATES);
    assert!(
        !stderr.contains(REWRITE),
        "a crate pinned to {PREDATES} was offered `{REWRITE}`, which it cannot compile; \
         stderr was:\n{stderr}",
    );
    assert!(
        stderr.contains(HELP),
        "expected the help text the gate falls back to; stderr was:\n{stderr}",
    );
}

#[test]
fn a_crate_at_the_release_map_or_default_arrived_in_is_offered_the_rewrite() {
    let stderr = lint_at("map_or_msrv_arrived", ARRIVED);
    assert!(
        stderr.contains(REWRITE),
        "a crate pinned to {ARRIVED} was withheld `{REWRITE}`, which it can compile; \
         stderr was:\n{stderr}",
    );
    assert!(
        !stderr.contains(HELP),
        "expected the rewrite rather than the help text the gate falls back to; \
         stderr was:\n{stderr}",
    );
}
