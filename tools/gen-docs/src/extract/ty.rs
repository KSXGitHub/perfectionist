//! Type-graph helpers used while extracting a rule's `Config`:
//! translating Rust types to TOML labels for the field
//! table, and discovering which project-local types (enums and
//! structs) those fields reach so the renderer can show their shape.

use crate::extract::serde_attrs::{apply_rename_all, doc_attrs_to_markdown, serde_str_attr};
use crate::extract::shared::SharedTypes;
use crate::model::{EnumVariant, StructField, TypeDoc, TypeKind};
use quote::ToTokens;
use std::collections::BTreeSet;
use syn::{Item, Type};

/// Walk a `syn::Type` and collect every type identifier that isn't a
/// well-known built-in *or* a shared newtype carrying its own
/// definition-site TOML label. Only the *last* segment of each path
/// is considered, matching [`toml_type_label`]'s rule: leading
/// segments like `std::vec` in `std::vec::Vec<T>` are noise (the
/// generator only looks up types against the rule file's local
/// items, so qualified paths would never resolve anyway).
/// Insertion order matches the order each distinct ident is first
/// encountered, so the rendered docs list types in the order a
/// reader scanning the field list will meet them. The `seen` set
/// deduplicates across multiple fields. Shared types are skipped at
/// this layer (rather than dropped silently downstream by
/// [`find_type_doc`]) so the per-rule custom-types listing doesn't
/// accumulate idents the renderer already encoded into the
/// field-type column.
pub(crate) fn collect_referenced_idents(
    ty: &Type,
    out: &mut Vec<String>,
    seen: &mut BTreeSet<String>,
    shared: &SharedTypes,
) {
    match ty {
        Type::Path(type_path) => {
            if let Some(segment) = type_path.path.segments.last() {
                let name = segment.ident.to_string();
                if !is_builtin_type(&name) && !shared.contains(&name) && seen.insert(name.clone()) {
                    out.push(name);
                }
                if let syn::PathArguments::AngleBracketed(args) = &segment.arguments {
                    for arg in &args.args {
                        if let syn::GenericArgument::Type(inner) = arg {
                            collect_referenced_idents(inner, out, seen, shared);
                        }
                    }
                }
            }
        }
        Type::Reference(type_ref) => collect_referenced_idents(&type_ref.elem, out, seen, shared),
        Type::Tuple(type_tuple) => {
            for elem in &type_tuple.elems {
                collect_referenced_idents(elem, out, seen, shared);
            }
        }
        Type::Array(type_array) => collect_referenced_idents(&type_array.elem, out, seen, shared),
        Type::Slice(type_slice) => collect_referenced_idents(&type_slice.elem, out, seen, shared),
        Type::Paren(type_paren) => collect_referenced_idents(&type_paren.elem, out, seen, shared),
        Type::Group(type_group) => collect_referenced_idents(&type_group.elem, out, seen, shared),
        _ => {}
    }
}

/// Whether `name` is in the renderer's built-in type set. Thin
/// wrapper around [`BUILTIN_TYPES`] kept for naming intent at the
/// call sites; the contract and rationale live on the constant.
pub(crate) fn is_builtin_type(name: &str) -> bool {
    BUILTIN_TYPES.contains(&name)
}

/// Type names the renderer treats as "obvious", omitting them from
/// the per-rule custom-types listing. Covers Rust's primitives and
/// the std-library containers that show up in serde-deserialised
/// configuration values. `Config` itself is on the list so a
/// self-referential type doesn't loop the lookup.
///
/// **Keep in sync with [`toml_type_label`].** The two share a
/// coverage contract: every ident here must also have a match arm
/// there, otherwise the renderer either drops a real custom type
/// from the Types section (false positive here) or leaks a Rust
/// identifier into the field-type column (false negative there).
/// The unit test `builtin_types_all_map_to_toml_label` guards this
/// contract mechanically.
pub(crate) const BUILTIN_TYPES: &[&str] = &[
    // Primitives.
    "bool",
    "char",
    "str",
    "u8",
    "u16",
    "u32",
    "u64",
    "u128",
    "i8",
    "i16",
    "i32",
    "i64",
    "i128",
    "usize",
    "isize",
    "f32",
    "f64",
    "NonZeroU8",
    "NonZeroU16",
    "NonZeroU32",
    "NonZeroU64",
    "NonZeroU128",
    "NonZeroUsize",
    "NonZeroI8",
    "NonZeroI16",
    "NonZeroI32",
    "NonZeroI64",
    "NonZeroI128",
    "NonZeroIsize",
    // Common std types likely to appear in serde-deserialised configs.
    "String",
    "Vec",
    "Option",
    "Box",
    "Rc",
    "Arc",
    "Cow",
    "PathBuf",
    "Path",
    "OsString",
    "OsStr",
    "HashMap",
    "HashSet",
    "BTreeMap",
    "BTreeSet",
    "VecDeque",
    "LinkedList",
    // The Config struct itself.
    "Config",
];

/// Find the `enum` or `struct` definition for `ident` inside `file`
/// and produce a [`TypeDoc`] describing its variants or fields.
/// Returns `None` for idents we can't locate (e.g., types imported
/// from another crate); those are silently dropped rather than
/// faked, since the docs are only useful when we can show the real
/// shape.
///
/// An enum with no variants, or a struct without at least one named
/// field, is an error: the renderers list a type's variants or fields
/// as its description, so either would be shown with none.
pub(crate) fn find_type_doc(
    file: &syn::File,
    ident: &str,
    shared: &SharedTypes,
) -> Result<Option<TypeDoc>, String> {
    for item in &file.items {
        match item {
            Item::Enum(item_enum) if item_enum.ident == ident => {
                if item_enum.variants.is_empty() {
                    return Err(format!("the enum `{ident}` has no variants"));
                }
                let rename_all = serde_str_attr(&item_enum.attrs, "rename_all")?;
                let mut variants = Vec::new();
                for variant in &item_enum.variants {
                    let rust_name = variant.ident.to_string();
                    let serialized = match (serde_str_attr(&variant.attrs, "rename")?, &rename_all)
                    {
                        (Some(renamed), _) => renamed,
                        (None, Some(style)) => apply_rename_all(style, &rust_name)?,
                        (None, None) => rust_name.clone(),
                    };
                    variants.push(EnumVariant {
                        rust_name,
                        serialized,
                        doc_markdown: doc_attrs_to_markdown(&variant.attrs)?,
                    });
                }
                return Ok(Some(TypeDoc {
                    name: ident.to_owned(),
                    doc_markdown: doc_attrs_to_markdown(&item_enum.attrs)?,
                    kind: TypeKind::Enum { variants },
                }));
            }
            Item::Struct(item_struct) if item_struct.ident == ident => {
                let syn::Fields::Named(named) = &item_struct.fields else {
                    return Err(format!("the struct `{ident}` has no named fields"));
                };
                if named.named.is_empty() {
                    return Err(format!("the struct `{ident}` has no fields"));
                }
                let mut fields = Vec::new();
                for field in &named.named {
                    fields.push(StructField {
                        name: field
                            .ident
                            .as_ref()
                            .expect("named field always has an ident")
                            .to_string(),
                        type_label: toml_type_label(&field.ty, shared)?,
                        doc_markdown: doc_attrs_to_markdown(&field.attrs)?,
                    });
                }
                return Ok(Some(TypeDoc {
                    name: ident.to_owned(),
                    doc_markdown: doc_attrs_to_markdown(&item_struct.attrs)?,
                    kind: TypeKind::Struct { fields },
                }));
            }
            _ => {}
        }
    }
    Ok(None)
}

/// Whether `ty` is `Option<...>` (matched on the final path segment,
/// so `Option<T>` and `std::option::Option<T>` both count). An
/// `Option<T>` config field is optional regardless of any serde
/// `default`; a non-`Option` field with no default is required.
pub(crate) fn is_option(ty: &Type) -> bool {
    matches!(
        ty,
        Type::Path(type_path)
            if type_path.path.segments.last().is_some_and(|segment| segment.ident == "Option"),
    )
}

/// Translate a `syn::Type` into a TOML type label. The
/// renderer never shows Rust syntax to the reader; TOML authors
/// write arrays as `[a, b]`, integers without sign annotations, and
/// strings without `char` / `&str` / `Cow` distinctions, so the
/// labels echo that vocabulary. The translation is purely
/// structural, with no ad-hoc exceptions for specific field names, so
/// adding a new built-in type means extending the match arms here.
///
/// - `bool` → `boolean`
/// - `u*` / `usize` → `unsigned integer`
/// - `i*` / `isize` → `integer`
/// - `NonZeroU*` / `NonZeroUsize` → `non-zero unsigned integer`
/// - `NonZeroI*` / `NonZeroIsize` → `non-zero integer`
/// - `f32` / `f64` → `float`
/// - `char` → `single-character string` (a TOML string of length
///   one, which is what `serde-toml` accepts for `char`). Stricter
///   subtypes that refine `char`, currently `AsciiLetter` from
///   `src/ascii_letter.rs` with its own label
///   `single-letter string`, are looked up via [`SharedTypes`]
///   rather than hard-coded here, so adding a new shared newtype
///   does not require editing this function.
/// - `String` / `&str` / `OsString` / `PathBuf` / `Cow<...>` → `string`
/// - `Vec<T>` / `HashSet<T>` / `BTreeSet<T>` / `VecDeque<T>` /
///   `LinkedList<T>` → `[label-of-T]`
/// - `HashMap<_, V>` / `BTreeMap<_, V>` → `table of label-of-V`
/// - `Option<T>` → `label-of-T` (an `Option<T>` field is optional and
///   its badge already conveys that, so the wrapper would only add
///   noise to the label)
/// - `Box<T>` / `Rc<T>` / `Arc<T>` → `label-of-T` (the smart-pointer
///   wrappers are transparent at the serde layer)
/// - Any other path (project-local enums and structs) → the Rust
///   identifier verbatim, since those names appear in the per-rule
///   Types subsection below and the reader can scan to them.
///
/// Anything else is an error rather than a label: a tuple, a trait
/// object, a function pointer and the like, and a container or wrapper
/// written without the type argument its label is built from. A TOML
/// author writes a TOML value, and Rust syntax does not say which.
///
/// **Keep in sync with [`is_builtin_type`].** Both functions must
/// recognise the same set of identifiers; see the note on
/// [`is_builtin_type`] for why.
pub(crate) fn toml_type_label(ty: &Type, shared: &SharedTypes) -> Result<String, String> {
    let unlabelled = || format!("the type `{}` has no TOML label", ty.to_token_stream());
    let label = match ty {
        Type::Path(type_path) => {
            let segment = type_path.path.segments.last().ok_or_else(unlabelled)?;
            let ident = segment.ident.to_string();
            let inner_types: Vec<&Type> = match &segment.arguments {
                syn::PathArguments::AngleBracketed(args) => args
                    .args
                    .iter()
                    .filter_map(|arg| match arg {
                        syn::GenericArgument::Type(inner) => Some(inner),
                        _ => None,
                    })
                    .collect(),
                _ => Vec::new(),
            };
            match ident.as_str() {
                "bool" => "boolean".to_owned(),
                "char" => "single-character string".to_owned(),
                "String" | "str" | "OsString" | "OsStr" | "Path" | "PathBuf" | "Cow" => {
                    "string".to_owned()
                }
                "u8" | "u16" | "u32" | "u64" | "u128" | "usize" => "unsigned integer".to_owned(),
                "i8" | "i16" | "i32" | "i64" | "i128" | "isize" => "integer".to_owned(),
                "NonZeroU8" | "NonZeroU16" | "NonZeroU32" | "NonZeroU64" | "NonZeroU128"
                | "NonZeroUsize" => "non-zero unsigned integer".to_owned(),
                "NonZeroI8" | "NonZeroI16" | "NonZeroI32" | "NonZeroI64" | "NonZeroI128"
                | "NonZeroIsize" => "non-zero integer".to_owned(),
                "f32" | "f64" => "float".to_owned(),
                "Vec" | "HashSet" | "BTreeSet" | "VecDeque" | "LinkedList" => {
                    let element = inner_types.first().ok_or_else(unlabelled)?;
                    format!("[{}]", toml_type_label(element, shared)?)
                }
                "HashMap" | "BTreeMap" => {
                    let value = inner_types.get(1).ok_or_else(unlabelled)?;
                    format!("table of {}", toml_type_label(value, shared)?)
                }
                "Option" | "Box" | "Rc" | "Arc" => {
                    let inner = inner_types.first().ok_or_else(unlabelled)?;
                    toml_type_label(inner, shared)?
                }
                _ => shared.label_for(&ident).map(str::to_owned).unwrap_or(ident),
            }
        }
        Type::Reference(type_ref) => toml_type_label(&type_ref.elem, shared)?,
        Type::Paren(type_paren) => toml_type_label(&type_paren.elem, shared)?,
        Type::Group(type_group) => toml_type_label(&type_group.elem, shared)?,
        _ => return Err(unlabelled()),
    };
    Ok(label)
}

#[cfg(test)]
mod tests;
