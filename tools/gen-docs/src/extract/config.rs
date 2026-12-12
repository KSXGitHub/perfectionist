//! Extract the `Config` struct and its accompanying `CONFIG_KEY`
//! constant out of a parsed rule source file. The result is the
//! [`ConfigDoc`] the renderer ultimately turns into the per-rule
//! Configuration section.

use crate::extract::serde_attrs::{
    apply_rename_all, doc_attrs_to_markdown, serde_has_default, serde_str_attr,
};
use crate::extract::shared::SharedTypes;
use crate::extract::ty::{collect_referenced_idents, find_type_doc, is_option, toml_type_label};
use crate::model::{ConfigDoc, ConfigField, Optionality, TypeDoc, TypeKind};
use core::fmt::{self, Debug, Formatter};
use std::collections::BTreeSet;
use std::path::Path;
use syn::{Attribute, Expr, ExprLit, Item, Lit};
use text_block_macros::text_block;

/// The doc comment a knob-less rule's empty `Config` carries,
/// verbatim, one literal per source line. Pinned here because
/// every such rule used to word it differently, and most worded
/// it wrongly.
const EMPTY_CONFIG_DOC: &str = text_block! {
    "The rule has no configuration knobs. Not dead code: the read"
    "below rejects a mistyped key in the rule's `dylint.toml` table,"
    "and gen-docs needs the struct for `Configuration: none.`"
};

/// Hold a knob-less rule's `Config` doc to [`EMPTY_CONFIG_DOC`]:
/// an empty `Config` must carry it verbatim, and one that has
/// grown a field must stop claiming the rule has none.
fn check_empty_config_doc(source_path: &Path, attrs: &[Attribute], fields: &[ConfigField]) {
    let actual = doc_attrs_to_markdown(attrs);
    if fields.is_empty() {
        if actual != EMPTY_CONFIG_DOC {
            panic!(
                "{}: a rule with no configuration knobs documents its empty \
                 `Config` with the fixed text, verbatim.\n\nEXPECTED:\n{EMPTY_CONFIG_DOC}\n\nACTUAL:\n{actual}",
                source_path.display(),
            );
        }
    } else if actual.starts_with(EMPTY_CONFIG_DOC) {
        panic!(
            "{}: `Config` has {} field(s) but still carries the knob-less \
             doc comment; document what the rule reads instead.",
            source_path.display(),
            fields.len(),
        );
    }
}

/// Check that every `Config` field, and every variant or field of a
/// project-local type such a field reaches, has a doc comment, and list
/// each one that does not. The HTML and markdown renderers print that
/// comment as the item's description, with no fallback, so a missing one
/// would leave the description empty. A project-local type's own doc
/// comment is not required: both renderers print it only when there is
/// one.
pub(crate) fn check_config_documented<'a>(
    source_path: &'a Path,
    config: &ConfigDoc,
) -> Result<(), UndocumentedConfig<'a>> {
    let items = config
        .fields
        .iter()
        .filter(|field| field.doc_markdown.is_empty())
        .map(|field| field.name.clone())
        .map(UndocumentedItem::ConfigField)
        .chain(config.custom_types.iter().flat_map(undocumented_members))
        .collect::<Vec<_>>();
    if items.is_empty() {
        return Ok(());
    }
    Err(UndocumentedConfig { source_path, items })
}

/// The variants or fields of `ty` that have no doc comment.
fn undocumented_members(ty: &TypeDoc) -> Vec<UndocumentedItem> {
    match &ty.kind {
        TypeKind::Enum { variants } => variants
            .iter()
            .filter(|variant| variant.doc_markdown.is_empty())
            .map(|variant| UndocumentedItem::EnumVariant {
                ty: ty.name.clone(),
                variant: variant.rust_name.clone(),
            })
            .collect(),
        TypeKind::Struct { fields } => fields
            .iter()
            .filter(|field| field.doc_markdown.is_empty())
            .map(|field| UndocumentedItem::StructField {
                ty: ty.name.clone(),
                field: field.name.clone(),
            })
            .collect(),
    }
}

/// The items [`check_config_documented`] found without a doc comment in
/// the rule at `source_path`.
#[derive(PartialEq, Eq)]
pub(crate) struct UndocumentedConfig<'a> {
    source_path: &'a Path,
    items: Vec<UndocumentedItem>,
}

/// One item [`check_config_documented`] found without a doc comment.
#[derive(PartialEq, Eq)]
enum UndocumentedItem {
    /// A field of `Config`.
    ConfigField(String),
    /// A variant of the project-local enum `ty`.
    EnumVariant { ty: String, variant: String },
    /// A field of the project-local struct `ty`.
    StructField { ty: String, field: String },
}

/// Written by hand rather than derived, because `.expect()` shows the
/// error through `Debug`, and this is what a contributor reads when a
/// doc comment is missing: the file, one line per item, and what to
/// write.
impl Debug for UndocumentedConfig<'_> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.source_path.display())?;
        for item in &self.items {
            match item {
                UndocumentedItem::ConfigField(name) => {
                    write!(formatter, "\n- `Config` field `{name}`")?;
                }
                UndocumentedItem::EnumVariant { ty, variant } => {
                    write!(formatter, "\n- `{ty}` variant `{variant}`")?;
                }
                UndocumentedItem::StructField { ty, field } => {
                    write!(formatter, "\n- `{ty}` field `{field}`")?;
                }
            }
        }
        write!(
            formatter,
            "\n\nDocument what each one means, and for a `Config` field \
             with a default, that default.",
        )
    }
}

/// Locate the rule's `Config` struct and its `CONFIG_KEY` constant
/// and bundle them, along with any project-local types the fields
/// reference, into a [`ConfigDoc`].
///
/// Every rule must declare both halves; a rule with no configurable
/// knobs uses an empty `Config {}`. Panics, naming the file, when a
/// rule declares neither half or only one of them.
pub(crate) fn extract_config(
    source_path: &Path,
    file: &syn::File,
    shared: &SharedTypes,
) -> ConfigDoc {
    let key = file.items.iter().find_map(|item| match item {
        Item::Const(item_const) if item_const.ident == "CONFIG_KEY" => match &*item_const.expr {
            Expr::Lit(ExprLit {
                lit: Lit::Str(literal),
                ..
            }) => Some(literal.value()),
            _ => None,
        },
        _ => None,
    });
    let config_struct = file.items.iter().find_map(|item| match item {
        Item::Struct(item_struct) if item_struct.ident == "Config" => Some(item_struct),
        _ => None,
    });
    let (key, config_struct) = match (key, config_struct) {
        (Some(key), Some(config_struct)) => (key, config_struct),
        (None, None) => panic!(
            "{}: a rule must declare both a `CONFIG_KEY` constant and a \
             `Config` struct. A rule with no configurable knobs uses an \
             empty `Config {{}}`.",
            source_path.display(),
        ),
        (Some(_), None) => panic!(
            "{}: declares `CONFIG_KEY` but no `Config` struct. Every rule \
             must declare both; add the `Config` struct (an empty \
             `Config {{}}` if the rule has no knobs).",
            source_path.display(),
        ),
        (None, Some(_)) => panic!(
            "{}: declares a `Config` struct but no `CONFIG_KEY` const. \
             Every rule must declare both; add the `CONFIG_KEY` constant.",
            source_path.display(),
        ),
    };
    let rename_all = serde_str_attr(&config_struct.attrs, "rename_all");
    // A container `#[serde(default)]` fills every missing field from a
    // default, so all the struct's fields are optional. Without it, a
    // field that is neither `Option<...>` nor individually defaulted is
    // required, the syntactic signal for a "Mandatory configuration on
    // opt-in rules" direction field such as `import_grouping_mismatch`'s `style`.
    let container_default = serde_has_default(&config_struct.attrs);

    let named_fields = match &config_struct.fields {
        syn::Fields::Named(named) => named.named.iter().collect::<Vec<_>>(),
        _ => Vec::new(),
    };
    let fields: Vec<ConfigField> = named_fields
        .iter()
        .map(|field| {
            let rust_name = field
                .ident
                .as_ref()
                .expect("named field always has an ident")
                .to_string();
            // Precedence mirrors serde itself: per-field
            // `#[serde(rename = "...")]` wins, then the struct-
            // level `rename_all` style, then the raw Rust ident.
            let name = serde_str_attr(&field.attrs, "rename").unwrap_or_else(|| {
                rename_all
                    .as_deref()
                    .map(|style| apply_rename_all(style, &rust_name))
                    .unwrap_or(rust_name)
            });
            let optionality = if !container_default
                && !serde_has_default(&field.attrs)
                && !is_option(&field.ty)
            {
                Optionality::Mandatory
            } else {
                Optionality::Optional
            };
            ConfigField {
                name,
                type_label: toml_type_label(&field.ty, shared),
                optionality,
                doc_markdown: doc_attrs_to_markdown(&field.attrs),
            }
        })
        .collect();

    let mut referenced = Vec::new();
    let mut seen = BTreeSet::new();
    for field in &named_fields {
        collect_referenced_idents(&field.ty, &mut referenced, &mut seen, shared);
    }
    let custom_types = referenced
        .into_iter()
        .filter_map(|ident| find_type_doc(file, &ident, shared))
        .collect();

    check_empty_config_doc(source_path, &config_struct.attrs, &fields);

    ConfigDoc {
        key,
        fields,
        custom_types,
    }
}

#[cfg(test)]
mod tests;
