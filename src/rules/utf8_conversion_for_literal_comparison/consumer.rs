//! What consumes a conversion's text, and whether it only ever
//! measures that text against string literals.
//!
//! The consumers that qualify measure the text and nothing else. An
//! equality names one literal; a `match` names several and may also
//! distinguish outcomes a byte comparison cannot, which is the
//! condition [`literal_patterns`] enforces. An `if let`, a `while let`
//! and a let-else name one pattern each, and what that pattern leaves
//! over is answered by the form itself rather than by a second
//! pattern, which is why [`literal_pattern`] counts no wildcards.

use super::source::{Converted, converted};
use rustc_ast::LitKind;
use rustc_hir::{Arm, Expr, ExprKind, Lit, Pat, PatExprKind, PatKind, QPath};
use rustc_lint::LateContext;
use rustc_span::{Span, Symbol};

/// One pattern, and the literals it names in source order.
///
/// The whole pattern is what the rewrite replaces, rather than each
/// literal inside it. `Some("a") | Some("b")` and `Some("a" | "b")`
/// name the same pair and take the same replacement, and spans that
/// nest cannot both be edited in one suggestion.
pub(super) struct LiteralPattern {
    pub(super) span: Span,
    pub(super) literals: Vec<Symbol>,
}

/// How a conversion's text is measured against literals.
pub(super) enum Consumer {
    /// One `==` or `!=` against a single literal.
    Equality {
        /// The whole operand that carried the conversion. An `unwrap`
        /// the comparison applied sits inside it, so replacing this
        /// span drops that call along with the conversion.
        operand: Span,
        /// The whole operand that carried the literal, including the
        /// `Some` or `Ok` the comparison wrapped it in.
        comparand: Span,
        /// The literal the comparison names.
        literal: Symbol,
        /// Whether an `unwrap` or `expect` stood between the conversion
        /// and the comparison. The rewrite drops it, so input the
        /// conversion would have rejected answers `false` where it used
        /// to panic.
        drops_panic: bool,
        /// Whether the literal is the left operand. The comparand is
        /// then typed before the operand it meets, which is what
        /// decides whether a byte-string literal reaches the type that
        /// operand answers with on its own.
        literal_leads: bool,
    },
    /// The patterns the text is matched against: a `match`'s arms, or
    /// the one pattern an `if let`, a `while let` or a let-else names.
    Patterns {
        /// Every pattern that names literals.
        patterns: Vec<LiteralPattern>,
        /// The `match` arm catching everything else, where it names the
        /// conversion's own failure as `None` or `Err(_)` rather than
        /// as `_`. A rewrite handing the `match` the value's own form
        /// hands it something that is neither an `Option` nor a
        /// `Result`, so that pattern has nothing left to name.
        failure: Option<Span>,
    },
}

impl Consumer {
    /// Whether the rewrite has to put its literals in pattern
    /// position.
    pub(super) fn needs_pattern(&self) -> bool {
        matches!(self, Consumer::Patterns { .. })
    }
}

/// `operand` read through [`converted`], with `other` as the literal it
/// is measured against.
///
/// The caller tries both operand orders, since either side may carry
/// the literal. Which order it passed is read back off the spans: the
/// two operands of one comparison stand in source order, so the
/// literal leads exactly where `other` starts before `operand`.
pub(super) fn literal_operand<'tcx>(
    cx: &LateContext<'tcx>,
    operand: &'tcx Expr<'tcx>,
    other: &'tcx Expr<'tcx>,
) -> Option<(&'tcx Expr<'tcx>, Converted<'tcx>, Consumer)> {
    let consumed = peel_unwrap(operand);
    let found = converted(cx, consumed)?;
    let literal = string_operand(other)?;
    Some((
        consumed,
        found,
        Consumer::Equality {
            operand: operand.span,
            comparand: other.span,
            literal,
            drops_panic: consumed.hir_id != operand.hir_id,
            literal_leads: other.span.lo() < operand.span.lo(),
        },
    ))
}

/// The string a comparison's literal operand carries.
///
/// A `Some` or an `Ok` around the literal is peeled: the conversion
/// yields an `Option` or a `Result`, so that wrapper is how the
/// comparison reaches the text rather than part of what it asks.
///
/// A literal out of an expansion answers `None`. The help reads the
/// literal's own text, so `value.to_str() == Some(wanted!())` would
/// otherwise be described in terms of whatever that expands to today.
fn string_operand(expr: &Expr<'_>) -> Option<Symbol> {
    let inner = match expr.kind {
        ExprKind::Call(callee, [argument]) if is_some_or_ok(callee) => argument,
        _ => expr,
    };
    if inner.span.from_expansion() {
        return None;
    }
    let ExprKind::Lit(literal) = inner.kind else {
        return None;
    };
    // A comparison needs a `PartialEq` impl between its operands, so a
    // literal sitting opposite the `&str` the conversion produced is a
    // string literal or a type error. Nothing that compiles reaches the
    // `_` arm, which is there to make the `match` exhaustive.
    match literal.node {
        LitKind::Str(value, _) => Some(value),
        _ => None,
    }
}

/// Whether `callee` names the `Some` or `Ok` constructor.
fn is_some_or_ok(callee: &Expr<'_>) -> bool {
    let ExprKind::Path(QPath::Resolved(_, path)) = callee.kind else {
        return false;
    };
    path.segments
        .last()
        .is_some_and(|segment| matches!(segment.ident.name.as_str(), "Some" | "Ok"))
}

/// `arms` read as the patterns a rewrite replaces, where each arm names
/// only literals and wildcards and the arms the rewrite cannot keep
/// apart already agree.
///
/// Answers `None` where any arm binds the decoded text or gives the
/// non-UTF-8 case an outcome of its own. A byte comparison separates a
/// listed literal from everything else and cannot separate ill-formed
/// input from valid input that is none of the literals, so those two
/// have to reach one wildcard arm.
///
/// The arm reaching everything else has to be spelled `_`, which the
/// rewrite leaves as it stands. An arm spelled `Some(_) | _` reaches
/// every input and names an `Option` the rewritten scrutinee no longer
/// answers with, so the rewrite would leave a pattern that does not
/// compile.
pub(super) fn literal_patterns(arms: &[Arm<'_>]) -> Option<Consumer> {
    let mut patterns = Vec::new();
    let mut wildcards = 0_usize;
    let mut wrapped_wildcard = false;
    let mut failure = None;
    for arm in arms {
        let mut literals = Vec::new();
        match pattern_literals(arm.pat, &mut literals)? {
            Reach::Literals => patterns.push(LiteralPattern {
                span: arm.pat.span,
                literals,
            }),
            Reach::Wildcard => {
                wildcards += 1;
                wrapped_wildcard |= !matches!(arm.pat.kind, PatKind::Wild);
            }
            Reach::Failure => {
                wildcards += 1;
                failure = Some(arm.pat.span);
            }
        }
    }
    // The non-literal cases reach one arm, so ill-formed input and
    // unlisted text already share an outcome. Two wildcard-shaped arms
    // mean the `match` told them apart, which the rewrite cannot.
    (wildcards == 1 && !patterns.is_empty() && !wrapped_wildcard)
        .then_some(Consumer::Patterns { patterns, failure })
}

/// `pat` read as the one pattern a rewrite replaces, where it names
/// only literals.
///
/// An `if let`, a `while let` and a let-else each name one pattern, and
/// the input it does not match is answered by the form itself: an
/// `else` block, or the loop's exit. So the wildcard accounting
/// [`literal_patterns`] performs has nothing to count here, and a
/// pattern that reaches anything but literals is one the rewrite has
/// no literal to put in place of.
///
/// A pattern naming the conversion's own failure is rejected where a
/// `match` arm naming it is kept: `if let None = flag.to_str()` asks
/// whether the input is ill-formed, and the bytes hold no answer to
/// that.
pub(super) fn literal_pattern(pat: &Pat<'_>) -> Option<Consumer> {
    let mut literals = Vec::new();
    match pattern_literals(pat, &mut literals)? {
        Reach::Literals => Some(Consumer::Patterns {
            patterns: vec![LiteralPattern {
                span: pat.span,
                literals,
            }],
            failure: None,
        }),
        Reach::Wildcard | Reach::Failure => None,
    }
}

/// What an arm's pattern reaches.
#[derive(Clone, Copy)]
enum Reach {
    /// Only the literals the pattern named, now pushed onto the
    /// caller's list.
    Literals,
    /// Everything the literal arms left over, named as `_`.
    Wildcard,
    /// Everything the literal arms left over, named as the
    /// conversion's own failure: `None` or `Err(_)`.
    Failure,
}

/// Push every literal `pat` names onto `literals`, answering what the
/// pattern reaches.
///
/// `None` says the pattern is one the rewrite cannot keep: it binds the
/// text, or names something other than a string literal.
fn pattern_literals(pat: &Pat<'_>, literals: &mut Vec<Symbol>) -> Option<Reach> {
    match pat.kind {
        PatKind::Wild => Some(Reach::Wildcard),
        PatKind::Or(alternatives) => {
            let mut named_literals = false;
            let mut wildcard = false;
            let mut failure = false;
            for alternative in alternatives {
                match pattern_literals(alternative, literals)? {
                    Reach::Literals => named_literals = true,
                    Reach::Wildcard => wildcard = true,
                    Reach::Failure => failure = true,
                }
            }
            // An alternation naming both a literal and everything else
            // is one the rewrite cannot keep. A wildcard branch already
            // reaches every input, so the arm would answer for the arms
            // after it, which is not what the `match` did.
            if named_literals && (wildcard || failure) {
                return None;
            }
            Some(match (failure, wildcard) {
                (true, _) => Reach::Failure,
                (false, true) => Reach::Wildcard,
                (false, false) => Reach::Literals,
            })
        }
        // A unit variant and a literal are both `PatKind::Expr`, so
        // the `PatExpr` inside decides which one this is.
        PatKind::Expr(pattern) => match pattern.kind {
            PatExprKind::Lit { lit, .. } => {
                literals.push(string_pattern(pattern.span, lit)?);
                Some(Reach::Literals)
            }
            // A `None` arm is where the conversion's report reaches an
            // outcome of its own, which is the distinction the byte
            // comparison cannot make. Counting it among the wildcards
            // is what makes a `match` carrying both it and a `Some(_)`
            // arm answer `None` from `literal_patterns`.
            PatExprKind::Path(ref path) if is_none_path(path) => Some(Reach::Failure),
            _ => None,
        },
        PatKind::TupleStruct(ref path, [inner], _) if is_some_or_ok_path(path) => {
            pattern_literals(inner, literals)
        }
        // An `Err` arm is where a fallible conversion's report reaches
        // an outcome of its own, which the byte comparison cannot
        // distinguish from unlisted text.
        PatKind::TupleStruct(ref path, [inner], _)
            if is_err_path(path) && matches!(inner.kind, PatKind::Wild) =>
        {
            Some(Reach::Failure)
        }
        _ => None,
    }
}

/// The string a literal pattern carries, where it carries one written
/// by the author.
fn string_pattern(span: Span, literal: Lit) -> Option<Symbol> {
    if span.from_expansion() {
        return None;
    }
    // Negation is not tested: a string literal cannot carry one, and
    // the `LitKind::Str` test excludes every literal that can. A
    // pattern's type is the scrutinee's, so a literal here is a string
    // literal or a type error, and nothing that compiles reaches the
    // `_` arm, which is there to make the `match` exhaustive.
    match literal.node {
        LitKind::Str(value, _) => Some(value),
        _ => None,
    }
}

/// Whether `path` names the `Some` or `Ok` constructor in a pattern.
fn is_some_or_ok_path(path: &QPath<'_>) -> bool {
    last_segment_is(path, &["Some", "Ok"])
}

/// Whether `path` names the `None` constructor in a pattern.
fn is_none_path(path: &QPath<'_>) -> bool {
    last_segment_is(path, &["None"])
}

/// Whether `path` names the `Err` constructor in a pattern.
fn is_err_path(path: &QPath<'_>) -> bool {
    last_segment_is(path, &["Err"])
}

/// Whether `path`'s final segment is one of `names`.
fn last_segment_is(path: &QPath<'_>, names: &[&str]) -> bool {
    let QPath::Resolved(_, path) = path else {
        return false;
    };
    path.segments
        .last()
        .is_some_and(|segment| names.contains(&segment.ident.name.as_str()))
}

/// `expr` with an `unwrap` or `expect` peeled off.
///
/// Those sit around the conversion rather than replacing it: the text
/// they hand back is the text the conversion produced, so the
/// comparison beneath them is still measuring the converted value.
///
/// A call of more than one argument is neither. `Option::unwrap` and
/// `Result::unwrap` are unary functions, taking 0 arguments in method
/// position, and both `expect`s are binary, taking 1 there, so a
/// longer argument list names a method of some other type, whose
/// answer need not be the text the conversion produced.
pub(super) fn peel_unwrap<'tcx>(expr: &'tcx Expr<'tcx>) -> &'tcx Expr<'tcx> {
    let ExprKind::MethodCall(segment, receiver, arguments, _) = expr.kind else {
        return expr;
    };
    let peelable =
        matches!(segment.ident.name.as_str(), "unwrap" | "expect") && arguments.len() <= 1;
    if peelable { receiver } else { expr }
}
