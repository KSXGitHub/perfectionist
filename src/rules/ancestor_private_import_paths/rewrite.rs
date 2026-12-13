//! The rewrite naming the item by the path the ancestor's import
//! writes.
//!
//! The ancestor's `use` path is known to resolve from the ancestor, and
//! anything the ancestor can name its descendants can name too, since
//! every visibility is a set of modules closed under descent. So the
//! import's own path is a path the flagged one can be rewritten to. How
//! it is spliced in depends on where that path starts:
//!
//! - **Relative to the ancestor**: `self::...`, or a first segment the
//!   ancestor itself defines (`use bar::Bar;` with `mod bar;` beside
//!   it). The flagged path's own prefix already reaches the ancestor,
//!   so only the flagged segment is replaced: `super::Bar` becomes
//!   `super::bar::Bar`. This works inside a brace list, whose leaves
//!   are written after the prefix they share.
//! - **Absolute**: `crate::...`, `::...`, or a first segment naming an
//!   extern crate. The path resolves the same from any module, so it
//!   replaces the flagged path up to and including the flagged
//!   segment. A brace-list leaf shares that prefix with its siblings,
//!   so it is not rewritten; the `help` spells the `use` it would take
//!   instead.
//!
//! Anything else gets no rewrite: a path starting at `super`, which
//! would have to be respelled from the flagged path's module, one
//! starting at `$crate`, which only a macro's own expansion can write,
//! and a first segment that is one of the ancestor's own imports, which
//! the rewritten path would go through in turn.
//!
//! Neither splice holds in the 2015 edition, where a `use` path starts
//! at the crate root and any other path at the module it is written in,
//! so the same text names different things in the two positions. Code
//! from that edition gets no rewrite either.

use super::trigger::Reached;
use rustc_errors::Applicability;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::{ItemKind, PathSegment};
use rustc_lint::{LateContext, LintContext};
use rustc_middle::ty::TyCtxt;
use rustc_span::def_id::{LocalDefId, LocalModDefId};
use rustc_span::{Ident, Span, Symbol, kw};

/// What the diagnostic offers for the flagged path.
pub(super) enum Offer {
    /// A rewrite of the flagged path where it stands.
    Fix(Fix),
    /// The `use` tree a brace-list leaf would be imported by on its
    /// own, for an absolute path the list's shared prefix cannot take.
    Separate(String),
    /// Nothing mechanical.
    Nothing,
}

/// A rewrite of the flagged path.
pub(super) struct Fix {
    pub(super) span: Span,
    pub(super) replacement: String,
    pub(super) applicability: Applicability,
}

/// How the ancestor's import path is spliced into the flagged one.
enum Splice {
    /// Spelled from the ancestor: it replaces the flagged segment.
    Relative(Vec<Ident>),
    /// Spelled from the crate graph: it replaces the path up to and
    /// including the flagged segment.
    Absolute(Vec<Ident>, Applicability),
}

/// Build what the diagnostic offers for the segment `reached` names in
/// `segments`, written in `module`. `binding` is the name a `use`
/// binds, `None` for any other path.
pub(super) fn build(
    cx: &LateContext<'_>,
    module: LocalModDefId,
    segments: &[PathSegment<'_>],
    reached: &Reached,
    binding: Option<Ident>,
) -> Offer {
    let Some(flagged) = segments.get(reached.index) else {
        return Offer::Nothing;
    };
    // A `use` with no `as` binds its last segment's name, which a
    // rewrite of that segment changes when the ancestor imported the
    // item under a rename. An `as` written on the path stays where it
    // is.
    let unwritten = binding.filter(|binding| {
        reached.index + 1 == segments.len()
            && segments
                .last()
                .is_some_and(|last| last.ident.span == binding.span)
    });
    match splice(cx.tcx, module, reached, flagged) {
        Some(Splice::Relative(target)) => Offer::Fix(Fix {
            span: flagged.ident.span,
            replacement: with_as(&target, unwritten),
            applicability: Applicability::MachineApplicable,
        }),
        Some(Splice::Absolute(target, applicability)) => {
            if let Some(span) = contiguous_prefix(cx, segments, flagged) {
                return Offer::Fix(Fix {
                    span,
                    replacement: with_as(&target, unwritten),
                    applicability,
                });
            }
            // A separate `use` spells the rest of the path and the
            // binding again, whichever of them the leaf wrote.
            let rest = segments.get(reached.index + 1..).unwrap_or_default();
            let tree: Vec<Ident> = target
                .into_iter()
                .chain(rest.iter().map(|segment| segment.ident))
                .collect();
            Offer::Separate(with_as(&tree, binding))
        }
        None => Offer::Nothing,
    }
}

/// How the ancestor's import path splices into the flagged path, or
/// `None` where it does not (see the module docs).
fn splice(
    tcx: TyCtxt<'_>,
    module: LocalModDefId,
    reached: &Reached,
    flagged: &PathSegment<'_>,
) -> Option<Splice> {
    let ItemKind::Use(import_path, _) = tcx.hir_expect_item(reached.import).kind else {
        return None;
    };
    let head = import_path.segments.first()?;
    if !(head.ident.span.at_least_rust_2018() && flagged.ident.span.at_least_rust_2018()) {
        return None;
    }
    let mut target: Vec<Ident> = import_path
        .segments
        .iter()
        .map(|segment| segment.ident)
        .collect();
    // A glob binds the name without spelling it.
    if reached.glob {
        target.push(flagged.ident);
    }
    match head.ident.name {
        kw::SelfLower => {
            let rest = target.split_off(1);
            (!rest.is_empty()).then_some(Splice::Relative(rest))
        }
        kw::Crate | kw::PathRoot => {
            Some(Splice::Absolute(target, Applicability::MachineApplicable))
        }
        // Only a macro's expansion can write `$crate`, and the flagged
        // path is never inside one.
        kw::DollarCrate => None,
        // A module that binds the crate's name itself makes that name
        // ambiguous there, so the path is offered without the promise
        // that it resolves.
        name if is_extern_crate_root(head.res) => {
            let applicability = if binds(tcx, module.to_local_def_id(), name) {
                Applicability::MaybeIncorrect
            } else {
                Applicability::MachineApplicable
            };
            Some(Splice::Absolute(target, applicability))
        }
        name if defines(tcx, reached.ancestor, name, head.res) => Some(Splice::Relative(target)),
        _ => None,
    }
}

/// `path` rendered, followed by `as binding` where `binding` is not
/// the name the path ends in.
fn with_as(path: &[Ident], binding: Option<Ident>) -> String {
    let written = render(path);
    match (binding, path.last()) {
        (Some(binding), Some(leaf)) if binding.name != leaf.name => {
            format!("{written} as {binding}")
        }
        _ => written,
    }
}

/// The span from the path's first segment through the flagged one,
/// when it is one run of source. A brace-list leaf's prefix sits before
/// the brace its siblings share, so its run includes the `{`.
fn contiguous_prefix(
    cx: &LateContext<'_>,
    segments: &[PathSegment<'_>],
    flagged: &PathSegment<'_>,
) -> Option<Span> {
    let first = segments.first()?.ident.span;
    if first.is_dummy() || !first.eq_ctxt(flagged.ident.span) {
        return None;
    }
    let span = first.to(flagged.ident.span);
    let source = cx.sess().source_map().span_to_snippet(span).ok()?;
    (!source.contains('{')).then_some(span)
}

/// Join `path` with `::`. A leading `PathRoot` renders as nothing,
/// which leaves the `::` it stands for; every other segment goes
/// through `Ident`'s `Display`, which keeps a raw identifier's `r#`.
fn render(path: &[Ident]) -> String {
    path.iter()
        .map(|ident| {
            if ident.name == kw::PathRoot {
                String::new()
            } else {
                ident.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("::")
}

/// Whether `res` is the root module of another crate, which an
/// unrooted path's first segment reaches through the extern prelude.
fn is_extern_crate_root(res: Res) -> bool {
    matches!(res, Res::Def(DefKind::Mod, def_id) if def_id.is_crate_root() && !def_id.is_local())
}

/// Whether `ancestor` defines, rather than imports, `name` as `res`,
/// so a path through the ancestor reaches it by that name.
fn defines(tcx: TyCtxt<'_>, ancestor: LocalDefId, name: Symbol, res: Res) -> bool {
    let Some(def_id) = res.opt_def_id() else {
        return false;
    };
    tcx.module_children_local(ancestor)
        .iter()
        .filter(|child| child.ident.name == name)
        .filter(|child| child.reexport_chain.is_empty())
        .any(|child| child.res.opt_def_id() == Some(def_id))
}

/// Whether `module` binds `name` in any namespace.
fn binds(tcx: TyCtxt<'_>, module: LocalDefId, name: Symbol) -> bool {
    tcx.module_children_local(module)
        .iter()
        .any(|child| child.ident.name == name)
}
