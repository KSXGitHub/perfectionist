use crate::common::{DefaultState, hir_in_external_macro};
use crate::rule_index::{Register, rule};
use clippy_utils::diagnostics::span_lint_and_sugg;
use clippy_utils::msrvs::Msrv;
use clippy_utils::source::snippet_with_applicability;
use clippy_utils::ty::implements_trait;
use family::{Family, comparison_kind, family_of};
use rustc_errors::Applicability;
use rustc_hir::def::DefKind;
use rustc_hir::def_id::DefId;
use rustc_hir::{BinOpKind, Expr, ExprKind, HirId, RustcVersion};
use rustc_lint::{LateContext, LateLintPass, LintContext, LintStore};
use rustc_middle::ty::Ty;
use rustc_session::{declare_tool_lint, impl_lint_pass};
use rustc_span::Span;

mod conversion;
mod family;

/// When `impl PartialEq<str> for Path` became available, which is what
/// a rewrite in the path family compiles against.
const PATH_COMPARES_AGAINST_STR: RustcVersion = RustcVersion {
    major: 1,
    minor: 91,
    patch: 0,
};

declare_tool_lint! {
    /// ### What it does
    ///
    /// Flags a free conversion on one side of a comparison where the
    /// other side already compares against the unconverted value:
    ///
    /// | Written                       | Prefer              |
    /// |-------------------------------|---------------------|
    /// | `os_str == OsStr::new("x")`   | `os_str == "x"`     |
    /// | `text == owned.as_str()`      | `text == owned`     |
    /// | `buffer.as_slice() == b"xy"`  | `buffer == b"xy"`   |
    ///
    /// where `owned` is a `String` and `buffer` a `Vec<u8>`. `OsStr`
    /// has compared equal to `str` since Rust 1.0.0, so the wrapper
    /// satisfies nothing the comparison had not already.
    ///
    /// A conversion is *free* when it hands back a borrow of storage
    /// that already exists, which is what these do: `OsStr::new`,
    /// `Path::new`, and the `&self` views `as_str`, `as_slice`,
    /// `as_os_str`, `as_path`, `as_bytes`, `as_encoded_bytes`,
    /// `as_ref` and `deref`. Every comparison operator is read, not
    /// only `==`.
    ///
    /// Where both operands carry a conversion, one of them is
    /// reported. Dropping both need not compile even where dropping
    /// either one does.
    ///
    /// Left alone:
    ///
    /// - A conversion the comparison needs. `path_buf == "x"` does not
    ///   compile, because std gives `PathBuf` a comparison against
    ///   `str` and none against `&str`, so the wrapper in
    ///   `path_buf == Path::new("x")` is what makes the operands meet.
    /// - A conversion whose removal changes the answer.
    ///   `os_str == path.as_os_str()` compares bytes, and
    ///   `os_str == path` compares path components, which disagree on
    ///   inputs such as `"a/b"` against `"a//b"`.
    /// - A conversion under a wrapper, as in
    ///   `path.file_name() == Some(OsStr::new("x"))`. An `Option`
    ///   compares two of the same type, so the wrapper is what makes
    ///   the operands meet.
    /// - A conversion inside the body of the `PartialEq` or
    ///   `PartialOrd` impl the rewrite would dispatch back to, which
    ///   would spell that impl in terms of itself.
    /// - An allocating conversion, `to_owned` and `PathBuf::from`
    ///   among them. A comparison that creates an owned value is
    ///   `clippy::cmp_owned`'s.
    /// - A conversion whose source or target type this rule cannot
    ///   name. A third-party type's equality could compare anything,
    ///   so no rewrite of it preserves a known answer.
    ///
    /// The fix is offered rather than applied, because dropping the
    /// conversion can leave the path it named with no other use in the
    /// file, and the suggestion does not remove the import.
    ///
    /// ### Why restrict this?
    ///
    /// This is a stylistic preference, not a correctness issue. Every
    /// form the rule reports computes the same answer after the
    /// rewrite as before it. The objection is to what the reader has
    /// to carry:
    ///
    /// - **A type named for no reason.** `OsStr::new("x")` names an
    ///   `OsStr`. The comparison names one already, by having an
    ///   `OsStr` as its other operand.
    /// - **A decision the reader cannot skip.** A conversion inside a
    ///   comparison sometimes cannot be dropped without changing what
    ///   the comparison does, so a reader who meets one has to work
    ///   out which case they are in. Where the answer is that nothing
    ///   changes, they made that decision and learned nothing from it.
    ///
    /// ### Interaction with Clippy
    ///
    /// `clippy::cmp_owned` reports a comparison that creates an owned
    /// value, and it reports on the allocation rather than on the
    /// wording: it fires on `x == "y".to_owned()` and on
    /// `os_str == OsString::from("y")`, and on none of the conversions
    /// this rule reads, which allocate nothing.
    ///
    /// `clippy::useless_conversion` and `clippy::useless_asref` report
    /// a conversion whose type before and after are the **same**. This
    /// rule reports only where they differ, so it is a widening of
    /// those rather than a refinement of either.
    ///
    /// ### Example
    ///
    /// **Avoid:**
    ///
    /// ```rust,ignore
    /// components.iter().rposition(|name| *name == OsStr::new("src"))
    /// ```
    ///
    /// **Prefer:**
    ///
    /// ```rust,ignore
    /// components.iter().rposition(|name| *name == "src")
    /// ```
    pub perfectionist::CONVERSION_FOR_ACCEPTING_POSITION,
    Warn,
    "conversion on a comparison operand that the other operand already accepts unconverted",
    report_in_external_macro: false
}

const CONFIG_KEY: &str = "perfectionist::conversion_for_accepting_position";

#[derive(Debug, Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "snake_case")]
struct Config {
    /// Also report a conversion whose removal leaves a comparison that
    /// still compares path components while no longer naming a path,
    /// as `path == Path::new("a/b")` does. Defaults to `false`,
    /// because the wrapper is what tells the reader that `"a/b"`
    /// matches a stored `"a//b"`. Setting it needs the crate's
    /// `rust-version` to be 1.91 or above, which is when `Path` gained
    /// its comparison against `str`.
    include_path_comparisons: bool,
}

pub struct ConversionForAcceptingPosition {
    /// Whether the path family is reported, from
    /// [`Config::include_path_comparisons`].
    include_path_comparisons: bool,
    /// The crate's `rust-version`, which says whether a rewrite in the
    /// path family would compile there.
    msrv: Msrv,
}

impl_lint_pass!(ConversionForAcceptingPosition => [CONVERSION_FOR_ACCEPTING_POSITION]);

impl Register for rule::ConversionForAcceptingPosition {
    /// Each condition is a question with a yes-or-no answer, and the
    /// one that cannot be asked of the compiler is answered by a closed
    /// set of types rather than by inference, so a reported site has a
    /// rewrite that compiles and agrees.
    const DEFAULT_STATE: DefaultState = DefaultState::Active;

    fn register_lint(lint_store: &mut LintStore) {
        lint_store.register_lints(&[CONVERSION_FOR_ACCEPTING_POSITION]);
    }

    fn register_pass(lint_store: &mut LintStore) {
        let config: Config = dylint_linting::config_or_default(CONFIG_KEY);
        let include_path_comparisons = config.include_path_comparisons;
        lint_store.register_late_lint_pass(Box::new(move |_| {
            Box::new(ConversionForAcceptingPosition {
                include_path_comparisons,
                msrv: Msrv::default(),
            })
        }));
    }
}

/// A conversion to report, and what the rewrite puts in its place.
struct Report<'tcx> {
    /// The conversion expression, which the suggestion replaces.
    span: Span,
    /// The value the conversion was applied to.
    operand: &'tcx Expr<'tcx>,
    /// How the diagnostic names the conversion.
    label: String,
}

impl<'tcx> LateLintPass<'tcx> for ConversionForAcceptingPosition {
    fn check_crate(&mut self, cx: &LateContext<'tcx>) {
        self.msrv.read_cargo(cx.sess());
    }

    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>) {
        let ExprKind::Binary(operator, left, right) = expr.kind else {
            return;
        };
        if !is_comparison(operator.node) {
            return;
        }
        // A comparison a macro built is the macro author's rather than
        // the caller's, and the suggestion would rewrite the definition
        // with one call site's text.
        if expr.span.from_expansion() {
            return;
        }
        // The trait the written comparison resolved to, which is also
        // the trait the rewrite has to satisfy. Reading it off the
        // resolution rather than from a name keeps `==` on `PartialEq`
        // and `<` on `PartialOrd` without this rule mapping operators
        // to traits itself. A comparison rustc built in, between two
        // integers among them, resolves to no method and leaves here.
        // The method an operator does resolve to is always a trait's,
        // so the two steps are one.
        let Some(comparison_trait) = cx
            .typeck_results()
            .type_dependent_def_id(expr.hir_id)
            .and_then(|method| cx.tcx.trait_of_assoc(method))
        else {
            return;
        };
        if inside_impl_of(cx, expr.hir_id, comparison_trait) {
            return;
        }
        // Dropping both operands' conversions need not compile even
        // where dropping either one does, so the first side that
        // qualifies is the only one reported.
        let sides = [(left, right, true), (right, left, false)];
        for (candidate, other, candidate_is_left) in sides {
            if let Some(report) =
                self.evaluate(cx, comparison_trait, candidate, other, candidate_is_left)
            {
                emit(cx, &report);
                return;
            }
        }
    }
}

impl ConversionForAcceptingPosition {
    /// The report for `candidate` as one operand of a comparison
    /// against `other`, or `None` where the conversion stays.
    fn evaluate<'tcx>(
        &self,
        cx: &LateContext<'tcx>,
        comparison_trait: DefId,
        candidate: &'tcx Expr<'tcx>,
        other: &'tcx Expr<'tcx>,
        candidate_is_left: bool,
    ) -> Option<Report<'tcx>> {
        // The suggestion is the operand's own source text, so an
        // operand an expansion produced would be rewritten to whatever
        // that expansion reads as today.
        if candidate.span.from_expansion() {
            return None;
        }
        let conversion = conversion::recognise(cx, candidate)?;
        // A derive may stamp a user span on every token it synthesises,
        // which leaves the `from_expansion` check nothing to find.
        if hir_in_external_macro(cx, candidate.hir_id, candidate.span) {
            return None;
        }
        let typeck = cx.typeck_results();
        let source = typeck.expr_ty(conversion.operand);
        let target = typeck.expr_ty(candidate);
        let other_ty = typeck.expr_ty(other);
        // A conversion between one type and itself is
        // `clippy::useless_conversion`'s and `clippy::useless_asref`'s.
        if source == target {
            return None;
        }
        if !self.rewrite_compiles(cx, comparison_trait, source, other_ty, candidate_is_left) {
            return None;
        }
        self.rewrite_agrees(cx, source, target, other_ty)?;
        Some(Report {
            span: candidate.span,
            operand: conversion.operand,
            label: conversion.label,
        })
    }

    /// Whether the comparison still resolves once the conversion is
    /// gone.
    ///
    /// The operand types are used as they are written rather than
    /// peeled, because the reference depth is what decides it: std
    /// gives `PathBuf` a comparison against `str` and none against
    /// `&str`, so `&path_buf == &"x"` resolves through the blanket impl
    /// over references where `path_buf == "x"` resolves through
    /// nothing.
    fn rewrite_compiles<'tcx>(
        &self,
        cx: &LateContext<'tcx>,
        comparison_trait: DefId,
        source: Ty<'tcx>,
        other_ty: Ty<'tcx>,
        candidate_is_left: bool,
    ) -> bool {
        let (left, right) = if candidate_is_left {
            (source, other_ty)
        } else {
            (other_ty, source)
        };
        implements_trait(cx, left, comparison_trait, &[right.into()])
    }

    /// Whether the comparison computes the same answer once the
    /// conversion is gone, and whether this rule reports that answer.
    ///
    /// All three operand types have to be ones [`family_of`] can name.
    /// The answer a comparison computes is decided by the families its
    /// two operands fall in, so the rewrite agrees where swapping the
    /// converted type for its source leaves that pair deciding the
    /// same way.
    fn rewrite_agrees<'tcx>(
        &self,
        cx: &LateContext<'tcx>,
        source: Ty<'tcx>,
        target: Ty<'tcx>,
        other_ty: Ty<'tcx>,
    ) -> Option<()> {
        let source_family = family_of(cx, source)?;
        let target_family = family_of(cx, target)?;
        let other_family = family_of(cx, other_ty)?;
        let written = comparison_kind(other_family, target_family);
        let rewritten = comparison_kind(other_family, source_family);
        if written != rewritten {
            return None;
        }
        // A rewrite that leaves a componentwise comparison with no
        // path-typed operand left to say so is the one case where the
        // conversion tells the reader something the types no longer do.
        if rewritten == Family::Path && source_family != Family::Path {
            if !self.include_path_comparisons {
                return None;
            }
            if !self.msrv.meets(cx, PATH_COMPARES_AGAINST_STR) {
                return None;
            }
        }
        Some(())
    }
}

/// Whether `operator` is one of the comparisons, as opposed to an
/// arithmetic or logical operator that happens to be binary.
fn is_comparison(operator: BinOpKind) -> bool {
    matches!(
        operator,
        BinOpKind::Eq
            | BinOpKind::Ne
            | BinOpKind::Lt
            | BinOpKind::Le
            | BinOpKind::Gt
            | BinOpKind::Ge,
    )
}

/// Whether `hir_id` sits in the body of an impl of `comparison_trait`.
///
/// Dropping a conversion there can spell the impl in terms of itself:
/// `impl PartialEq for str` is `self.as_bytes() == other.as_bytes()`,
/// and `self == other` in its place recurses. rustc's
/// `unconditional_recursion` does report the result, which is a reason
/// to leave the conversion alone rather than to accept the rewrite: a
/// suggestion that trades this warning for a rustc one has improved
/// nothing.
fn inside_impl_of(cx: &LateContext<'_>, hir_id: HirId, comparison_trait: DefId) -> bool {
    let owner = cx.tcx.hir_get_parent_item(hir_id).to_def_id();
    let parent = cx.tcx.parent(owner);
    if !matches!(cx.tcx.def_kind(parent), DefKind::Impl { of_trait: true }) {
        return false;
    }
    // The `def_kind` check establishes that `parent` is a trait impl,
    // which is what makes this reference present.
    cx.tcx.impl_trait_ref(parent).skip_binder().def_id == comparison_trait
}

/// Report the conversion and offer the operand in its place.
fn emit(cx: &LateContext<'_>, report: &Report<'_>) {
    // Dropping the conversion can leave the path it named with no other
    // use in the file, which is an `unused_imports` warning the
    // conversion's own span cannot reach.
    let mut applicability = Applicability::MaybeIncorrect;
    let operand = snippet_with_applicability(cx, report.operand.span, "..", &mut applicability);
    span_lint_and_sugg(
        cx,
        CONVERSION_FOR_ACCEPTING_POSITION,
        report.span,
        format!(
            "`{}` converts a value this comparison already accepts",
            report.label,
        ),
        "compare against the value directly",
        operand.to_string(),
        applicability,
    );
}

#[cfg(test)]
mod tests;
