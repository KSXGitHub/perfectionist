//! Tests for `trivial_else_branch`'s configuration.
//!
//! The default-config sweep lives in `ui/trivial_else_branch.rs` and is
//! picked up by `tests/ui.rs`. The `min_then_statements` knob is
//! covered here, by a UI fixture under `ui-toml/trivial_else_branch/`
//! run with a per-rule `dylint.toml`.

pub mod _utils;

use std::collections::BTreeMap;

const LINT_NAME: &str = "perfectionist::trivial_else_branch";

/// Serialisation shim for the rule's `dylint.toml` configuration,
/// which the test crate cannot build from the lint's own private
/// `Config`.
#[derive(Default, serde::Serialize)]
struct RuleConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    min_then_statements: Option<usize>,
}

fn dylint_toml(config: RuleConfig) -> String {
    let table: BTreeMap<&str, RuleConfig> = [(LINT_NAME, config)].into_iter().collect();
    toml::to_string(&table).expect("serialise rule config as dylint.toml")
}

#[test]
fn zero_threshold_reports_every_trivial_else() {
    _utils::ConfiguredUiTest::builder()
        .library_name(env!("CARGO_PKG_NAME"))
        .manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .src_base("ui-toml/trivial_else_branch/zero_threshold")
        .dylint_toml(dylint_toml(RuleConfig {
            min_then_statements: Some(0),
        }))
        .run();
}
