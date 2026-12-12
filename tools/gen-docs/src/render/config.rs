//! Render the per-rule Configuration block by filling the templates in
//! `_pages::catalogue::config`: one per configurable field, one per
//! project-local type the fields reach, and one per variant or field of
//! such a type.

use crate::model::{
    ConfigDoc, ConfigField, EnumVariant, Optionality, StructField, TypeDoc, TypeKind,
};
use crate::render::doc_html;
use _pages::catalogue;
use maud::Markup;

/// Render the per-rule configuration block of the rule at
/// `source_path`. Any doc comment on the `Config` struct itself is
/// *not* surfaced: a rule with no fields has no user-facing schema to
/// annotate, and one with fields documents each of them, so the comment
/// is internal implementation prose that belongs in the source, not on
/// the catalogue page.
pub(crate) fn config_section(config: &ConfigDoc, source_path: &str) -> Markup {
    let fields = config
        .fields
        .iter()
        .map(|field| config_field(field, source_path))
        .collect::<Vec<_>>();
    let custom_types = config
        .custom_types
        .iter()
        .map(|ty| custom_type(ty, source_path))
        .collect::<Vec<_>>();
    catalogue::config::config_section(&config.key, &fields, &custom_types)
}

fn config_field(field: &ConfigField, source_path: &str) -> Markup {
    catalogue::config::config_field(
        &field.name,
        &field.type_label,
        field.optionality == Optionality::Mandatory,
        field.optionality.as_ref(),
        doc_html(&field.doc_markdown, source_path),
    )
}

/// Render one custom type referenced by a `Config` field. Enum
/// variants are listed with the string a TOML author would write,
/// since that's the user-facing value; the Rust identifier is shown
/// in parentheses only when it differs. The type's own doc comment is
/// optional, unlike those of its variants and fields.
fn custom_type(ty: &TypeDoc, source_path: &str) -> Markup {
    let (kind, entries): (_, Vec<Markup>) = match &ty.kind {
        TypeKind::Enum { variants } => (
            "enum",
            variants
                .iter()
                .map(|variant| enum_variant(variant, source_path))
                .collect(),
        ),
        TypeKind::Struct { fields } => (
            "struct",
            fields
                .iter()
                .map(|field| struct_field(field, source_path))
                .collect(),
        ),
    };
    let doc = (!ty.doc_markdown.is_empty()).then(|| doc_html(&ty.doc_markdown, source_path));
    catalogue::config::custom_type(&ty.name, kind, doc, &entries)
}

fn enum_variant(variant: &EnumVariant, source_path: &str) -> Markup {
    let rust_name = (variant.rust_name != variant.serialized).then_some(variant.rust_name.as_str());
    catalogue::config::enum_variant(
        &variant.serialized,
        rust_name,
        doc_html(&variant.doc_markdown, source_path),
    )
}

fn struct_field(field: &StructField, source_path: &str) -> Markup {
    catalogue::config::struct_field(
        &field.name,
        &field.type_label,
        doc_html(&field.doc_markdown, source_path),
    )
}

#[cfg(test)]
mod tests;
