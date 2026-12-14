// run-rustfix
// rustfix-only-machine-applicable
// edition:2024
//
// What the fixer writes where it applies the split, and what it leaves
// alone. Each case it rewrites is a way the split could compile as
// something other than the closure it replaced, so the fixed form this
// fixture's `.diff` holds is compiled as well as compared.

#![feature(register_tool)]
#![register_tool(perfectionist)]
#![allow(dead_code, unused, reason = "ui fixture")]

fn wanted(line: &str) -> bool {
    !line.is_empty()
}

fn longer(line: &str, limit: usize) -> bool {
    line.len() > limit
}

fn shorter(line: &str, limit: usize) -> bool {
    line.len() < limit * 2
}

fn record(length: usize) {}

fn label(length: usize) -> &'static str {
    match length {
        0 => "empty",
        _ => "filled",
    }
}

// Bad: three tests rather than two, so the loop that lifts all but the
// last runs past one iteration.
fn three_tests(lines: std::vec::IntoIter<&'static str>) -> Vec<&'static str> {
    lines.filter(|line| wanted(line) && line.starts_with('#') && line.ends_with('!')).collect()
}

// Bad: a conjunct that is a disjunction keeps its own brackets, or the
// `||` would bind across the `&&` boundary the split removed.
fn holds_a_disjunction(lines: std::vec::IntoIter<&'static str>) -> Vec<&'static str> {
    lines.filter(|line| wanted(line) && (line.starts_with('#') || line.ends_with('!'))).collect()
}

// Bad: a `move` closure, so every closure the split writes needs the
// keyword or the capture is borrowed rather than copied. The last test
// keeps `any`, which hands back a `bool` where a `filter` spliced in its
// place would not.
fn moves_a_capture(limit: usize, mut lines: std::vec::IntoIter<&'static str>) -> bool {
    lines.any(move |line| longer(line, limit) && shorter(line, limit))
}

// Bad: a prefix-shaped adapter, whose tests lift into `take_while`
// rather than `filter`.
fn takes_a_prefix(lines: std::vec::IntoIter<&'static str>) -> Vec<&'static str> {
    lines.take_while(|line| wanted(line) && line.starts_with('#')).collect()
}

// Bad: an `Option` receiver, where the lift target is `Option::filter`.
fn an_option(line: Option<&'static str>) -> bool {
    line.is_some_and(|line| wanted(line) && line.starts_with('#'))
}

// Bad, and no fix: a predicate holding a comment, which the split would
// drop, so the rewrite is offered as advice and the fixer leaves it
// alone.
fn holds_a_comment(lines: std::vec::IntoIter<&'static str>) -> Vec<&'static str> {
    lines
        .filter(|line| wanted(line) /* both */ && line.starts_with('#'))
        .collect()
}

// Bad: the last step is a call taking the item, which `for_each` keeps as
// its own path.
fn chained_into_a_consumer(lines: std::vec::IntoIter<&'static str>) {
    lines.for_each(|line| record(line.trim().len()));
}

// Bad: the last step answers the `bool` that `any` asks for.
fn chained_into_a_predicate(mut lines: std::vec::IntoIter<&'static str>) -> bool {
    lines.any(|line| line.trim().is_empty())
}

// Bad: a step written with a turbofish, which the lifted path has to
// carry.
fn chained_with_a_turbofish(lines: std::vec::IntoIter<&'static str>) -> Vec<usize> {
    lines
        .filter_map(|line| line.trim().parse::<usize>().ok())
        .collect()
}

// Bad: an owned item, whose borrowing step keeps a closure of its own.
fn chained_from_an_owned_item(headers: std::vec::IntoIter<String>) -> Vec<&'static str> {
    headers.map(|header| label(header.len())).collect()
}

// Bad, and no fix: a `fold`, whose remaining closure the rewrite writes
// with a placeholder where the lifted item's name goes.
fn chained_into_a_fold(lines: std::vec::IntoIter<&'static str>) -> usize {
    lines.fold(0, |total, line| total + line.trim().len())
}

mod held {
    pub struct Wrapper(pub usize);

    impl Wrapper {
        pub fn value(self) -> usize {
            self.0
        }

        pub fn doubled(self) -> Wrapper {
            Wrapper(self.0 * 2)
        }
    }
}

// Bad, and no fix: two steps that are methods of a type this module does
// not import. The lifted paths name the type, so the rewrite comes with a
// `use` the reader may not want, and the fixer leaves both alone.
fn two_unimported_steps(items: Vec<held::Wrapper>) -> Vec<usize> {
    items
        .into_iter()
        .map(|wrapper| wrapper.doubled().value())
        .collect()
}

fn main() {}
