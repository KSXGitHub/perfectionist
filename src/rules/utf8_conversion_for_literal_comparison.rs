use crate::common::{DefaultState, hir_in_external_macro, is_author_written_match};
use crate::rule_index::{Register, rule};
use rustc_hir::{BinOpKind, Expr, ExprKind, LetStmt};
use rustc_lint::{LateContext, LateLintPass, LintStore};
use rustc_session::{declare_tool_lint, impl_lint_pass};

mod consumer;
mod emit;
mod source;

use consumer::{Consumer, literal_operand, literal_pattern, literal_patterns};
use source::Converted;

declare_tool_lint! {
    /// ### What it does
    ///
    /// Flags a value converted to UTF-8 only to be measured against
    /// string literals. An OS string, a byte buffer and a C string
    /// each hold something other than UTF-8, and the comparison can
    /// be made on what they do hold:
    ///
    /// | Avoid                                  | Prefer                                      |
    /// |----------------------------------------|---------------------------------------------|
    /// | `os_str.to_str() == Some("x")`         | `os_str == "x"`                             |
    /// | `matches!(os_str.to_str(), Some("x"))` | `matches!(os_str.as_encoded_bytes(), b"x")` |
    /// | `path.to_str() == Some("x")`           | `path.as_os_str() == "x"`                   |
    /// | `str::from_utf8(bytes) == Ok("x")`     | `bytes == b"x"`                             |
    /// | `c_str.to_str() == Ok("x")`            | `c_str.to_bytes() == b"x"`                  |
    ///
    /// ### Why restrict this?
    ///
    /// This is a stylistic preference, not a correctness issue. The
    /// comparison answers alike whichever spelling it takes. The
    /// objection is to what the reader has to carry:
    ///
    /// - **A wrapper no arm asked for.** A `match` deciding which of
    ///   three words a value is, written over `to_str`, makes every
    ///   arm carry a `Some` that answers a second question about
    ///   encoding. Spelling the arms as the words removes it.
    /// - **A validity test with no consumer.** Where the `None` or
    ///   `Err` case shares a wildcard with "some other string", the
    ///   conversion established something the code then declines to
    ///   use. A reader who meets `to_str` expects the encoding to
    ///   matter somewhere.
    ///
    /// ### Interaction with Clippy
    ///
    /// `clippy::cmp_owned` flags an owned value built for a
    /// comparison, such as `x == "foo".to_string()`. A `to_str`
    /// allocates nothing, so none of the shapes here reach it.
    /// `clippy::needless_as_bytes` covers `as_bytes` followed by
    /// `len` or `is_empty` and does not reach a comparison. Neither
    /// lint fires on this anti-pattern, so this rule covers ground
    /// they leave rather than refining either.
    ///
    /// ### Example
    ///
    /// **Avoid:**
    ///
    /// ```rust,ignore
    /// match flag.to_str() {
    ///     Some("true") => Ok(true),
    ///     Some("false") | Some("") => Ok(false),
    ///     _ => Err(BadFlag(flag)),
    /// }
    /// ```
    ///
    /// **Prefer:**
    ///
    /// ```rust,ignore
    /// match flag.as_encoded_bytes() {
    ///     b"true" => Ok(true),
    ///     b"false" | b"" => Ok(false),
    ///     _ => Err(BadFlag(flag)),
    /// }
    /// ```
    pub perfectionist::UTF8_CONVERSION_FOR_LITERAL_COMPARISON,
    Warn,
    "UTF-8 conversion whose result only meets string literals; compare the native form"
}

const CONFIG_KEY: &str = "perfectionist::utf8_conversion_for_literal_comparison";

/// The rule has no configuration knobs. Not dead code: reading it with
/// `config_or_default` rejects a mistyped key in the rule's `dylint.toml`
/// table, and gen-docs needs the struct for `Configuration: none.`
#[derive(Debug, Default, serde::Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "snake_case")]
struct Config {}

pub struct Utf8ConversionForLiteralComparison;

impl_lint_pass!(Utf8ConversionForLiteralComparison => [UTF8_CONVERSION_FOR_LITERAL_COMPARISON]);

impl Register for rule::Utf8ConversionForLiteralComparison {
    /// The conditions are each a local property of one expression, and
    /// the two carrying false-positive risk, a bound arm and a
    /// distinguished non-UTF-8 outcome, are exclusions rather than
    /// heuristics. A site that satisfies all of them is a violation
    /// rather than a guess, so there is no baseline a project could
    /// want instead.
    const DEFAULT_STATE: DefaultState = DefaultState::Active;

    fn register_lint(lint_store: &mut LintStore) {
        lint_store.register_lints(&[UTF8_CONVERSION_FOR_LITERAL_COMPARISON]);
    }

    fn register_pass(lint_store: &mut LintStore) {
        let _config: Config = dylint_linting::config_or_default(CONFIG_KEY);
        lint_store
            .register_late_lint_pass(Box::new(|_| Box::new(Utf8ConversionForLiteralComparison)));
    }
}

impl<'tcx> LateLintPass<'tcx> for Utf8ConversionForLiteralComparison {
    fn check_expr(&mut self, cx: &LateContext<'tcx>, expr: &'tcx Expr<'tcx>) {
        let Some((consumed, converted, consumer)) = consumed_conversion(cx, expr) else {
            return;
        };
        report_author_written(cx, consumed, &converted, &consumer);
    }

    /// A let-else is the `let` statement this rule reads. Its `else`
    /// answers the input the pattern does not match, which is what
    /// lets one pattern stand where a `match` needs an arm for each
    /// outcome; a `let` statement without that `else` is one rustc
    /// rejects for naming a refutable pattern.
    fn check_local(&mut self, cx: &LateContext<'tcx>, local: &'tcx LetStmt<'tcx>) {
        let (Some(initialiser), Some(_)) = (local.init, local.els) else {
            return;
        };
        let Some(converted) = source::converted(cx, initialiser) else {
            return;
        };
        let Some(consumer) = literal_pattern(local.pat) else {
            return;
        };
        report_author_written(cx, initialiser, &converted, &consumer);
    }
}

/// Report `consumed`, unless it is a macro's own text rather than the
/// author's.
fn report_author_written<'tcx>(
    cx: &LateContext<'tcx>,
    consumed: &'tcx Expr<'tcx>,
    converted: &Converted<'tcx>,
    consumer: &Consumer,
) {
    // The span reported is the converted expression's rather than the
    // consumer's, because `matches!` builds the `match` it is read
    // through: that `match` carries an expansion span where its
    // scrutinee carries the author's. The converted expression is also
    // what the rewrite replaces, so the two agree.
    //
    // An operand a macro built is the macro author's rather than the
    // caller's, and the help would describe a rewrite of the
    // definition. `report_in_external_macro: false` covers only another
    // crate's macro, so a same-crate `macro_rules!` needs this.
    if consumed.span.from_expansion() {
        return;
    }
    // A derive may stamp a user span on every token it synthesises,
    // which leaves the `Span::from_expansion` test nothing to find; the
    // enclosing item's span is what still says where the expression
    // lives.
    if hir_in_external_macro(cx, consumed.hir_id, consumed.span) {
        return;
    }
    emit::report(cx, consumed, converted, consumer);
}

/// The conversion `expr` consumes against literals, and how it
/// consumes it.
///
/// Reading downward from the consumer is what keeps the trigger local:
/// the comparison or the `match` is the expression handed to
/// `check_expr`, so the conversion is one of its own children rather
/// than something to be traced from.
fn consumed_conversion<'tcx>(
    cx: &LateContext<'tcx>,
    expr: &'tcx Expr<'tcx>,
) -> Option<(&'tcx Expr<'tcx>, Converted<'tcx>, Consumer)> {
    match expr.kind {
        ExprKind::Binary(operator, left, right) => {
            if !matches!(operator.node, BinOpKind::Eq | BinOpKind::Ne) {
                return None;
            }
            // Either operand may be the literal, so both orders are
            // tried.
            literal_operand(cx, left, right, false)
                .or_else(|| literal_operand(cx, right, left, true))
        }
        ExprKind::Match(scrutinee, arms, match_source) if is_author_written_match(match_source) => {
            let converted = source::converted(cx, scrutinee)?;
            Some((scrutinee, converted, literal_patterns(arms)?))
        }
        // An `if let`, a `while let` and each clause of a `let` chain
        // are this one shape.
        ExprKind::Let(binding) => {
            let converted = source::converted(cx, binding.init)?;
            Some((binding.init, converted, literal_pattern(binding.pat)?))
        }
        _ => None,
    }
}
