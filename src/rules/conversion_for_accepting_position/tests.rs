use super::is_comparison;
use rustc_hir::BinOpKind;

/// The driver reads every binary operator and has to let only the
/// comparisons through, since an arithmetic one resolves to a trait
/// whose impl says nothing about what a comparison answers.
#[test]
fn only_the_comparison_operators_are_read() {
    for operator in [
        BinOpKind::Eq,
        BinOpKind::Ne,
        BinOpKind::Lt,
        BinOpKind::Le,
        BinOpKind::Gt,
        BinOpKind::Ge,
    ] {
        assert!(is_comparison(operator), "{operator:?} is a comparison");
    }
    for operator in [
        BinOpKind::Add,
        BinOpKind::Sub,
        BinOpKind::Mul,
        BinOpKind::Div,
        BinOpKind::Rem,
        BinOpKind::And,
        BinOpKind::Or,
        BinOpKind::BitXor,
        BinOpKind::BitAnd,
        BinOpKind::BitOr,
        BinOpKind::Shl,
        BinOpKind::Shr,
    ] {
        assert!(!is_comparison(operator), "{operator:?} is not a comparison");
    }
}
