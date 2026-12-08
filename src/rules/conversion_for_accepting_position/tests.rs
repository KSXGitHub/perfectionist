use super::family::{Family, comparison_kind};
use super::is_comparison;
use rustc_hir::BinOpKind;

/// One path operand decides the whole comparison, because std pairs a
/// path against an OS string or a `str` by delegating to `Path`'s own
/// equality. The rule's agreement check reads this in both directions,
/// so each pairing is held here.
#[test]
fn one_path_operand_makes_the_comparison_component_wise() {
    assert_eq!(comparison_kind(Family::Bytes, Family::Bytes), Family::Bytes);
    assert_eq!(comparison_kind(Family::Path, Family::Bytes), Family::Path);
    assert_eq!(comparison_kind(Family::Bytes, Family::Path), Family::Path);
    assert_eq!(comparison_kind(Family::Path, Family::Path), Family::Path);
}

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
