//! Discover shared-module type definitions whose TOML field-type
//! label is sourced from their definition site rather than hard-coded into
//! [`super::ty::toml_type_label`]'s match arms.
//!
//! Today the only shared type with a definition-site label is
//! `AsciiLetter` in `src/ascii_letter.rs`, used by the
//! `single_letter_*` rules' allow-list knobs; the scan generalises so
//! any future shared newtype that wants its own label (a stricter
//! string subtype, an integer refinement, ...) only needs to pair a
//! `pub(crate) const TOML_LABEL: &str = "...";` constant with the
//! struct it labels.
//!
//! The convention enforced here is the smallest one that gives the
//! generator an unambiguous mapping:
//!
//! - the scan only reads `src/*.rs` (the *immediate* children of
//!   `src/`), not the per-rule `rules/` subdirectory, so a rule file
//!   that happens to declare an internal `TOML_LABEL` constant does
//!   not leak it into the shared-types table;
//! - a file that declares a `TOML_LABEL` constant must declare it as
//!   a string literal, and declare exactly one struct beside it, the
//!   struct it labels. A file that breaks either is an error: a label
//!   that is not a literal cannot be read, and beside no struct or
//!   several there is no way to tell which struct the label is for.

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use syn::{Expr, ExprLit, Item, Lit};

/// Map of Rust struct identifier → TOML type label,
/// populated from shared modules under `src/`. Threaded through
/// [`super::config::extract_config`], [`super::ty::toml_type_label`],
/// and [`super::ty::collect_referenced_idents`] so the renderer
/// surfaces the type's own label and skips the type from the
/// per-rule custom-types listing (since the label already encodes
/// the user-visible shape).
#[derive(Clone, Debug, Default)]
pub(crate) struct SharedTypes {
    labels: HashMap<String, String>,
}

impl SharedTypes {
    /// Walk `src_dir` non-recursively, parsing every top-level
    /// `.rs` file and recording the `(struct ident → TOML_LABEL
    /// value)` pairings present. A file that declares no `TOML_LABEL`
    /// contributes nothing. A directory or file that cannot be read or
    /// parsed is an error, as is a `TOML_LABEL` that breaks the
    /// convention, rather than skipped: a skipped label leaves its
    /// newtype labelled with its bare Rust name.
    pub(crate) fn discover(src_dir: &Path) -> Result<Self, String> {
        let mut labels = HashMap::new();
        let entries = fs::read_dir(src_dir)
            .map_err(|error| format!("failed to read {}: {error}", src_dir.display()))?;
        for entry in entries {
            let path = entry
                .map_err(|error| format!("failed to read {}: {error}", src_dir.display()))?
                .path();
            if !path.is_file() {
                continue;
            }
            if path.extension().is_none_or(|extension| extension != "rs") {
                continue;
            }
            let source = fs::read_to_string(&path)
                .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
            let file = syn::parse_file(&source)
                .map_err(|error| format!("failed to parse {}: {error}", path.display()))?;
            let labeling =
                file_labeling(&file).map_err(|error| format!("{}: {error}", path.display()))?;
            if let Some((ident, label)) = labeling {
                labels.insert(ident, label);
            }
        }
        Ok(Self { labels })
    }

    /// Look up the TOML label for `ident`, if `ident` names a
    /// shared newtype discovered by [`Self::discover`]. Returns
    /// `None` for builtin types and for unknown idents alike, the
    /// caller distinguishing the two paths via
    /// [`super::ty::is_builtin_type`].
    pub(crate) fn label_for(&self, ident: &str) -> Option<&str> {
        self.labels.get(ident).map(String::as_str)
    }

    /// Whether `ident` is a known shared newtype. Used by
    /// [`super::ty::collect_referenced_idents`] to skip the ident
    /// in the same pass that skips builtins: the renderer surfaces
    /// the label directly in the field-type column and has no
    /// per-rule custom-types sub-block to put the type into.
    pub(crate) fn contains(&self, ident: &str) -> bool {
        self.labels.contains_key(ident)
    }
}

/// Pull a single `(struct ident, TOML label)` pairing out of a
/// parsed `.rs` file. A file with no `TOML_LABEL` constant returns
/// `None`, so an unrelated `src/*.rs` helper (e.g. `src/common.rs`
/// with its many internal struct definitions) needs no opt-out list.
/// A `TOML_LABEL` that is not a string literal, or that sits beside
/// no struct or several, is an error.
fn file_labeling(file: &syn::File) -> Result<Option<(String, String)>, String> {
    let mut label: Option<String> = None;
    let mut struct_idents: Vec<String> = Vec::new();
    for item in &file.items {
        match item {
            Item::Struct(item_struct) => {
                struct_idents.push(item_struct.ident.to_string());
            }
            Item::Const(item_const) if item_const.ident == "TOML_LABEL" => {
                let Expr::Lit(ExprLit {
                    lit: Lit::Str(literal),
                    ..
                }) = &*item_const.expr
                else {
                    return Err("`TOML_LABEL` is not a string literal".to_owned());
                };
                label = Some(literal.value());
            }
            _ => {}
        }
    }
    let Some(label) = label else {
        return Ok(None);
    };
    let [ident] = struct_idents.as_slice() else {
        return Err(format!(
            "`TOML_LABEL` labels the one struct beside it, but the file declares {}",
            struct_idents.len(),
        ));
    };
    Ok(Some((ident.clone(), label)))
}

#[cfg(test)]
mod tests;
