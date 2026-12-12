//! Walk `src/rules/`, parse each `declare_tool_lint!` invocation,
//! and assemble the [`Rule`] values the renderer consumes. The
//! macro grammar is fixed by `rustc_session::declare_tool_lint!`
//! and the project's convention of placing the doc comment inside
//! the macro braces, so a hand-rolled `syn::parse::Parse` impl is
//! enough. We don't need to invoke the dylint driver or stand up a
//! rustc plugin host just to read these few fields.

pub(crate) mod config;
pub(crate) mod serde_attrs;
pub(crate) mod shared;
pub(crate) mod ty;

use crate::extract::config::{check_config_documented, extract_config};
use crate::extract::serde_attrs::doc_attrs_to_markdown;
use crate::extract::shared::SharedTypes;
use crate::model::{DefaultState, Level, NAMESPACE, Rule};
use proc_macro2::TokenStream;
use std::fs;
use std::path::{Path, PathBuf};
use syn::parse::{Parse, ParseStream};
use syn::{Attribute, Ident, Item, LitStr, Token};

pub(crate) fn collect_rules(rules_dir: &Path) -> Vec<Rule> {
    // Shared newtypes live in `src/`, one level up from `src/rules`.
    let src_dir = rules_dir
        .parent()
        .expect("the rules directory is inside `src/`");
    let shared = SharedTypes::discover(src_dir).unwrap_or_else(|error| panic!("{error}"));
    let entries = fs::read_dir(rules_dir).expect("failed to read src/rules/");
    let mut rules = Vec::new();
    for entry in entries {
        let entry = entry.expect("failed to read directory entry");
        let path = entry.path();
        if path.extension().is_none_or(|extension| extension != "rs") {
            continue;
        }
        rules.push(extract_rule(&path, &shared));
    }
    rules
}

/// Read and parse the rule at `source_path`, and describe it. Every
/// failure panics naming the file, since the fix is a source edit in it.
fn extract_rule(source_path: &Path, shared: &SharedTypes) -> Rule {
    let source = fs::read_to_string(source_path)
        .unwrap_or_else(|error| panic!("failed to read {}: {error}", source_path.display()));
    let file = syn::parse_file(&source)
        .unwrap_or_else(|error| panic!("failed to parse {}: {error}", source_path.display()));
    let rule = rule_from_file(source_path, file, shared)
        .unwrap_or_else(|error| panic!("{}: {error}", source_path.display()));
    check_config_documented(source_path, &rule.config)
        .expect("configuration items without a doc comment");
    rule
}

/// Describe the rule declared in `file`, the parsed source of
/// `source_path`.
fn rule_from_file(
    source_path: &Path,
    file: syn::File,
    shared: &SharedTypes,
) -> Result<Rule, String> {
    let tokens = declare_tool_lint_body(&file)?;
    // Rules that have outgrown a flat `.rs` keep `CONFIG_KEY` and the
    // `Config` struct in a sibling `<rule>/config.rs` (see CLAUDE.md's
    // one-rule-per-file convention). The extractor used to only see
    // the parent file's items, so those rules' configurations
    // rendered as "Configuration: none." in the docs.
    // Merging submodule items into a single `syn::File` lets the
    // existing item walks in `extract_config` and `find_type_doc`
    // discover them without further plumbing.
    let merged_file = merge_submodule_items(source_path, file)?;
    let declaration = syn::parse2::<DeclareToolLint>(tokens)
        .map_err(|error| format!("failed to parse the `declare_tool_lint!` body: {error}"))?;
    let level_ident = declaration.level.to_string();
    let level: Level = level_ident
        .parse()
        .map_err(|_| format!("unknown lint level `{level_ident}`"))?;
    // Catalogue policy (see `README.md` and the
    // `Rule::default_state` doc comment): every rule's
    // `declare_tool_lint!` declares level `Warn`. The
    // default-disabled axis lives in the rule's `Register`
    // impl, as `const DEFAULT_STATE: DefaultState =
    // DefaultState::Inactive;`, not in the level. A non-`Warn` here means the source has
    // drifted from the policy; we fail so a doc
    // regeneration catches it rather than silently
    // rendering the old "Default level" line we removed.
    if !matches!(level, Level::Warn) {
        return Err(format!(
            "declares level `{level_ident}`; catalogue policy is that \
             every `declare_tool_lint!` uses level `Warn`. Move the \
             off-by-default signal into the rule's `Register` impl, \
             as `const DEFAULT_STATE: DefaultState = \
             DefaultState::Inactive;`, and change the level to `Warn`.",
        ));
    }
    // Both renderers print the doc comment as the rule's description,
    // so a rule without one would be shown with none.
    let doc_markdown = doc_attrs_to_markdown(&declaration.attrs)?;
    if doc_markdown.is_empty() {
        return Err("the `declare_tool_lint!` has no doc comment. Document \
             what the rule does and why, above its name inside the macro."
            .to_owned());
    }
    let relative_source: PathBuf = source_path
        .components()
        .rev()
        .take(3)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    Ok(Rule {
        namespaced: format!(
            "{NAMESPACE}{}",
            declaration.name.to_string().to_ascii_lowercase(),
        ),
        default_state: extract_default_state(&merged_file)?,
        short_desc: declaration.desc.value(),
        doc_markdown,
        relative_source,
        config: extract_config(&merged_file, shared)?,
    })
}

/// The body of the `declare_tool_lint!` in `file`, a rule's parent
/// file. The convention is one rule per file, so a file with no
/// `declare_tool_lint!` or several is an error. It is read before the
/// submodule files' items are merged in, so a `declare_tool_lint!` in
/// one of those is not counted.
fn declare_tool_lint_body(file: &syn::File) -> Result<TokenStream, String> {
    let bodies: Vec<&TokenStream> = file
        .items
        .iter()
        .filter_map(|item| match item {
            Item::Macro(item_macro)
                if item_macro
                    .mac
                    .path
                    .segments
                    .last()
                    .is_some_and(|segment| segment.ident == "declare_tool_lint") =>
            {
                Some(&item_macro.mac.tokens)
            }
            _ => None,
        })
        .collect();
    match bodies.as_slice() {
        [body] => Ok((*body).clone()),
        [] => Err("has no `declare_tool_lint!`. Every `.rs` file directly \
             in `src/rules/` declares one rule."
            .to_owned()),
        several => Err(format!(
            "has {} `declare_tool_lint!` invocations. Every `.rs` file \
             directly in `src/rules/` declares one rule.",
            several.len(),
        )),
    }
}

/// Find the `const DEFAULT_STATE: DefaultState = <variant>;` item in
/// the rule's `Register` impl (see the rule activation model in
/// `planned-rules/IMPLEMENTATION_CONVENTIONS.md`) and translate its
/// enum-variant initializer into the corresponding [`DefaultState`].
/// The merged file already includes submodule items, so the impl can
/// live in either the flat rule file or a sibling `<rule>/<concern>.rs`
/// (in practice every rule keeps it next to `declare_tool_lint!`).
///
/// The trait requires the constant, so a rule that reaches the
/// registry has one. A source file that states none is an error.
///
/// No `bool` intermediate: the runtime constant uses the same enum
/// shape gen-docs renders, and we read its initializer's *path* end
/// segment directly. `DefaultState::Inactive` and a `use ... Inactive`
/// alias both work because we only inspect the last segment.
fn extract_default_state(merged_file: &syn::File) -> Result<DefaultState, String> {
    for item in &merged_file.items {
        let Item::Impl(item_impl) = item else {
            continue;
        };
        for impl_item in &item_impl.items {
            let syn::ImplItem::Const(impl_const) = impl_item else {
                continue;
            };
            if impl_const.ident != "DEFAULT_STATE" {
                continue;
            }
            return read_default_state(&impl_const.ty, &impl_const.expr);
        }
    }
    Err(
        "declares no `DEFAULT_STATE`. The rule's `Register` impl states \
         it, as `const DEFAULT_STATE: DefaultState = DefaultState::Active;` \
         or `DefaultState::Inactive`."
            .to_owned(),
    )
}

/// Validate one `DEFAULT_STATE` constant's type and initializer, and
/// name the [`DefaultState`] its initializer points at.
fn read_default_state(ty: &syn::Type, expr: &syn::Expr) -> Result<DefaultState, String> {
    use syn::{Expr, ExprPath, Type, TypePath};

    let is_default_state_type = matches!(
        ty,
        Type::Path(TypePath { path, qself: None }) if path.is_ident("DefaultState"),
    );
    if !is_default_state_type {
        return Err("`DEFAULT_STATE` must be typed `DefaultState`".to_owned());
    }
    let Expr::Path(ExprPath {
        path, qself: None, ..
    }) = expr
    else {
        return Err("`DEFAULT_STATE` initializer must be a `DefaultState` \
             variant path (e.g. `DefaultState::Active`); other \
             expressions defeat the gen-docs syntactic extraction"
            .to_owned());
    };
    let Some(last_segment) = path.segments.last() else {
        return Err("`DEFAULT_STATE` initializer has an empty path".to_owned());
    };
    match last_segment.ident.to_string().as_str() {
        "Active" => Ok(DefaultState::Active),
        "Inactive" => Ok(DefaultState::Inactive),
        other => Err(format!(
            "`DEFAULT_STATE` initializer names unknown `DefaultState` \
             variant `{other}`; only `Active` and `Inactive` are valid.",
        )),
    }
}

/// Return a `syn::File` containing `parent`'s items followed by every
/// item declared in any `.rs` file of the sibling `<rule>/` directory,
/// when one exists. This collapses the directory-module rule layout
/// (parent `<rule>.rs` + `<rule>/<concern>.rs` siblings, see CLAUDE.md)
/// into a single flat item list so the downstream `Config` /
/// `CONFIG_KEY` lookup doesn't have to know which file declared what.
///
/// The walk is one level deep on purpose: every directory-module rule
/// in this repo keeps `config.rs` directly under `<rule>/`, never
/// nested further. Recursing would also pick up unrelated items from
/// helper sub-trees if any rule ever grew them.
///
/// A submodule directory or file that cannot be read or parsed is an
/// error, as the parent file is: skipping it could drop the items the
/// docs are built from, `Config` among them. Submodule entries are
/// sorted by file name so the merged item order is deterministic
/// across platforms.
fn merge_submodule_items(source_path: &Path, parent: syn::File) -> Result<syn::File, String> {
    let Some(stem) = source_path.file_stem() else {
        return Ok(parent);
    };
    let Some(parent_dir) = source_path.parent() else {
        return Ok(parent);
    };
    let submodule_dir = parent_dir.join(stem);
    if !submodule_dir.is_dir() {
        return Ok(parent);
    }
    let read_error = |error| format!("failed to read {}: {error}", submodule_dir.display());
    let mut submodule_paths = Vec::new();
    for entry in fs::read_dir(&submodule_dir).map_err(read_error)? {
        let path = entry.map_err(read_error)?.path();
        if path.extension().is_some_and(|extension| extension == "rs") {
            submodule_paths.push(path);
        }
    }
    submodule_paths.sort();

    let mut merged = parent;
    for path in submodule_paths {
        let source = fs::read_to_string(&path)
            .map_err(|error| format!("failed to read {}: {error}", path.display()))?;
        let submodule = syn::parse_file(&source)
            .map_err(|error| format!("failed to parse {}: {error}", path.display()))?;
        merged.items.extend(submodule.items);
    }
    Ok(merged)
}

/// Minimal grammar of `declare_tool_lint!`'s body. The macro itself
/// allows arbitrary `key: value` pairs after the description; we
/// don't currently surface them on the page, so the trailing tokens
/// are accepted and discarded.
struct DeclareToolLint {
    attrs: Vec<Attribute>,
    name: Ident,
    level: Ident,
    desc: LitStr,
}

impl Parse for DeclareToolLint {
    fn parse(input: ParseStream) -> syn::Result<Self> {
        let attrs = input.call(Attribute::parse_outer)?;
        let _vis: Token![pub] = input.parse()?;
        let _tool: Ident = input.parse()?;
        let _colon: Token![::] = input.parse()?;
        let name: Ident = input.parse()?;
        let _comma1: Token![,] = input.parse()?;
        let level: Ident = input.parse()?;
        let _comma2: Token![,] = input.parse()?;
        let desc: LitStr = input.parse()?;
        let _rest: TokenStream = input.parse()?;
        Ok(Self {
            attrs,
            name,
            level,
            desc,
        })
    }
}

#[cfg(test)]
mod tests;
