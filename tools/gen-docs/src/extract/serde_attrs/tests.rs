use super::{
    apply_rename_all, doc_attrs_to_markdown, pascal_to_snake, serde_has_default, serde_str_attr,
};
use syn::Attribute;

fn parse_attrs(source: &str) -> Vec<Attribute> {
    let parsed: syn::ItemStruct =
        syn::parse_str(source).expect("test input should parse as an item struct");
    parsed.attrs
}

#[test]
fn pascal_to_snake_basic() {
    assert_eq!(pascal_to_snake("Line"), "line");
    assert_eq!(pascal_to_snake("BlockComment"), "block_comment");
    assert_eq!(pascal_to_snake("XMLParser"), "xml_parser");
    assert_eq!(pascal_to_snake("HTTPServer"), "http_server");
    assert_eq!(pascal_to_snake("URL"), "url");
    assert_eq!(pascal_to_snake("already_snake"), "already_snake");
}

#[test]
fn serde_str_attr_branches() {
    // Picks the value of the requested key.
    let attrs = parse_attrs(r#"#[serde(rename_all = "snake_case")] struct S;"#);
    assert_eq!(
        serde_str_attr(&attrs, "rename_all"),
        Ok(Some("snake_case".to_owned())),
    );
    assert_eq!(serde_str_attr(&attrs, "rename"), Ok(None));

    // Ignores non-`serde` attributes.
    let attrs = parse_attrs(r#"#[derive(Debug)] #[other(rename = "x")] struct S;"#);
    assert_eq!(serde_str_attr(&attrs, "rename"), Ok(None));

    // Mixed Path / NameValue items inside `serde(...)`: the
    // path-form `default` is skipped, the name-value matches.
    let attrs = parse_attrs(r#"#[serde(default, rename = "foo")] struct S;"#);
    assert_eq!(serde_str_attr(&attrs, "rename"), Ok(Some("foo".to_owned())));

    // First match wins when the key appears more than once.
    let attrs = parse_attrs(r#"#[serde(rename = "first")] #[serde(rename = "second")] struct S;"#);
    assert_eq!(
        serde_str_attr(&attrs, "rename"),
        Ok(Some("first".to_owned())),
    );

    // Non-string value is rejected (only `Lit::Str` is accepted).
    let attrs = parse_attrs(r#"#[serde(skip = true)] struct S;"#);
    assert_eq!(serde_str_attr(&attrs, "skip"), Ok(None));
}

#[test]
fn serde_has_default_detects_flag_and_path_forms() {
    // Bare flag.
    let attrs = parse_attrs(r#"#[serde(default, rename_all = "snake_case")] struct S;"#);
    assert_eq!(serde_has_default(&attrs), Ok(true));
    // `default = "path"` form.
    let attrs = parse_attrs(r#"#[serde(default = "make")] struct S;"#);
    assert_eq!(serde_has_default(&attrs), Ok(true));
    // No default directive.
    let attrs =
        parse_attrs(r#"#[serde(deny_unknown_fields, rename_all = "snake_case")] struct S;"#);
    assert_eq!(serde_has_default(&attrs), Ok(false));
    // Non-`serde` attributes are ignored.
    let attrs = parse_attrs(r#"#[other(default)] struct S;"#);
    assert_eq!(serde_has_default(&attrs), Ok(false));
}

#[test]
fn apply_rename_all_covers_serde_styles() {
    assert_eq!(
        apply_rename_all("snake_case", "BlockComment"),
        Ok("block_comment".to_owned()),
    );
    assert_eq!(
        apply_rename_all("SCREAMING_SNAKE_CASE", "BlockComment"),
        Ok("BLOCK_COMMENT".to_owned()),
    );
    assert_eq!(
        apply_rename_all("kebab-case", "BlockComment"),
        Ok("block-comment".to_owned()),
    );
    assert_eq!(
        apply_rename_all("SCREAMING-KEBAB-CASE", "BlockComment"),
        Ok("BLOCK-COMMENT".to_owned()),
    );
    assert_eq!(
        apply_rename_all("PascalCase", "BlockComment"),
        Ok("BlockComment".to_owned()),
    );
    assert_eq!(
        apply_rename_all("camelCase", "BlockComment"),
        Ok("blockComment".to_owned()),
    );
    assert_eq!(
        apply_rename_all("lowercase", "BlockComment"),
        Ok("blockcomment".to_owned()),
    );
    assert_eq!(
        apply_rename_all("UPPERCASE", "BlockComment"),
        Ok("BLOCKCOMMENT".to_owned()),
    );
}

#[test]
fn apply_rename_all_rejects_an_unknown_style() {
    assert_eq!(
        apply_rename_all("Title Case", "BlockComment"),
        Err(
            "unrecognised serde `rename_all` style \"Title Case\"; add an arm \
             for it to gen-docs' `apply_rename_all`"
                .to_owned()
        ),
    );
}

/// A `serde(...)` body that does not parse as meta items might hold
/// the key being looked for, so neither reader can answer.
#[test]
fn serde_readers_reject_an_unparsable_attribute() {
    let attrs = parse_attrs(r#"#[serde("rename")] struct S;"#);
    assert!(serde_str_attr(&attrs, "rename").is_err());
    assert!(serde_has_default(&attrs).is_err());
}

/// `#[doc(hidden)]` carries no text, so it adds no line.
#[test]
fn doc_attrs_to_markdown_joins_the_doc_lines() {
    let attrs = parse_attrs("/// First.\n///\n/// Second.\n#[doc(hidden)]\nstruct S;");
    assert_eq!(
        doc_attrs_to_markdown(&attrs),
        Ok("First.\n\nSecond.".to_owned()),
    );
}

#[test]
fn doc_attrs_to_markdown_rejects_a_value_it_cannot_read() {
    let attrs = parse_attrs(r#"#[doc = include_str!("demo.md")] struct S;"#);
    assert_eq!(
        doc_attrs_to_markdown(&attrs),
        Err(
            r#"the doc comment value `include_str ! ("demo.md")` is not a string literal"#
                .to_owned()
        ),
    );
}
