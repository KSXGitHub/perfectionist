use super::{BUILTIN_TYPES, collect_referenced_idents, find_type_doc, toml_type_label};
use crate::extract::shared::SharedTypes;
use quote::ToTokens;
use std::collections::BTreeSet;
use syn::Type;

fn parse_type(source: &str) -> Type {
    syn::parse_str(source).expect("test input should parse as a syn::Type")
}

fn no_shared() -> SharedTypes {
    SharedTypes::default()
}

#[test]
fn toml_type_label_primitives() {
    let shared = no_shared();
    assert_eq!(
        toml_type_label(&parse_type("bool"), &shared).as_deref(),
        Ok("boolean"),
    );
    assert_eq!(
        toml_type_label(&parse_type("usize"), &shared).as_deref(),
        Ok("unsigned integer"),
    );
    assert_eq!(
        toml_type_label(&parse_type("i32"), &shared).as_deref(),
        Ok("integer"),
    );
    assert_eq!(
        toml_type_label(&parse_type("NonZeroUsize"), &shared).as_deref(),
        Ok("non-zero unsigned integer"),
    );
    assert_eq!(
        toml_type_label(&parse_type("NonZeroU32"), &shared).as_deref(),
        Ok("non-zero unsigned integer"),
    );
    assert_eq!(
        toml_type_label(&parse_type("NonZeroIsize"), &shared).as_deref(),
        Ok("non-zero integer"),
    );
    assert_eq!(
        toml_type_label(&parse_type("NonZeroI64"), &shared).as_deref(),
        Ok("non-zero integer"),
    );
    assert_eq!(
        toml_type_label(&parse_type("f64"), &shared).as_deref(),
        Ok("float"),
    );
    assert_eq!(
        toml_type_label(&parse_type("String"), &shared).as_deref(),
        Ok("string"),
    );
    assert_eq!(
        toml_type_label(&parse_type("char"), &shared).as_deref(),
        Ok("single-character string"),
    );
}

#[test]
fn toml_type_label_arrays_and_maps() {
    let shared = no_shared();
    assert_eq!(
        toml_type_label(&parse_type("Vec<char>"), &shared).as_deref(),
        Ok("[single-character string]"),
    );
    assert_eq!(
        toml_type_label(&parse_type("Vec<Vec<u8>>"), &shared).as_deref(),
        Ok("[[unsigned integer]]"),
    );
    assert_eq!(
        toml_type_label(&parse_type("HashMap<String, usize>"), &shared).as_deref(),
        Ok("table of unsigned integer"),
    );
}

#[test]
fn toml_type_label_transparent_wrappers() {
    let shared = no_shared();
    assert_eq!(
        toml_type_label(&parse_type("Option<String>"), &shared).as_deref(),
        Ok("string"),
    );
    assert_eq!(
        toml_type_label(&parse_type("Box<usize>"), &shared).as_deref(),
        Ok("unsigned integer"),
    );
    assert_eq!(
        toml_type_label(&parse_type("Arc<Vec<String>>"), &shared).as_deref(),
        Ok("[string]"),
    );
}

#[test]
fn toml_type_label_qualified_paths_use_last_segment() {
    let shared = no_shared();
    assert_eq!(
        toml_type_label(&parse_type("std::vec::Vec<String>"), &shared).as_deref(),
        Ok("[string]"),
    );
    assert_eq!(
        toml_type_label(&parse_type("alloc::string::String"), &shared).as_deref(),
        Ok("string"),
    );
}

/// Project-local enums/structs surface verbatim; readers
/// follow them to the per-rule Types subsection.
#[test]
fn toml_type_label_custom_idents_pass_through() {
    let shared = no_shared();
    assert_eq!(
        toml_type_label(&parse_type("Scope"), &shared).as_deref(),
        Ok("Scope"),
    );
    assert_eq!(
        toml_type_label(&parse_type("Vec<Scope>"), &shared).as_deref(),
        Ok("[Scope]"),
    );
}

#[test]
fn toml_type_label_shared_newtype_uses_definition_label() {
    let tmp = std::env::temp_dir().join(format!(
        "perfectionist-gen-docs-ty-shared-{}",
        std::process::id(),
    ));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(
        tmp.join("ascii_letter.rs"),
        r#"
            pub(crate) const TOML_LABEL: &str = "single-letter string";

            pub(crate) struct AsciiLetter(char);
        "#,
    )
    .unwrap();
    let shared = SharedTypes::discover(&tmp).unwrap();
    assert_eq!(
        toml_type_label(&parse_type("AsciiLetter"), &shared).as_deref(),
        Ok("single-letter string"),
    );
    assert_eq!(
        toml_type_label(&parse_type("Vec<AsciiLetter>"), &shared).as_deref(),
        Ok("[single-letter string]"),
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

#[test]
fn collect_referenced_idents_skips_builtins_and_keeps_order() {
    let ty = parse_type("HashMap<String, Vec<Scope>>");
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    collect_referenced_idents(&ty, &mut out, &mut seen, &no_shared());
    assert_eq!(out, vec!["Scope".to_owned()]);
}

/// `std` and `vec` would have been picked up by the old
/// every-segment walk; the current behaviour drops them.
#[test]
fn collect_referenced_idents_inspects_only_last_segment() {
    let ty = parse_type("std::vec::Vec<my_crate::Inner>");
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    collect_referenced_idents(&ty, &mut out, &mut seen, &no_shared());
    assert_eq!(out, vec!["Inner".to_owned()]);
}

#[test]
fn collect_referenced_idents_skips_shared_newtypes() {
    let tmp = std::env::temp_dir().join(format!(
        "perfectionist-gen-docs-ty-shared-collect-{}",
        std::process::id(),
    ));
    let _ = std::fs::remove_dir_all(&tmp);
    std::fs::create_dir_all(&tmp).unwrap();
    std::fs::write(
        tmp.join("ascii_letter.rs"),
        r#"
            pub(crate) const TOML_LABEL: &str = "single-letter string";
            pub(crate) struct AsciiLetter(char);
        "#,
    )
    .unwrap();
    let shared = SharedTypes::discover(&tmp).unwrap();
    let ty = parse_type("Vec<AsciiLetter>");
    let mut out = Vec::new();
    let mut seen = BTreeSet::new();
    collect_referenced_idents(&ty, &mut out, &mut seen, &shared);
    assert!(
        out.is_empty(),
        "shared newtypes should be skipped, got: {out:?}",
    );
    let _ = std::fs::remove_dir_all(&tmp);
}

/// Coverage contract: every name in BUILTIN_TYPES must have
/// a matching arm in [`toml_type_label`], otherwise the
/// renderer would drop the name from the Types section
/// (because `is_builtin_type` returns true) AND emit it
/// verbatim as a Rust identifier in the field-type column.
///
/// The `Config` entry is exempt. It's on the builtin list
/// purely to prevent self-referential lookup loops, and has
/// no user-facing label form.
///
/// Generic types need a concrete instantiation to exercise
/// the arm, since a bare `Option` with no inner type has no
/// label. `bool` is harmless filler.
#[test]
fn builtin_types_all_map_to_toml_label() {
    let shared = no_shared();
    for &name in BUILTIN_TYPES {
        if name == "Config" {
            continue;
        }
        let source = match name {
            "Vec" | "HashSet" | "BTreeSet" | "VecDeque" | "LinkedList" | "Option" | "Box"
            | "Rc" | "Arc" | "Cow" => format!("{name}<bool>"),
            "HashMap" | "BTreeMap" => format!("{name}<String, bool>"),
            _ => name.to_owned(),
        };
        let label = toml_type_label(&parse_type(&source), &shared).unwrap();
        assert_ne!(
            label, name,
            "builtin `{name}` is missing a `toml_type_label` arm \
             (rendered `{source}` as `{label}`); either add one \
             or remove the entry from BUILTIN_TYPES",
        );
    }
}

/// A TOML author writes a TOML value, and Rust syntax does not say
/// which, so a type with no TOML label is refused rather than shown as
/// written.
#[test]
fn toml_type_label_rejects_a_type_it_cannot_label() {
    let shared = no_shared();
    assert_eq!(
        toml_type_label(&parse_type("(u8, u8)"), &shared),
        Err("the type `(u8 , u8)` has no TOML label".to_owned()),
    );
    assert_eq!(
        toml_type_label(&parse_type("Vec<(u8, u8)>"), &shared),
        Err("the type `(u8 , u8)` has no TOML label".to_owned()),
    );
}

/// A container or wrapper names its label after its type argument, so
/// one written without it has no label.
#[test]
fn toml_type_label_rejects_a_missing_type_argument() {
    let shared = no_shared();
    for source in ["Vec", "HashMap<String>", "Option", "Box"] {
        assert_eq!(
            toml_type_label(&parse_type(source), &shared),
            Err(format!(
                "the type `{}` has no TOML label",
                parse_type(source).to_token_stream()
            )),
        );
    }
}

/// The error [`find_type_doc`] returns for `ident` in `source`.
fn type_doc_error(source: &str, ident: &str) -> String {
    let file = syn::parse_file(source).unwrap();
    find_type_doc(&file, ident, &no_shared())
        .err()
        .expect("the type should be refused")
}

/// The renderers describe a type by listing its variants or fields, so
/// a type with none would be shown with an empty description.
#[test]
fn find_type_doc_rejects_a_type_with_nothing_to_list() {
    assert_eq!(
        type_doc_error("enum Mode {}", "Mode"),
        "the enum `Mode` has no variants",
    );
    assert_eq!(
        type_doc_error("struct Limits {}", "Limits"),
        "the struct `Limits` has no fields",
    );
    assert_eq!(
        type_doc_error("struct Limits(u8);", "Limits"),
        "the struct `Limits` has no named fields",
    );
    assert_eq!(
        type_doc_error("struct Limits;", "Limits"),
        "the struct `Limits` has no named fields",
    );
}
