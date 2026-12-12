use super::{
    EMPTY_CONFIG_DOC, UndocumentedConfig, UndocumentedItem, check_config_documented, extract_config,
};
use crate::extract::shared::SharedTypes;
use crate::model::Optionality;
use core::fmt::Write as _;
use std::path::Path;

/// A `Config` without a container `#[serde(default)]` makes a
/// non-`Option`, non-defaulted field required, the signal for a
/// mandatory direction field. `Option` fields and defaulted
/// fields stay optional.
#[test]
fn required_field_is_detected_syntactically() {
    let source = r#"
        const CONFIG_KEY: &str = "perfectionist::demo";

        #[derive(serde::Deserialize)]
        #[serde(deny_unknown_fields, rename_all = "snake_case")]
        struct Config {
            style: Style,
            maybe: Option<Style>,
            #[serde(default)]
            with_default: Style,
        }
    "#;
    let file = syn::parse_file(source).unwrap();
    let config = extract_config(&file, &SharedTypes::default()).unwrap();
    let optionality: Vec<(&str, Optionality)> = config
        .fields
        .iter()
        .map(|f| (f.name.as_str(), f.optionality))
        .collect();
    assert_eq!(
        optionality,
        vec![
            ("style", Optionality::Mandatory),
            ("maybe", Optionality::Optional),
            ("with_default", Optionality::Optional),
        ],
    );
}

/// With a container `#[serde(default)]`, even a non-`Option`
/// field is optional (filled from the struct's default).
#[test]
fn container_default_makes_all_fields_optional() {
    let source = r#"
        const CONFIG_KEY: &str = "perfectionist::demo";

        #[derive(Default, serde::Deserialize)]
        #[serde(default, rename_all = "snake_case")]
        struct Config {
            count: usize,
        }
    "#;
    let file = syn::parse_file(source).unwrap();
    let config = extract_config(&file, &SharedTypes::default()).unwrap();
    assert_eq!(config.fields[0].optionality, Optionality::Optional);
}

/// `#[serde(rename = "...")]` on a `Config` field surfaces as
/// the TOML key rather than the Rust identifier.
#[test]
fn config_field_honours_serde_rename() {
    let source = r#"
        const CONFIG_KEY: &str = "perfectionist::demo";

        #[derive(serde::Deserialize)]
        #[serde(default, rename_all = "snake_case")]
        struct Config {
            #[serde(rename = "renamed-key")]
            rust_name: bool,
            plain_name: usize,
        }
    "#;
    let file = syn::parse_file(source).unwrap();
    let config = extract_config(&file, &SharedTypes::default()).unwrap();
    let names: Vec<&str> = config.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, vec!["renamed-key", "plain_name"]);
}

/// `rename_all = "kebab-case"` on the Config struct should
/// surface every Rust field's snake-case identifier with
/// dashes. A per-field `#[serde(rename)]` still wins.
#[test]
fn config_field_honours_struct_rename_all() {
    let source = r#"
        const CONFIG_KEY: &str = "perfectionist::demo";

        #[derive(serde::Deserialize)]
        #[serde(default, rename_all = "kebab-case")]
        struct Config {
            also_flag: bool,
            some_other_key: usize,
            #[serde(rename = "explicit")]
            overridden: bool,
        }
    "#;
    let file = syn::parse_file(source).unwrap();
    let config = extract_config(&file, &SharedTypes::default()).unwrap();
    let names: Vec<&str> = config.fields.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, vec!["also-flag", "some-other-key", "explicit"]);
}

/// The error [`extract_config`] returns for `file`.
fn config_error(file: &syn::File) -> String {
    extract_config(file, &SharedTypes::default())
        .err()
        .expect("the configuration should be refused")
}

/// A rule file that declares neither `CONFIG_KEY` nor `Config`
/// is a convention violation: "no configuration" must be spelt
/// as an empty `Config {}`, never as an absent pair. The
/// extractor refuses it so a doc regeneration catches it instead of
/// silently dropping the configuration section.
#[test]
fn extract_config_rejects_a_rule_with_no_config() {
    let source = "pub struct SomeRule;";
    let file = syn::parse_file(source).unwrap();
    assert!(config_error(&file).contains("must declare both"));
}

/// Declaring `CONFIG_KEY` without a `Config` struct is the
/// usual shape of an author having dropped one half; reject it.
#[test]
fn extract_config_rejects_a_half_defined_config_key_only() {
    let source = r#"const CONFIG_KEY: &str = "perfectionist::demo";"#;
    let file = syn::parse_file(source).unwrap();
    assert!(config_error(&file).contains("no `Config` struct"));
}

#[test]
fn extract_config_rejects_a_half_defined_struct_only() {
    let source = "struct Config {}";
    let file = syn::parse_file(source).unwrap();
    assert!(config_error(&file).contains("no `CONFIG_KEY` const"));
}

/// A unit `Config` has no fields to list, and an empty `Config {}` is
/// how a rule says it has none.
#[test]
fn extract_config_rejects_a_config_without_named_fields() {
    let source = r#"
        const CONFIG_KEY: &str = "perfectionist::demo";
        struct Config;
    "#;
    let file = syn::parse_file(source).unwrap();
    assert!(config_error(&file).contains("`Config` has no named fields"));
}

/// A rule source whose `Config` carries `doc` as its doc comment
/// and `body` as its field list. Callers pass [`EMPTY_CONFIG_DOC`]
/// rather than restating it, so the tests cannot drift from it.
fn config_source(doc: &str, body: &str) -> String {
    let mut source = String::new();
    let _ = writeln!(source, r#"const CONFIG_KEY: &str = "perfectionist::demo";"#);
    for line in doc.lines() {
        let _ = writeln!(source, "/// {line}");
    }
    let _ = writeln!(source, "struct Config {body}");
    source
}

#[test]
fn empty_config_accepts_the_fixed_doc_comment() {
    let source = config_source(EMPTY_CONFIG_DOC, "{}");
    let file = syn::parse_file(&source).unwrap();
    let config = extract_config(&file, &SharedTypes::default()).unwrap();
    assert!(config.fields.is_empty());
}

/// The shape this guard exists to stop: a knob-less rule
/// explaining its empty `Config` in its own words.
#[test]
fn empty_config_rejects_a_bespoke_doc_comment() {
    let source = config_source(
        "Configuration is reserved for future knobs; the lint has none.",
        "{}",
    );
    let file = syn::parse_file(&source).unwrap();
    assert!(config_error(&file).contains("fixed text, verbatim"));
}

/// Appending does not stop the text claiming the rule has no
/// knobs, which is why the check is `starts_with`, not `==`.
#[test]
fn configured_config_rejects_the_knob_less_doc_comment_with_additions() {
    let doc = format!("{EMPTY_CONFIG_DOC}\nThe knob below picks the flavour.");
    let source = config_source(&doc, "{ count: usize }");
    let file = syn::parse_file(&source).unwrap();
    assert!(config_error(&file).contains("still carries the knob-less"));
}

/// A rule that gained a knob while its `Config` doc went on saying
/// it has none.
#[test]
fn configured_config_rejects_the_knob_less_doc_comment() {
    let source = config_source(EMPTY_CONFIG_DOC, "{ count: usize }");
    let file = syn::parse_file(&source).unwrap();
    assert!(config_error(&file).contains("still carries the knob-less"));
}

/// A `Config` whose fields, and the variants and fields of the
/// project-local enum and struct they reach, all carry a doc comment.
/// `Config`, `Mode` and `Limits` themselves carry none, which the
/// extractor accepts.
const DOCUMENTED_CONFIG: &str = include_str!("fixtures/documented_config.rs");

fn check_documented(source: &str) -> Result<(), UndocumentedConfig<'static>> {
    let file = syn::parse_file(source).unwrap();
    let config = extract_config(&file, &SharedTypes::default()).unwrap();
    check_config_documented(Path::new("demo.rs"), &config)
}

fn enum_variant(ty: &str, variant: &str) -> UndocumentedItem {
    UndocumentedItem::EnumVariant {
        ty: ty.to_owned(),
        variant: variant.to_owned(),
    }
}

fn struct_field(ty: &str, field: &str) -> UndocumentedItem {
    UndocumentedItem::StructField {
        ty: ty.to_owned(),
        field: field.to_owned(),
    }
}

#[test]
fn a_fully_documented_configuration_passes() {
    assert_eq!(check_documented(DOCUMENTED_CONFIG), Ok(()));
}

/// With every `///` line removed, each `Config` field, enum variant and
/// struct field is listed, not only the first, so one run lists
/// everything to fix.
#[test]
fn every_undocumented_configuration_item_is_listed() {
    let source = DOCUMENTED_CONFIG
        .lines()
        .filter(|line| !line.trim_start().starts_with("///"))
        .collect::<Vec<_>>()
        .join("\n");
    let expected = UndocumentedConfig {
        source_path: Path::new("demo.rs"),
        items: vec![
            UndocumentedItem::ConfigField("count".to_owned()),
            UndocumentedItem::ConfigField("mode".to_owned()),
            UndocumentedItem::ConfigField("limits".to_owned()),
            enum_variant("Mode", "Fast"),
            enum_variant("Mode", "Slow"),
            struct_field("Limits", "depth"),
        ],
    };
    assert_eq!(check_documented(&source), Err(expected));
}

/// The report `.expect()` prints when a doc comment is missing names the
/// file, then each item on a line of its own.
#[test]
fn the_report_names_the_file_and_each_item() {
    let undocumented = UndocumentedConfig {
        source_path: Path::new("src/rules/demo.rs"),
        items: vec![
            UndocumentedItem::ConfigField("count".to_owned()),
            enum_variant("Mode", "Fast"),
            struct_field("Limits", "depth"),
        ],
    };
    assert_eq!(
        format!("{undocumented:?}"),
        "src/rules/demo.rs\n\
         - `Config` field `count`\n\
         - `Mode` variant `Fast`\n\
         - `Limits` field `depth`\n\
         \n\
         Document what each one means, and for a `Config` field with a \
         default, that default.",
    );
}
