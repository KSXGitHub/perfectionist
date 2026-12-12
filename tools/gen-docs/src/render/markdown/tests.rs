use super::{find_syntax, lang_class_attr, markdown_to_html, scope_highlight_css};

/// The languages the rule docs tag their fences with.
#[test]
fn find_syntax_finds_the_languages_the_docs_use() {
    assert_eq!(
        find_syntax("rust").map(|syntax| syntax.name.as_str()),
        Some("Rust"),
    );
    assert_eq!(
        find_syntax("toml").map(|syntax| syntax.name.as_str()),
        Some("TOML"),
    );
    assert!(find_syntax("no-such-language").is_none());
}

#[test]
fn lang_class_attr_rejects_a_character_unsafe_in_an_attribute() {
    assert_eq!(
        lang_class_attr("c++").as_deref(),
        Some(r#" class="language-c++""#),
    );
    assert_eq!(lang_class_attr(r#"a"b"#), None);
}

#[test]
fn markdown_to_html_rejects_a_fence_it_cannot_highlight() {
    assert_eq!(
        markdown_to_html("```\nlet x = 1;\n```\n"),
        Err("a code fence has no language tag; rustdoc reads one as \
             Rust, so tag it with its language"
            .to_owned()),
    );
    assert_eq!(
        markdown_to_html("```no-such-language\nx\n```\n"),
        Err("no bundled syntax highlights the code fence language `no-such-language`".to_owned()),
    );
}

#[test]
fn markdown_to_html_highlights_a_tagged_fence() {
    let html = markdown_to_html("```rust,ignore\nlet x = 1;\n```\n").unwrap();
    assert!(
        html.starts_with(r#"<pre><code class="language-rust"><span class="#),
        "got: {html}",
    );
}

/// syntect emits comma-separated compound selectors on the rule's
/// opening line; every part must be prefixed individually, or a
/// bare `scope ` would bind only to the first selector. Comment
/// lines, declarations, and the closing brace pass through.
#[test]
fn scopes_each_selector_in_a_comma_list() {
    let input = "/* c */\n.a, .b .c {\n color: #fff;\n}\n";
    let scoped = scope_highlight_css(input, ":root[x]");
    assert_eq!(
        scoped,
        "/* c */\n:root[x] .a, :root[x] .b .c {\n color: #fff;\n}\n",
    );
}
