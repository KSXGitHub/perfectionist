//! Recognising the conversions this rule reports, and nothing wider.
//!
//! Each one hands back a borrow of storage that already exists, so
//! removing it changes no allocation and no work. The allocating
//! conversions are out: `clippy::cmp_owned` already reports those in a
//! comparison, and a rewrite that drops an allocation is a different
//! claim from a rewrite that drops a word.

use clippy_utils::sym as clippy_sym;
use rustc_hir::def::{DefKind, Res};
use rustc_hir::{Expr, ExprKind};
use rustc_lint::LateContext;
use rustc_span::{Symbol, sym};

/// The `&self` methods that hand back a borrow of the receiver's own
/// storage.
///
/// `as_ref` and `deref` are generic, so a name match alone says nothing
/// about what they return. The caller's family check on both the
/// receiver's type and the call's type is what admits only the pairs
/// whose answer is known.
const VIEW_METHODS: &[&str] = &[
    "as_str",
    "as_slice",
    "as_os_str",
    "as_path",
    "as_bytes",
    "as_encoded_bytes",
    "as_ref",
    "deref",
];

/// A recognised conversion: the value it converted, and how to name it
/// in the diagnostic.
pub(super) struct Conversion<'tcx> {
    /// The expression the conversion was applied to, which the rewrite
    /// puts in the conversion's place.
    pub(super) operand: &'tcx Expr<'tcx>,
    /// How the diagnostic names the conversion, as the author wrote it:
    /// `OsStr::new` for a constructor, `as_str` for a view method.
    pub(super) label: String,
}

/// The conversion `expr` performs, or `None` where it performs none this
/// rule recognises.
pub(super) fn recognise<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &'tcx Expr<'tcx>,
) -> Option<Conversion<'tcx>> {
    borrowing_constructor(cx, expr).or_else(|| view_method(expr))
}

/// `OsStr::new(v)` and `Path::new(v)`, the two std constructors that
/// reborrow their argument rather than allocating.
///
/// Both take `&S` for `S: AsRef<OsStr> + ?Sized`, the one returning
/// `&Path` included, so neither is restricted to the type it names.
fn borrowing_constructor<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &'tcx Expr<'tcx>,
) -> Option<Conversion<'tcx>> {
    let ExprKind::Call(callee, [argument]) = expr.kind else {
        return None;
    };
    let ExprKind::Path(qpath) = &callee.kind else {
        return None;
    };
    let Res::Def(DefKind::AssocFn, did) = cx.qpath_res(qpath, callee.hir_id) else {
        return None;
    };
    if cx.tcx.item_name(did) != sym::new {
        return None;
    }
    let constructed = constructed_type_name(cx, did)?;
    Some(Conversion {
        operand: argument,
        label: format!("{constructed}::new"),
    })
}

/// The name of the type whose inherent `new` this is, for the two this
/// rule recognises.
///
/// Reading the name off the impl rather than off the written path is
/// what makes `std::ffi::OsStr::new` and an imported `OsStr::new` the
/// same conversion, and what keeps any other `new` out.
fn constructed_type_name(cx: &LateContext<'_>, did: rustc_span::def_id::DefId) -> Option<Symbol> {
    let owner = cx.tcx.parent(did);
    // A `new` declared in a trait parents to the trait, and `type_of`
    // raises an internal compiler error for one. Only an impl block
    // answers, which is also the only parent that names a type.
    if !matches!(cx.tcx.def_kind(owner), DefKind::Impl { .. }) {
        return None;
    }
    let self_ty = cx.tcx.type_of(owner).skip_binder();
    let rustc_middle::ty::Adt(adt, _) = self_ty.peel_refs().kind() else {
        return None;
    };
    [clippy_sym::OsStr, clippy_sym::Path]
        .into_iter()
        .find(|name| cx.tcx.is_diagnostic_item(*name, adt.did()))
}

/// A no-argument `&self` method whose name is one of the views.
fn view_method<'tcx>(expr: &'tcx Expr<'tcx>) -> Option<Conversion<'tcx>> {
    let ExprKind::MethodCall(segment, receiver, [], _) = expr.kind else {
        return None;
    };
    let name = segment.ident.name;
    VIEW_METHODS
        .iter()
        .any(|view| name.as_str() == *view)
        .then(|| Conversion {
            operand: receiver,
            label: name.to_string(),
        })
}
