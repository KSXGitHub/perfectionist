use super::SharedTypes;
use std::fs;
use std::path::{Path, PathBuf};

/// Allocate a fresh temp directory unique across both processes
/// and across tests in the same binary, matching the helper in
/// `extract.rs`'s own tests.
fn tempdir(label: &str) -> PathBuf {
    static COUNTER: core::sync::atomic::AtomicU64 = core::sync::atomic::AtomicU64::new(0);
    let seq = COUNTER.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
    let base = std::env::temp_dir().join(format!(
        "perfectionist-gen-docs-shared-{label}-{}-{seq}",
        std::process::id(),
    ));
    let _ = fs::remove_dir_all(&base);
    fs::create_dir_all(&base).unwrap();
    base
}

#[test]
fn discover_picks_up_struct_and_label_pair() {
    let base = tempdir("happy-path");
    fs::write(
        base.join("ascii_letter.rs"),
        r#"
            pub(crate) const TOML_LABEL: &str = "single-letter string";

            #[derive(serde::Deserialize)]
            pub(crate) struct AsciiLetter(char);
        "#,
    )
    .unwrap();
    let shared = SharedTypes::discover(&base).unwrap();
    assert_eq!(
        shared.label_for("AsciiLetter"),
        Some("single-letter string"),
    );
    assert!(shared.contains("AsciiLetter"));
    assert_eq!(shared.label_for("Unrelated"), None);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn discover_skips_files_with_no_toml_label_constant() {
    let base = tempdir("no-label");
    fs::write(
        base.join("common.rs"),
        r#"
            struct One;
            struct Two;
        "#,
    )
    .unwrap();
    let shared = SharedTypes::discover(&base).unwrap();
    assert!(shared.label_for("One").is_none());
    assert!(shared.label_for("Two").is_none());
    let _ = fs::remove_dir_all(&base);
}

/// With several structs beside it, which one the label is for cannot be
/// told.
#[test]
fn discover_rejects_a_label_beside_several_structs() {
    let base = tempdir("ambiguous");
    let path = base.join("mixed.rs");
    fs::write(
        &path,
        r#"
            pub(crate) const TOML_LABEL: &str = "demo label";

            struct One;
            struct Two;
        "#,
    )
    .unwrap();
    assert_eq!(
        discover_error(&base),
        format!(
            "{}: `TOML_LABEL` labels the one struct beside it, but the file declares 2",
            path.display(),
        ),
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn discover_rejects_a_label_that_is_not_a_literal() {
    let base = tempdir("not-literal");
    let path = base.join("letter.rs");
    fs::write(
        &path,
        r#"
            pub(crate) const TOML_LABEL: &str = concat!("single-letter", " string");

            pub(crate) struct AsciiLetter(char);
        "#,
    )
    .unwrap();
    assert_eq!(
        discover_error(&base),
        format!("{}: `TOML_LABEL` is not a string literal", path.display()),
    );
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn discover_rejects_a_file_it_cannot_parse() {
    let base = tempdir("unparsable");
    fs::write(base.join("broken.rs"), "fn {").unwrap();
    assert!(discover_error(&base).starts_with("failed to parse "));
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn discover_rejects_a_missing_src_dir() {
    let error = discover_error(Path::new("/nonexistent/path/that/does/not/exist"));
    assert!(
        error.starts_with("failed to read /nonexistent/path/that/does/not/exist: "),
        "got: {error}",
    );
}

/// The error [`SharedTypes::discover`] returns for `src_dir`.
fn discover_error(src_dir: &Path) -> String {
    SharedTypes::discover(src_dir).expect_err("the directory should be refused")
}
