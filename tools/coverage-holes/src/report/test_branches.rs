//! The conditions that never had one of their values.

use super::test_fixtures::{file, line_segments, parse};
use super::{Condition, Never, Position};
use serde_json::json;

fn condition(line: u32, column: u32, last_line: u32, never: Never) -> Condition {
    Condition {
        start: Position { line, column },
        last_line,
        never,
    }
}

/// A condition that was only ever true, or only ever false, never had the
/// other value. One that was true at times and false at others is no
/// hole.
#[test]
fn condition_never_true_or_never_false() {
    let coverage = parse(vec![file(
        "src/lib.rs",
        line_segments(&[(3, 6), (4, 2), (5, 2)]),
        json!([
            [3, 8, 3, 20, 5, 1, 0, 0, 4],
            [4, 8, 5, 20, 0, 2, 0, 0, 4],
            [5, 8, 5, 20, 2, 0, 0, 0, 4],
        ]),
    )])
    .expect("the export parses");
    let file = coverage.file("src/lib.rs").expect("listed");
    assert_eq!(
        file.conditions(),
        [
            condition(4, 8, 5, Never::True),
            condition(5, 8, 5, Never::False),
        ],
    );
}

/// A condition never evaluated on a line that ran, as when the left
/// operand of `||` was always true, is a hole of its own unless a region
/// that never ran starts where it does, which is the same hole.
#[test]
fn condition_never_evaluated_on_a_line_that_ran() {
    let coverage = parse(vec![file(
        "src/lib.rs",
        json!([
            [3, 1, 2, true, true, false],
            [3, 8, 0, true, true, false],
            [3, 12, 2, true, false, false],
            [3, 14, 0, false, false, false],
        ]),
        json!([[3, 2, 3, 6, 0, 0, 0, 0, 4], [3, 8, 3, 12, 0, 0, 0, 0, 4]]),
    )])
    .expect("the export parses");
    let file = coverage.file("src/lib.rs").expect("listed");
    assert_eq!(file.conditions(), [condition(3, 2, 3, Never::Evaluated)]);
}

/// Every condition on a line that never ran was never evaluated, and the
/// line is the hole rather than the condition. A condition on a line that
/// holds no code is left out as well.
#[test]
fn condition_on_a_line_never_run_left_out() {
    let coverage = parse(vec![file(
        "src/lib.rs",
        line_segments(&[(4, 0)]),
        json!([[4, 8, 4, 12, 0, 0, 0, 0, 4], [6, 8, 6, 12, 0, 0, 0, 0, 4]]),
    )])
    .expect("the export parses");
    let file = coverage.file("src/lib.rs").expect("listed");
    assert_eq!(file.conditions(), []);
}

/// A condition with a branch for each instantiation of its function, or
/// for each binary that compiles its file, counts the sum of them. Among
/// them can be a branch that counts 0 both ways, such as one llvm-cov's
/// text report prints as `[Folded - Ignored]`.
#[test]
fn branches_of_one_condition_add_up() {
    let coverage = parse(vec![file(
        "src/lib.rs",
        line_segments(&[(3, 9), (4, 9)]),
        json!([
            [3, 8, 3, 20, 3, 0, 0, 0, 4],
            [3, 8, 3, 20, 0, 5, 0, 0, 4],
            [4, 8, 4, 20, 0, 4, 0, 0, 4],
            [4, 8, 4, 20, 0, 0, 0, 0, 4],
        ]),
    )])
    .expect("the export parses");
    let file = coverage.file("src/lib.rs").expect("listed");
    assert_eq!(file.conditions(), [condition(4, 8, 4, Never::True)]);
}

#[test]
fn conditions_in_order_of_where_they_start() {
    let coverage = parse(vec![file(
        "src/lib.rs",
        line_segments(&[(1, 1), (2, 1)]),
        json!([
            [2, 4, 2, 9, 1, 0, 0, 0, 4],
            [1, 9, 1, 12, 1, 0, 0, 0, 4],
            [1, 4, 1, 7, 0, 1, 0, 0, 4],
        ]),
    )])
    .expect("the export parses");
    let file = coverage.file("src/lib.rs").expect("listed");
    assert_eq!(
        file.conditions(),
        [
            condition(1, 4, 1, Never::True),
            condition(1, 9, 1, Never::False),
            condition(2, 4, 2, Never::False),
        ],
    );
}
