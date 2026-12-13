//! `perfectionist::ancestor_private_import_paths`: flag a path that
//! names its item through a private import in an ancestor module,
//! which the path's module can see only because it is a descendant of
//! that ancestor.
//!
//! A plain HIR [`LateLintPass`]. What the rule has to know, which
//! binding of which module a segment resolved to, exists only after
//! name resolution, and a HIR walk already reaches every compiled
//! module, separate-file `mod foo;` submodules included. Nothing here
//! reads the written layout of a module, so `crate::module_reparse` is
//! not involved.
//!
//! Every path reaches the pass: a `use` item through
//! [`LateLintPass::check_item`], which sees every namespace the import
//! binds at once, and any other path (a type, an expression, a pattern,
//! a trait reference) through [`LateLintPass::check_path`].

use crate::common::{DefaultState, hir_in_external_macro};
use crate::rule_index::{Register, rule};
use clippy_utils::diagnostics::span_lint_hir_and_then;
use rustc_hir::def::Res;
use rustc_hir::{HirId, Item, ItemKind, Node, Path, PathSegment, UseKind};
use rustc_lint::{LateContext, LateLintPass, LintStore};
use rustc_session::{declare_tool_lint, impl_lint_pass};
use rustc_span::{Ident, Span};

mod rewrite;
mod trigger;

use rewrite::Offer;

declare_tool_lint! {
    /// ### What it does
    ///
    /// Flags a path that names an item through a private import in an
    /// ancestor module. A module can see its ancestors' private
    /// bindings, imports included, so `super::Thing` compiles when the
    /// parent only holds `Thing` because it wrote `use crate::origin::Thing;`
    /// for itself. The path then depends on that import rather than on
    /// where `Thing` is defined or publicly re-exported.
    ///
    /// Every path is checked: a `use` declaration, and a path in a
    /// type, an expression, a pattern or a trait reference, since each
    /// keeps the ancestor's import in use. The import may be a single
    /// name or a glob. These are left alone:
    ///
    /// - An ancestor's import written with a visibility, such as
    ///   `pub`, `pub(crate)` or `pub(in ...)`. Writing one makes the
    ///   import a re-export, which is there for other modules to name.
    /// - An item the ancestor defines, and an `extern crate` it holds.
    /// - A name the path's own module brought into scope, including
    ///   through `use super::*;`. A single-segment path is resolved in
    ///   the module's own scope, so no ancestor's binding is named.
    ///
    /// ### Why restrict this?
    ///
    /// This is a stylistic preference, not a correctness issue: the
    /// path compiles and resolves to the same item either way. The
    /// objection is to what it does to the ancestor's import:
    ///
    /// - **`unused_imports` cannot report it.** Once the ancestor stops
    ///   using `Thing` itself, the descendants still use the import
    ///   through `super::Thing`, so rustc counts it as used. The import
    ///   stays after every use of its own has gone, which is how a
    ///   refactor leaves a module holding imports nothing in it reads.
    /// - **Deleting it breaks other modules.** Removing the import from
    ///   the ancestor fails to compile in every descendant naming
    ///   `Thing` through it, so a one-line deletion becomes an edit to
    ///   files that never mentioned the ancestor's import.
    /// - **The import was not written as an interface.** A `pub use` is
    ///   a decision to offer a name at a second place. A private
    ///   import is a module's own convenience, and nothing marks that
    ///   descendants have come to depend on it.
    ///
    /// Naming the item where the ancestor's import found it leaves the
    /// ancestor's import used only by the ancestor, so `unused_imports`
    /// reports it as soon as the ancestor stops reading it.
    ///
    /// The rewrite names the item by the path the ancestor's import
    /// writes. A relative one is spelled from the ancestor, keeping the
    /// path's own prefix, so `super::Thing` becomes
    /// `super::origin::Thing` for an ancestor that wrote
    /// `use origin::Thing;`. An absolute one, `crate::...`, `::...` or
    /// a path rooted in an extern crate, replaces the prefix with it.
    /// A `use` gains an `as` where the rewrite would otherwise change
    /// the name it binds. In a brace list, an absolute path cannot
    /// replace the prefix one name shares with the others, so the
    /// `help` spells the `use` that imports that name on its own. Where
    /// no path applies, such as an import written with `super::`, the
    /// `help` says only where to name the item.
    ///
    /// ### Interaction with Clippy
    ///
    /// No Clippy lint reports this, and neither does any rustc lint.
    /// `unused_imports` is the one a reader expects to, and it cannot:
    /// a descendant's path through the import counts as a use of it.
    /// Clippy's import lints, `clippy::wildcard_imports` and
    /// `clippy::pub_use` among them, read an import's own form or
    /// visibility rather than the binding a path resolves through.
    ///
    /// ### Example
    ///
    /// **Avoid:**
    ///
    /// ```rust,ignore
    /// // index.rs
    /// pub mod bar;
    /// pub mod foo;
    ///
    /// use bar::Bar; // read by nothing in `index`
    /// use foo::Foo; // read by nothing in `index`
    ///
    /// // index/foo.rs
    /// use super::Bar;
    ///
    /// // index/bar.rs
    /// use super::Foo;
    /// ```
    ///
    /// **Prefer:**
    ///
    /// ```rust,ignore
    /// // index.rs
    /// pub mod bar;
    /// pub mod foo;
    ///
    /// // index/foo.rs
    /// use super::bar::Bar;
    ///
    /// // index/bar.rs
    /// use super::foo::Foo;
    /// ```
    pub perfectionist::ANCESTOR_PRIVATE_IMPORT_PATHS,
    Warn,
    "path names an item through a private import in an ancestor module",
    report_in_external_macro: false
}

const CONFIG_KEY: &str = "perfectionist::ancestor_private_import_paths";

/// The rule has no configuration knobs. Not dead code: the read
/// below rejects a mistyped key in the rule's `dylint.toml` table,
/// and gen-docs needs the struct for `Configuration: none.`
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "snake_case")]
struct Config {}

/// The message of every diagnostic the rule emits.
const MESSAGE: &str = "path names an item through a private import in an ancestor module";

/// Points at the ancestor's import the path resolves through.
const NOTE: &str = "the ancestor module imports the item privately here";

/// Labels the rewrite, whichever way it is spliced in.
const LABEL: &str = "name the item by the path the private import writes";

/// Fallback for a path no mechanical rewrite is offered for.
const HELP: &str = "name the item where it is defined or publicly re-exported";

pub struct AncestorPrivateImportPaths;

impl_lint_pass!(AncestorPrivateImportPaths => [ANCESTOR_PRIVATE_IMPORT_PATHS]);

impl Register for rule::AncestorPrivateImportPaths {
    /// Active by default. A descendant can always name the item where
    /// the ancestor's import found it, so no code needs the path the
    /// rule reports, and the deliberate case, a module keeping a
    /// private import for its descendants to share, is one `#[expect]`
    /// at that module.
    const DEFAULT_STATE: DefaultState = DefaultState::Active;

    fn register_lint(lint_store: &mut LintStore) {
        lint_store.register_lints(&[ANCESTOR_PRIVATE_IMPORT_PATHS]);
    }

    fn register_pass(lint_store: &mut LintStore) {
        let _config: Config = dylint_linting::config_or_default(CONFIG_KEY);
        lint_store.register_late_lint_pass(Box::new(|_| Box::new(AncestorPrivateImportPaths)));
    }
}

impl<'tcx> LateLintPass<'tcx> for AncestorPrivateImportPaths {
    fn check_item(&mut self, cx: &LateContext<'tcx>, item: &'tcx Item<'tcx>) {
        let ItemKind::Use(path, kind) = item.kind else {
            return;
        };
        // A `ListStem` is the prefix of a brace list, which every `use`
        // item lowered from the list repeats in full.
        let binding = match kind {
            UseKind::Single(binding) => Some(binding),
            UseKind::Glob => None,
            UseKind::ListStem => return,
        };
        let leaf: Vec<Res> = path.res.present_items().collect();
        check(cx, item.hir_id(), path.span, path.segments, &leaf, binding);
    }

    fn check_path(&mut self, cx: &LateContext<'tcx>, path: &Path<'tcx>, hir_id: HirId) {
        // A `use` path arrives here once per namespace it binds, and
        // `check_item` has already read it with all of them.
        if let Node::Item(Item {
            kind: ItemKind::Use(..),
            ..
        }) = cx.tcx.hir_node(hir_id)
        {
            return;
        }
        check(cx, hir_id, path.span, path.segments, &[path.res], None);
    }
}

/// Report the path's first segment reached through an ancestor's
/// private import. `leaf` is every resolution of the last segment,
/// and `binding` the name a `use` binds, which the rewrite has to
/// keep.
fn check(
    cx: &LateContext<'_>,
    hir_id: HirId,
    span: Span,
    segments: &[PathSegment<'_>],
    leaf: &[Res],
    binding: Option<Ident>,
) {
    // A macro that wrote any segment of the path wrote the path, even
    // where the path's own span is the caller's, as it is for a `use`
    // list entry the macro was handed as a token.
    if segments
        .iter()
        .any(|segment| segment.ident.span.from_expansion())
        || hir_in_external_macro(cx, hir_id, span)
    {
        return;
    }
    let module = cx.tcx.parent_module(hir_id);
    let Some(reached) = trigger::find(cx.tcx, module, segments, leaf) else {
        return;
    };
    let segment_span = reached.segment.ident.span;
    let offer = rewrite::build(cx, module, segments, &reached, binding);
    span_lint_hir_and_then(
        cx,
        ANCESTOR_PRIVATE_IMPORT_PATHS,
        hir_id,
        segment_span,
        MESSAGE,
        |diagnostic| {
            diagnostic.span_note(cx.tcx.def_span(reached.import), NOTE);
            match offer {
                Offer::Fix(fix) => {
                    diagnostic.span_suggestion(fix.span, LABEL, fix.replacement, fix.applicability);
                }
                Offer::Separate(tree) => {
                    diagnostic.help(format!(
                        "import the item in a `use` of its own: `use {tree};`",
                    ));
                }
                Offer::Nothing => {
                    diagnostic.help(HELP);
                }
            }
        },
    );
}
