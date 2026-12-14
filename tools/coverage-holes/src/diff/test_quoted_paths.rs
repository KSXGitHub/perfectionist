//! The C-style quoting git writes a path in.

use super::take_quoted;

#[test]
fn quoted_path_escapes() {
    let take = |input| take_quoted(input).map(|(path, rest)| (path.into_bytes(), rest));
    assert_eq!(
        take(r#""a\a\b\t\n\v\f\r\"\\z" rest"#),
        Some((b"a\x07\x08\t\n\x0b\x0c\r\"\\z".to_vec(), " rest")),
    );
    assert_eq!(
        take(r#""\303\274\001\177""#),
        Some(("ü\x01\x7f".as_bytes().to_vec(), "")),
    );
    assert_eq!(take(r#""""#), Some((Vec::new(), "")));
    assert_eq!(take(r#""ünï""#), Some(("ünï".as_bytes().to_vec(), "")));
    for malformed in [
        r#"no quote"#,
        r#""unterminated"#,
        r#""\q""#,
        r#""\400""#,
        r#""\12""#,
        r#""\18a""#,
        r#""\+12""#,
        r#""\"#,
    ] {
        assert_eq!(take(malformed), None, "{malformed:?}");
    }
}

/// A byte that is not UTF-8 on its own, such as half of a character,
/// becomes U+FFFD rather than failing the parse.
#[test]
fn quoted_path_outside_utf8_replaced() {
    assert_eq!(
        take_quoted(r#""a\303""#).map(|(path, rest)| (path, rest.to_owned())),
        Some(("a�".to_owned(), String::new())),
    );
}
