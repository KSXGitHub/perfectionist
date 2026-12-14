use super::{collect_rules, rule_from_file};
use crate::extract::shared::SharedTypes;
use crate::model::DefaultState;
use std::fs;
use std::path::{Path, PathBuf};

/// Allocate a fresh temp directory unique across both processes
/// (cargo's test harness forks per binary) and across tests in
/// the same binary (the atomic counter handles concurrent runs
/// and any label collision). Mirrors the helper in
/// `check_md.rs`'s test module; kept local so the two test
/// modules stay self-contained.
fn tempdir(label: &str) -> PathBuf {
    static COUNTER: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
    let seq = COUNTER.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    let base = std::env::temp_dir().join(format!(
        "perfectionist-gen-docs-extract-{label}-{}-{seq}",
        std::process::id(),
    ));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    base
}

/// Directory-module rules keep `CONFIG_KEY` and `Config` in
/// `<rule>/config.rs`. Merging the submodule items into the
/// parent file is what lets [`extract_config`] find them; this
/// pins the behaviour so the bug that sent
/// `unicode_ellipsis_in_panic_messages` to "Configuration: none."
/// can't silently come back.
#[test]
fn collect_rules_finds_config_in_submodule_file() {
    // Nested so `rules_dir.parent()` is an empty stand-in `src/`,
    // not the shared temp root that `collect_rules` would scan.
    let base = tempdir("merge-submodule");
    let rules_dir = base.join("rules");
    fs::create_dir_all(&rules_dir).unwrap();
    let parent_path = rules_dir.join("demo_rule.rs");
    fs::write(
        &parent_path,
        r#"
            use rustc_session::declare_tool_lint;

            mod config;

            declare_tool_lint! {
                /// ### What it does
                /// Demo.
                pub perfectionist::DEMO_RULE,
                Warn,
                "demo description"
            }

            impl Register for rule::DemoRule {
                const DEFAULT_STATE: DefaultState = DefaultState::Active;
            }
        "#,
    )
    .unwrap();
    let submodule_dir = rules_dir.join("demo_rule");
    fs::create_dir_all(&submodule_dir).unwrap();
    fs::write(
        submodule_dir.join("config.rs"),
        r#"
            const CONFIG_KEY: &str = "perfectionist::demo_rule";

            #[derive(serde::Deserialize)]
            #[serde(default, rename_all = "snake_case")]
            struct Config {
                /// Demo knob.
                knob: bool,
            }
        "#,
    )
    .unwrap();

    let rules = collect_rules(&rules_dir);
    assert_eq!(rules.len(), 1, "exactly one rule should be discovered");
    let config = &rules[0].config;
    assert_eq!(config.key, "perfectionist::demo_rule");
    let names: Vec<&str> = config.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, vec!["knob"]);

    let _ = fs::remove_dir_all(&base);
}

/// The default-state axis lives in the rule's `Register` impl, so
/// reading it means walking an associated const rather than a
/// module-level one. Miss that and every off-by-default rule renders
/// as shipping on.
#[test]
fn collect_rules_reads_default_state_from_the_register_impl() {
    let base = tempdir("impl-default-state");
    let rules_dir = base.join("rules");
    fs::create_dir_all(&rules_dir).unwrap();
    fs::write(
        rules_dir.join("demo_rule.rs"),
        r#"
            use rustc_session::declare_tool_lint;

            declare_tool_lint! {
                /// ### What it does
                /// Demo.
                pub perfectionist::DEMO_RULE,
                Warn,
                "demo description"
            }

            const CONFIG_KEY: &str = "perfectionist::demo_rule";

            #[derive(serde::Deserialize)]
            #[serde(default, rename_all = "snake_case")]
            struct Config {
                /// Demo knob.
                knob: bool,
            }

            impl Register for rule::DemoRule {
                const DEFAULT_STATE: DefaultState = DefaultState::Inactive;

                fn register_lint(lint_store: &mut LintStore) {}

                fn register_pass(lint_store: &mut LintStore) {}
            }
        "#,
    )
    .unwrap();

    let rules = collect_rules(&rules_dir);
    assert_eq!(rules.len(), 1, "exactly one rule should be discovered");
    assert!(
        matches!(rules[0].default_state, DefaultState::Inactive),
        "default state should come from the impl, got {:?}",
        rules[0].default_state,
    );

    let _ = fs::remove_dir_all(&base);
}

/// A complete rule source: `doc` is the `declare_tool_lint!` doc comment
/// and `rest` follows the macro.
fn rule_source(doc: &str, rest: &str) -> String {
    format!(
        r#"
            declare_tool_lint! {{
                {doc}
                pub perfectionist::DEMO_RULE,
                Warn,
                "demo description"
            }}

            const CONFIG_KEY: &str = "perfectionist::demo_rule";

            /// The rule has no configuration knobs. Not dead code: reading it with
            /// `config_or_default` rejects a mistyped key in the rule's `dylint.toml`
            /// table, and gen-docs needs the struct for `Configuration: none.`
            struct Config {{}}

            {rest}
        "#,
    )
}

const DEFAULT_STATE_IMPL: &str = r#"
    impl Register for rule::DemoRule {
        const DEFAULT_STATE: DefaultState = DefaultState::Active;
    }
"#;

/// The error [`rule_from_file`] returns for `source`, read as a rule
/// file at `source_path`.
fn rule_error(source_path: &Path, source: &str) -> String {
    let file = syn::parse_file(source).unwrap();
    rule_from_file(source_path, file, &SharedTypes::default())
        .err()
        .expect("the rule should be refused")
}

#[test]
fn rule_from_file_accepts_a_complete_rule() {
    let source = rule_source("/// Demo.", DEFAULT_STATE_IMPL);
    let file = syn::parse_file(&source).unwrap();
    let rule = rule_from_file(Path::new("demo_rule.rs"), file, &SharedTypes::default())
        .unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(rule.namespaced, "perfectionist::demo_rule");
    assert_eq!(rule.doc_markdown, "Demo.");
}

/// Every `.rs` file directly in `src/rules/` declares one rule, so a
/// file with none would drop a rule from the docs without a word.
#[test]
fn rule_from_file_rejects_a_file_without_a_declaration() {
    let error = rule_error(Path::new("demo_rule.rs"), DEFAULT_STATE_IMPL);
    assert!(
        error.starts_with("has no `declare_tool_lint!`"),
        "got: {error}",
    );
}

/// Every lint in one file would be documented with that file's one
/// `Config`.
#[test]
fn rule_from_file_rejects_a_file_with_several_declarations() {
    let source = format!(
        "{}\n{}",
        rule_source("/// Demo.", DEFAULT_STATE_IMPL),
        r#"
            declare_tool_lint! {
                /// Other.
                pub perfectionist::OTHER,
                Warn,
                "other"
            }
        "#,
    );
    let error = rule_error(Path::new("demo_rule.rs"), &source);
    assert!(
        error.starts_with("has 2 `declare_tool_lint!` invocations"),
        "got: {error}",
    );
}

/// Both renderers print the doc comment as the rule's description.
#[test]
fn rule_from_file_rejects_a_rule_without_a_doc_comment() {
    let error = rule_error(
        Path::new("demo_rule.rs"),
        &rule_source("", DEFAULT_STATE_IMPL),
    );
    assert!(
        error.starts_with("the `declare_tool_lint!` has no doc comment"),
        "got: {error}",
    );
}

/// A stand-in that states no `DEFAULT_STATE` would be documented as on
/// whatever it registers as.
#[test]
fn rule_from_file_rejects_a_rule_without_a_default_state() {
    let error = rule_error(Path::new("demo_rule.rs"), &rule_source("/// Demo.", ""));
    assert!(
        error.starts_with("declares no `DEFAULT_STATE`"),
        "got: {error}",
    );
}

/// Skipping a submodule file it cannot parse could drop the rule's
/// `Config` from the docs.
#[test]
fn rule_from_file_rejects_a_submodule_it_cannot_parse() {
    let base = tempdir("broken-submodule");
    let source_path = base.join("demo_rule.rs");
    let submodule_dir = base.join("demo_rule");
    fs::create_dir_all(&submodule_dir).unwrap();
    let broken = submodule_dir.join("config.rs");
    fs::write(&broken, "fn {").unwrap();
    let error = rule_error(&source_path, &rule_source("/// Demo.", DEFAULT_STATE_IMPL));
    let expected = format!("failed to parse {}: ", broken.display());
    assert!(error.starts_with(&expected), "got: {error}");
    let _ = fs::remove_dir_all(&base);
}
