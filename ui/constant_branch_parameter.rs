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

// Bad: two parameters whose cases differ, so a function per case would
// be one per combination. The help names a parameter carrying the case
// rather than the split a single such parameter is told to make.
fn formatted(items: &[u32], verbose: bool, numbered: bool) -> u32 {
    let width = if verbose { 2 } else { 1 };
    if numbered { width + items.len() as u32 } else { width }
}

fn formatted_plain(items: &[u32]) -> u32 {
    formatted(items, false, false)
}

fn formatted_full(items: &[u32]) -> u32 {
    formatted(items, true, true)
}

// Bad: one parameter is always `true` and the other takes both values.
// Dropping a constant multiplies nothing, so only the one whose cases
// differ counts, and it is told to split rather than to name a case.
fn trimmed(items: &[u32], always: bool, numbered: bool) -> u32 {
    let base = if always { items.len() as u32 } else { 0 };
    if numbered { base + 1 } else { base }
}

fn trimmed_plain(items: &[u32]) -> u32 {
    trimmed(items, true, false)
}

fn trimmed_numbered(items: &[u32]) -> u32 {
    trimmed(items, true, true)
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

// Bad: the branch sits inside a closure, which is still this body
// choosing between two flows on its own parameter.
fn tally(items: &[u32], doubled: bool) -> u32 {
    items
        .iter()
        .map(|item| if doubled { item * 2 } else { *item })
        .sum()
}

fn tally_plain(items: &[u32]) -> u32 {
    tally(items, false)
}

fn tally_doubled(items: &[u32]) -> u32 {
    tally(items, true)
}

// Bad: a `match` guard decides on the parameter, the same choice an
// `if` inside the arm would make.
fn guarded(value: u32, strict: bool) -> u32 {
    match value {
        0 if strict => 1,
        other => other,
    }
}

fn guards_loosely(value: u32) -> u32 {
    guarded(value, false)
}

fn guards_strictly(value: u32) -> u32 {
    guarded(value, true)
}

// Bad: a `let ... else` chooses between the statements below it and the
// diverging block, so the parameter its initialiser reads picks a flow.
fn unpacked(key: u32, bound: Option<u32>) -> u32 {
    let Some(limit) = bound else {
        return key;
    };
    key.min(limit)
}

fn unpacked_free(key: u32) -> u32 {
    unpacked(key, None)
}

fn unpacked_bound(key: u32) -> u32 {
    unpacked(key, Some(4))
}

// Bad: lowering an `async fn` moves the body into a coroutine, and the
// branch the coroutine holds is still this parameter's.
async fn rendered(items: &[u32], verbose: bool) -> u32 {
    if verbose { items.len() as u32 } else { 0 }
}

async fn renders(items: &[u32]) -> u32 {
    rendered(items, true).await + rendered(items, true).await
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

// Bad: a `const` settles the value where it is written rather than at
// the call, so no caller decides this parameter.
const VERBOSE: bool = true;

fn const_argument(items: &[u32], verbose: bool) -> u32 {
    if verbose { items.len() as u32 } else { 0 }
}

fn passes_const(items: &[u32]) -> u32 {
    const_argument(items, VERBOSE) + const_argument(items, VERBOSE)
}

// Bad: a `const` holding `None` counts as `None`, since a `const` is
// read from the expression it is written as.
const NO_LIMIT: Option<u32> = None;

fn const_option_argument(key: u32, limit: Option<u32>) -> u32 {
    match limit {
        Some(cap) => key.min(cap),
        None => key,
    }
}

fn passes_const_option(key: u32) -> u32 {
    const_option_argument(key, NO_LIMIT) + const_option_argument(key, NO_LIMIT)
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

// Not flagged: the body passes the parameter on instead of deciding
// anything on it, so splitting this function would leave the two halves
// identical.
fn relay(machine: &mut Machine, on: bool) {
    machine.toggle(on);
}

fn relays(machine: &mut Machine) {
    relay(machine, true);
    relay(machine, false);
}

// Not flagged: the body derives a new value from the parameter instead
// of copying it, and the rule follows only a copy. The parameter is as
// fixed here as in any case this rule reports, so this is one it
// misses.
fn negated(items: &[u32], quiet: bool) -> u32 {
    let verbose = !quiet;
    if verbose { items.len() as u32 } else { 0 }
}

fn negates(items: &[u32]) -> u32 {
    negated(items, true) + negated(items, false)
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

// Bad: a macro the body invokes writes the branch, which is still this
// body choosing a flow on its parameter. The rule's macro guards spare
// code the author did not write, and `assert!(flag)` is code they did.
fn asserted(flag: bool) -> u32 {
    assert!(flag);
    1
}

fn asserts() -> u32 {
    asserted(true) + asserted(true)
}

// Bad: the body declares a binding without an initialiser and assigns
// it in a statement of its own, which the walk over the body passes
// through on its way to the `if` that reads `verbose`.
fn staged(items: &[u32], verbose: bool) -> u32 {
    let width: u32;
    width = items.len() as u32;
    if verbose { width } else { 0 }
}

fn stages(items: &[u32]) -> u32 {
    staged(items, true) + staged(items, false)
}

struct Limits {
    cap: fn(u32) -> Option<u32>,
}

// Not flagged: the argument is a call through a function pointer
// `Limits` holds, so its callee names no constructor and what the call
// yields is decided where the call is made.
fn capped(key: u32, limit: Option<u32>) -> u32 {
    match limit {
        Some(cap) => key.min(cap),
        None => key,
    }
}

fn caps(key: u32, limits: &Limits) -> u32 {
    capped(key, (limits.cap)(key)) + capped(key, (limits.cap)(key))
}

fn checked(flag: bool) -> Result<u32, ()> {
    if flag { Ok(1) } else { Err(()) }
}

async fn fetch(flag: bool) -> u32 {
    u32::from(flag)
}

fn entries(flag: bool) -> Vec<u32> {
    vec![u32::from(flag)]
}

// Not flagged: `?` lowers to a `match` on what the call returns, and
// the parameter is only an argument of that call, so splitting this
// function would leave the two halves identical.
fn tried(flag: bool) -> Result<u32, ()> {
    let value = checked(flag)?;
    Ok(value + 1)
}

fn tries() -> Result<u32, ()> {
    Ok(tried(true)? + tried(false)?)
}

// Not flagged: `.await` lowers to a `match` on the future the call
// returns, and the parameter is only an argument of that call.
async fn awaited(flag: bool) -> u32 {
    fetch(flag).await + 1
}

async fn awaits() -> u32 {
    awaited(true).await + awaited(false).await
}

// Not flagged: a `for` loop lowers to a `match` on the iterator the
// call returns, and the parameter is only an argument of that call.
fn looped(flag: bool) -> u32 {
    let mut sum = 0;
    for entry in entries(flag) {
        sum += entry;
    }
    sum
}

fn loops() -> u32 {
    looped(true) + looped(false)
}

// Bad: `?` applied to the parameter itself picks the early return from
// the parameter's own variant, which is a branch on it.
fn bumped(key: Option<u32>) -> Option<u32> {
    let value = key?;
    Some(value + 1)
}

fn bumps() -> Option<u32> {
    bumped(None).or(bumped(Some(1)))
}

// Bad: the chain of method calls `?` is applied to starts from the
// parameter, so the variant `?` picks by is the parameter's own.
fn bumped_ref(key: Option<u32>) -> Option<u32> {
    let value = key.as_ref().copied()?;
    Some(value + 1)
}

fn bumps_ref() -> Option<u32> {
    bumped_ref(None).or(bumped_ref(Some(1)))
}

impl Machine {
    fn checked(&self, flag: bool) -> Result<u32, ()> {
        if flag { Ok(self.state) } else { Err(()) }
    }
}

// Not flagged: the method call `?` is applied to starts from the machine,
// and the parameter is only an argument of it, so splitting this
// function would leave the two halves identical.
fn tried_method(machine: &Machine, flag: bool) -> Result<u32, ()> {
    let value = machine.checked(flag)?;
    Ok(value + 1)
}

fn tries_method(machine: &Machine) -> Result<u32, ()> {
    Ok(tried_method(machine, true)? + tried_method(machine, false)?)
}

// Bad: a `for` loop over an `Option` parameter runs its body once or
// not at all, picked by the parameter's own variant.
#[expect(for_loops_over_fallibles, reason = "the loop is the shape under test")]
fn drained(total: u32, extra: Option<u32>) -> u32 {
    let mut sum = total;
    for value in extra {
        sum += value;
    }
    sum
}

fn drains(total: u32) -> u32 {
    drained(total, None) + drained(total, Some(1))
}

// Bad: the call `?` is applied to holds an `if` on the parameter, which
// is a branch the body writes, wherever it sits.
fn tried_inner(flag: bool, strict: bool) -> Result<u32, ()> {
    let value = checked(if strict { flag } else { true })?;
    Ok(value)
}

fn tries_inner(flag: bool) -> Result<u32, ()> {
    Ok(tried_inner(flag, true)? + tried_inner(flag, false)?)
}

// Bad: a `match` the author writes on a call reads the parameter
// wherever its scrutinee names it, a call's argument included.
fn matched_inline(flag: bool) -> u32 {
    match checked(flag) {
        Ok(value) => value,
        Err(()) => 0,
    }
}

fn matches_inline() -> u32 {
    matched_inline(true) + matched_inline(false)
}

// Not flagged: binding what the call returns before matching on it
// leaves a binding computed from the parameter, which the rule does not
// follow. The program is the one `matched_inline` holds, so this is one
// the rule misses.
fn matched_bound(flag: bool) -> u32 {
    let result = checked(flag);
    match result {
        Ok(value) => value,
        Err(()) => 0,
    }
}

fn matches_bound() -> u32 {
    matched_bound(true) + matched_bound(false)
}

fn main() {}
