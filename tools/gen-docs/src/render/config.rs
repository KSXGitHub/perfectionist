//! Render the per-rule Configuration block by filling the templates in
//! `_pages::catalogue::config`: one per configurable field, one per
//! project-local type the fields reach, and one per variant or field of
//! such a type.

use crate::model::{
    ConfigDoc, ConfigField, EnumVariant, Optionality, StructField, TypeDoc, TypeKind,
};
use crate::render::markdown::markdown_to_html;
use _pages::catalogue;
use maud::{Markup, PreEscaped};

/// Render the per-rule configuration block. Any doc comment on the
/// `Config` struct itself is *not* surfaced: a rule with no fields has
/// no user-facing schema to annotate, and one with fields documents
/// each of them, so the comment is internal implementation prose that
/// belongs in the source, not on the catalogue page.
pub(crate) fn config_section(config: &ConfigDoc) -> Markup {
    let fields = config.fields.iter().map(config_field).collect::<Vec<_>>();
    let custom_types = config
        .custom_types
        .iter()
        .map(custom_type)
        .collect::<Vec<_>>();
    catalogue::config::config_section(&config.key, &fields, &custom_types)
}

fn config_field(field: &ConfigField) -> Markup {
    catalogue::config::config_field(
        &field.name,
        &field.type_label,
        field.optionality == Optionality::Mandatory,
        field.optionality.as_ref(),
        documentation(&field.doc_markdown),
    )
}

/// Render one custom type referenced by a `Config` field. Enum
/// variants are listed with the string a TOML author would write,
/// since that's the user-facing value; the Rust identifier is shown
/// in parentheses only when it differs.
fn custom_type(ty: &TypeDoc) -> Markup {
    let (kind, entries): (_, Vec<Markup>) = match &ty.kind {
        TypeKind::Enum { variants } => ("enum", variants.iter().map(enum_variant).collect()),
        TypeKind::Struct { fields } => ("struct", fields.iter().map(struct_field).collect()),
    };
    catalogue::config::custom_type(&ty.name, kind, documentation(&ty.doc_markdown), &entries)
}

fn enum_variant(variant: &EnumVariant) -> Markup {
    let rust_name = (variant.rust_name != variant.serialized).then_some(variant.rust_name.as_str());
    catalogue::config::enum_variant(
        &variant.serialized,
        rust_name,
        documentation(&variant.doc_markdown),
    )
}

fn struct_field(field: &StructField) -> Markup {
    catalogue::config::struct_field(
        &field.name,
        &field.type_label,
        documentation(&field.doc_markdown),
    )
}

/// A doc comment as HTML, or `None` for an item that has none.
fn documentation(doc_markdown: &str) -> Option<Markup> {
    (!doc_markdown.is_empty()).then(|| PreEscaped(markdown_to_html(doc_markdown)))
}

#[cfg(test)]
mod tests;
