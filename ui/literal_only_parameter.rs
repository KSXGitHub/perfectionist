// edition:2024
#![feature(register_tool)]
#![register_tool(perfectionist)]
#![allow(dead_code, unused, reason = "ui fixture")]

fn work(value: u32) -> u32 {
    value
}

// Bad: every caller hard-codes `verbose`, and they disagree, so this is
// two functions sharing a body.
fn render(items: &[u32], verbose: bool) -> u32 {
    let total: u32 = items.iter().sum();
    if verbose { work(total) + items.len() as u32 } else { work(total) }
}

fn list(items: &[u32]) -> u32 {
    render(items, false)
}

fn list_verbose(items: &[u32]) -> u32 {
    render(items, true)
}

// Bad: every caller passes the same literal, so the parameter is a
// constant.
fn emit(value: u32, trailing_newline: bool) -> u32 {
    if trailing_newline { work(value) + 1 } else { work(value) }
}

fn emit_all(values: &[u32]) -> u32 {
    values.iter().map(|value| emit(*value, true)).sum()
}

// Bad: an `Option` parameter that is only ever `Some(..)` or `None`.
fn lookup(key: u32, fallback: Option<u32>) -> u32 {
    match fallback {
        Some(value) => work(key) + value,
        None => work(key),
    }
}

fn lookup_strict(key: u32) -> u32 {
    lookup(key, None)
}

fn lookup_lenient(key: u32) -> u32 {
    lookup(key, Some(0))
}

// Bad: every caller wraps its argument in `Some`, and the values differ,
// so there is no one value to inline and the `Option` is what to drop.
fn scaled(value: u32, factor: Option<u32>) -> u32 {
    match factor {
        Some(by) => work(value) * by,
        None => work(value),
    }
}

fn doubled(value: u32) -> u32 {
    scaled(value, Some(2))
}

fn tripled(value: u32) -> u32 {
    scaled(value, Some(3))
}

// Bad: a method's parameter is judged by the arguments its call sites
// pass, the receiver counting as parameter zero, so a `self.step(..)`
// call and a UFCS one are both counted.
struct Machine {
    state: u32,
}

impl Machine {
    fn step(&mut self, reset: bool) {
        if reset {
            self.state = 0;
        }
        self.state += 1;
    }

    fn run(&mut self) {
        self.step(true);
        self.step(false);
        Machine::step(self, false);
    }
}

// Not flagged: the signature leaves the parameter unnamed, so the
// diagnostic would have nothing to call it.
fn unnamed(_: bool) -> u32 {
    1
}

fn unnamed_callers() -> u32 {
    unnamed(true) + unnamed(false)
}

// Not flagged: an `async fn` lowers an unnamed parameter to a binding
// of the name `_`, so the name rather than the pattern is what leaves
// the diagnostic nothing to call it.
async fn unnamed_async(_: bool) -> u32 {
    1
}

async fn unnamed_async_callers() -> u32 {
    unnamed_async(true).await + unnamed_async(false).await
}

// Not flagged: the symbol is in the export table, so code outside Rust
// calls it with whatever it likes.
#[unsafe(no_mangle)]
extern "C" fn ffi_callback(verbose: bool) -> u32 {
    if verbose { 1 } else { 0 }
}

fn calls_ffi() -> u32 {
    ffi_callback(true) + ffi_callback(true)
}

// Not flagged: a `const` of the same value is a path rather than a
// literal, so the rule reads it as computed. Nothing about the
// parameter has changed, which is why the rationale argues against
// taking this route to quieten the rule.
const VERBOSE: bool = true;

fn const_argument(items: &[u32], verbose: bool) -> u32 {
    if verbose { items.len() as u32 } else { 0 }
}

fn passes_const(items: &[u32]) -> u32 {
    const_argument(items, VERBOSE) + const_argument(items, VERBOSE)
}

// Not flagged: a caller computes the value.
fn forwarded(items: &[u32], verbose: bool) -> u32 {
    if verbose { items.len() as u32 } else { 0 }
}

fn forward(items: &[u32], quiet: bool) -> u32 {
    forwarded(items, !quiet) + forwarded(items, true)
}

// Not flagged: the function is also used as a value, so its callers cannot
// all be seen.
fn as_value(flag: bool) -> u32 {
    if flag { 1 } else { 0 }
}

fn uses_value() -> u32 {
    let function = as_value;
    as_value(true) + function(false)
}

// Not flagged: a trait fixes the signature of its methods, so a method
// of an impl of one is left alone.
trait Toggle {
    fn toggle(&mut self, on: bool);
}

impl Toggle for Machine {
    fn toggle(&mut self, on: bool) {
        self.state = u32::from(on);
    }
}

fn toggles(machine: &mut Machine) {
    machine.toggle(true);
}

// Not flagged: a trait fixes the signature of the methods it gives a
// default body.
trait Describe {
    fn describe(&self, verbose: bool) -> u32 {
        if verbose { 2 } else { 1 }
    }
}

impl Describe for Machine {}

fn describes(machine: &Machine) -> u32 {
    machine.describe(true)
}

// Not flagged: never called, so nothing can be said.
fn uncalled(flag: bool) -> u32 {
    if flag { 1 } else { 0 }
}

// Not flagged: the literal is written in the macro's body, so the
// expansion produces it and the rule counts it as computed.
fn from_macro_body(flag: bool) -> u32 {
    if flag { 1 } else { 0 }
}

macro_rules! call_with_true {
    () => {
        from_macro_body(true)
    };
}

fn calls_macro_body() -> u32 {
    call_with_true!() + call_with_true!()
}

// Bad: the literal is written at the macro's call site rather than in
// its body, so passing it through an `expr` fragment leaves it the
// literal the author wrote.
fn through_macro(flag: bool) -> u32 {
    if flag { 1 } else { 0 }
}

macro_rules! call_with {
    ($flag:expr) => {
        through_macro($flag)
    };
}

fn calls_through_macro() -> u32 {
    call_with!(true) + call_with!(false)
}

fn main() {}
