//! Which segment of a path is reached through a private import in an
//! ancestor module.
//!
//! The binding a segment resolves to is read from
//! `TyCtxt::module_children_local`, which lists every name a local
//! module binds, private imports included. A child whose
//! `reexport_chain` is empty is a definition; otherwise the first link
//! of the chain is the module's own import.
//!
//! Whether the module's import is private is read from the `use` item
//! as written rather than from the binding's visibility. At the crate
//! root, `pub(crate) use` and a plain `use` bind with the same
//! visibility, restricted to the root, though only the first was
//! written to be named crate-wide; and inside a module `pub(in ...)`
//! naming that module is the same visibility as no visibility at all.
//! A visibility written on the `use` says the name was offered to
//! other modules, so only a `use` written without one is flagged.

use core::slice;
use rustc_hir::PathSegment;
use rustc_hir::def::{DefKind, Res};
use rustc_middle::metadata::Reexport;
use rustc_middle::ty::TyCtxt;
use rustc_span::def_id::{CRATE_DEF_ID, DefId, LocalDefId, LocalModDefId};
use rustc_span::{Symbol, kw};

/// A segment reached through an ancestor's private import.
pub(super) struct Reached<'path> {
    /// The segment's position in the path.
    pub(super) index: usize,
    /// The segment itself.
    pub(super) segment: &'path PathSegment<'path>,
    /// The ancestor module holding the private import.
    pub(super) ancestor: LocalDefId,
    /// The `use` item the segment resolves through.
    pub(super) import: LocalDefId,
    /// Whether that `use` is a glob, whose path ends at the module the
    /// segment's name is bound out of rather than at the name.
    pub(super) glob: bool,
}

/// The first segment of `segments`, written in `module`, that names
/// its item through a private import in an ancestor of `module`.
/// `leaf` holds every resolution of the last segment: a `use` binds
/// each namespace its name resolves in, and the segment is reported
/// only when all of them go through the same import.
pub(super) fn find<'path>(
    tcx: TyCtxt<'_>,
    module: LocalModDefId,
    segments: &'path [PathSegment<'path>],
    leaf: &[Res],
) -> Option<Reached<'path>> {
    let last = segments.len().checked_sub(1)?;
    let mut owner = None;
    for (index, segment) in segments.iter().enumerate() {
        if let Some(ancestor) = owner.and_then(|owner| strict_ancestor(tcx, module, owner)) {
            let resolutions = if index == last {
                leaf
            } else {
                slice::from_ref(&segment.res)
            };
            if let Some((import, glob)) =
                private_import(tcx, ancestor, segment.ident.name, resolutions)
            {
                return Some(Reached {
                    index,
                    segment,
                    ancestor,
                    import,
                    glob,
                });
            }
        }
        owner = named_module(tcx, module, owner, index, segment);
    }
    None
}

/// The module `segment` names, given the module `owner` its
/// predecessor names. A keyword segment is worked out from the path's
/// own `module`, because lowering a `use` leaves `super` unresolved;
/// any other segment carries its own resolution.
fn named_module(
    tcx: TyCtxt<'_>,
    module: LocalModDefId,
    owner: Option<DefId>,
    index: usize,
    segment: &PathSegment<'_>,
) -> Option<DefId> {
    match segment.ident.name {
        kw::Crate if index == 0 => Some(CRATE_DEF_ID.to_def_id()),
        kw::SelfLower if index == 0 => Some(module.to_def_id()),
        kw::Super => {
            let from = if index == 0 {
                module.to_local_def_id()
            } else {
                owner?.as_local()?
            };
            Some(tcx.parent_module_from_def_id(from).to_def_id())
        }
        _ => match segment.res {
            Res::Def(DefKind::Mod, def_id) => Some(def_id),
            _ => None,
        },
    }
}

/// The local module `owner` is, when it is a strict ancestor of
/// `module`: the only modules whose private bindings `module` can see
/// without being the module itself.
fn strict_ancestor(tcx: TyCtxt<'_>, module: LocalModDefId, owner: DefId) -> Option<LocalDefId> {
    let ancestor = owner.as_local()?;
    (ancestor != module.to_local_def_id() && tcx.is_descendant_of(module.to_def_id(), owner))
        .then_some(ancestor)
}

/// The `use` item through which `ancestor` binds `name` in every
/// resolution of `resolutions`, and whether it is a glob, when that
/// `use` is written without a visibility.
///
/// `None` when any resolution is a definition, an `extern crate`, a
/// macro re-export or a `use` written with a visibility, or when two
/// resolutions go through different imports.
fn private_import(
    tcx: TyCtxt<'_>,
    ancestor: LocalDefId,
    name: Symbol,
    resolutions: &[Res],
) -> Option<(LocalDefId, bool)> {
    let children = tcx.module_children_local(ancestor);
    let mut found = None;
    for res in resolutions {
        let def_id = res.opt_def_id()?;
        let child = children
            .iter()
            .filter(|child| child.ident.name == name)
            .find(|child| child.res.opt_def_id() == Some(def_id))?;
        let link = match child.reexport_chain.first()? {
            Reexport::Single(import) => (import.as_local()?, false),
            Reexport::Glob(import) => (import.as_local()?, true),
            Reexport::ExternCrate(_) | Reexport::MacroUse | Reexport::MacroExport => return None,
        };
        // Every `use` item lowered from one statement carries the
        // statement's visibility span, which is empty when none is
        // written.
        if !tcx.hir_expect_item(link.0).vis_span.is_empty() {
            return None;
        }
        if found.is_some_and(|previous| previous != link) {
            return None;
        }
        found = Some(link);
    }
    found
}
