#![feature(register_tool)]
#![register_tool(perfectionist)]
#![allow(
    perfectionist::too_many_local_bindings,
    reason = "one body binds every single-letter shape on purpose"
)]
#![allow(dead_code, unused_variables, unused_assignments, dropping_copy_types, reason = "ui fixture")]

// Bad: generic type parameter with a single letter on a long function.
fn map_pairs<K, V>(input: Vec<(K, V)>) -> Vec<(V, K)> {
    let mut output = Vec::new();
    for (key, value) in input {
        output.push((value, key));
    }
    output
}

trait Trivial {
    fn done(&self);
}

// Bad: every trait impl with a single-letter generic is flagged.
impl<T> Trivial for Option<T> {
    fn done(&self) {}
}

// A generic on a method inside an impl is owned by the method,
// not by the impl. Both are flagged independently, and neither gets
// any structural exemption.
trait Convert {
    fn convert<U>(&self, value: U) -> U;
}

impl<T> Convert for Option<T> {
    // Bad: `U` is owned by the method, not by the impl.
    fn convert<U>(&self, value: U) -> U {
        value
    }
}

// Bad: trait impl with a single-letter generic.
impl<T> Iterator for Wrapper<T> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        if self.exhausted {
            return None;
        }
        self.exhausted = true;
        self.value.take()
    }
    fn count(self) -> usize {
        usize::from(self.value.is_some() && !self.exhausted)
    }
    fn last(self) -> Option<T> {
        if self.exhausted {
            None
        } else {
            self.value
        }
    }
    fn nth(&mut self, _index: usize) -> Option<T> {
        self.next()
    }
}

// Bad: single-letter generic on a free-standing item.
struct Wrapper<T> {
    value: Option<T>,
    exhausted: bool,
}

fn run() {
    // Bad: single-letter `let` binding outside test code.
    let m = 5_u32;
    // Good: `n` is in the default `let` exempt set.
    let n = 10_u32;

    let items = vec![3_i32, 1, 2];

    // Good: comparison closure with single-letter parameters as a single
    // expression callback.
    let mut sorted = items.clone();
    sorted.sort_by(|a, b| a.cmp(b));

    // Good: trivial wrapper closure (single method call on the parameter).
    let _doubled: Vec<i32> = sorted.iter().map(|x| x.abs()).collect();

    // Good: trivial wrapper closure (field access).
    let pairs = vec![Pair { left: 1, right: 2 }];
    let _lefts: Vec<i32> = pairs.iter().map(|p| p.left).collect();

    // Good: trivial wrapper closure with a deref peel, since
    // `(*s).method()` is still structurally a method call on the
    // parameter.
    let names = ["one", "two"];
    let _owned: Vec<String> = names.iter().map(|s| (*s).to_owned()).collect();

    // Good: macro-call body. `vec![x]` expands to
    // `<[_]>::into_vec(Box::new([x]))`, which doesn't pattern-match
    // any of the HIR-level trivial-wrapper arms, so the rule relies
    // on the body's expansion-origin span to recognise it.
    let _nested: Vec<Vec<i32>> = sorted.iter().copied().map(|x| vec![x]).collect();
    // Good: `n` is in the default closure-parameter exempt set, so the
    // body shape doesn't matter for this one: the conventional-name
    // filter exempts the closure before the trivial-wrapper check.
    let _shouted: Vec<String> = sorted.iter().map(|n| format!("{n}!")).collect();

    // Good: `i` is in the default closure-parameter exempt set
    // (index convention). The body slices `hex` by `i`, which is
    // not a trivial-wrapper shape, so the exempt set is what keeps
    // the closure quiet.
    let hex = "deadbeef";
    let _pairs: Vec<&str> = (0..hex.len() - 1)
        .step_by(2)
        .map(|i| &hex[i..i + 2])
        .collect();

    // Bad: the closure is an argument to a plain function call rather
    // than a method call, so the callee name is read off the callee's
    // path instead of a method segment. `apply` is not on the
    // trivial-callback list and `q * 2 + 1` is not a trivial wrapper,
    // so `q` fires.
    let _applied = apply(|q| q * 2 + 1);

    // Not flagged: a closure body that is a block holding only its tail
    // is measured as that tail, here a trivial wrapper (single method
    // call on the parameter). `apply` is not on the trivial-callback
    // list, so the wrapper shape is what keeps `q` quiet.
    let _wrapped = apply(|q| { q.abs() });

    // Good: a closure argument to a plain function call whose callee
    // path's final segment (`fold`) is on the trivial-callback list,
    // so the single-letter parameters stay quiet even though `a + b`
    // is not a trivial wrapper.
    let _folded = Iterator::fold(sorted.iter(), 0_i32, |a, b| a + b);

    // Bad: multi-statement closure body, single-letter parameter.
    let _formatted: Vec<String> = sorted
        .iter()
        .map(|t| {
            let label = format!("value {t}");
            label
        })
        .collect();

    let _used = m + n;
}

struct Pair {
    left: i32,
    right: i32,
}

// Takes a closure by value so a fixture can pass one to a plain
// function call rather than a method call.
fn apply<Callback: Fn(i32) -> i32>(f: Callback) -> i32 {
    f(1)
}

// Bad: single-letter function parameters outside the conventional set.
fn write_label(w: &mut String, t: &str) {
    w.push_str(t);
}

// Good: `n` is in the default function-parameter exempt set.
fn take_n(n: usize) -> usize {
    n + 1
}

// Good: `f` is in the default exempt set (formatter convention).
struct DisplayMe;
impl std::fmt::Display for DisplayMe {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DisplayMe")
    }
}

// Bad: single-letter `let` bindings outside the default exempt set.
fn fixtures() {
    let a = 1_u32;
    let b = 2_u32;
    let c = a + b;
    let _ = c;
}

fn main() {
    run();
}
