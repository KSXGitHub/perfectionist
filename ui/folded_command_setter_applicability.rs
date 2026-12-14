// run-rustfix
// rustfix-only-machine-applicable
// aux-build:command_extra.rs
// edition:2024
//
// When the suggestion is a fix and when it is only advice. The rewrite
// moves the receiver past the initial value, so it is applied only
// where that cannot change what either of them sees.

#![feature(register_tool)]
#![register_tool(perfectionist)]
#![allow(dead_code, unused, reason = "ui fixture")]

extern crate command_extra;
extern crate command_extra as renamed_extra;

use command_extra::CommandExtra;
use std::ffi::OsStr;
use std::process::Command;

const VARS: &[&str] = &["A", "B"];

// Bad: an `iter` of the linted crate's own, so the fix is withheld.
struct Weird(Vec<String>);

impl Weird {
    fn iter(&self) -> std::slice::Iter<'_, String> {
        self.0.iter()
    }
}

fn local_iter(weird: Weird) {
    let _ = weird
        .iter()
        .fold(Command::new("ls"), CommandExtra::without_env);
}

// Bad: an inherent `into_iter` shadowing the trait, so the call is kept
// and the fix withheld.
struct Shadow(Vec<String>);

impl Shadow {
    fn into_iter(self) -> std::vec::IntoIter<String> {
        self.0.into_iter()
    }
}

fn shadowing_into_iter(shadow: Shadow) {
    let _ = shadow
        .into_iter()
        .fold(Command::new("ls"), CommandExtra::without_env);
}

// Bad: an argument-less call that mutates, and is not std's, so the fix
// is withheld.
struct Queue(Vec<String>);

impl Queue {
    fn drain_all(&mut self) -> std::vec::Drain<'_, String> {
        self.0.drain(..)
    }

    fn take_all(&mut self) -> std::vec::IntoIter<String> {
        std::mem::take(&mut self.0).into_iter()
    }
}

fn mutating_receiver(mut queue: Queue) {
    let _ = queue
        .drain_all()
        .fold(Command::new("ls"), CommandExtra::without_env);
}

// Bad: a mutating receiver whose change the initial value reads, so the
// two orders differ and the fix is withheld.
fn mutating_receiver_observed(mut queue: Queue) {
    let _ = queue.take_all().fold(
        Command::new(format!("ls{}", queue.0.len())),
        CommandExtra::without_env,
    );
}

// Bad: an initial value that binds looser than a method call, so the
// suggestion has to bracket it.
fn looser_initial(command: Box<Command>) {
    let _ = VARS.iter().fold(*command, CommandExtra::without_env);
}

struct Literal {
    inner: Command,
}

impl CommandExtra for Literal {
    fn with_current_dir(self, _dir: impl AsRef<std::path::Path>) -> Self {
        self
    }
    fn with_env(self, _key: impl AsRef<OsStr>, _value: impl AsRef<OsStr>) -> Self {
        self
    }
    fn without_env(self, _key: impl AsRef<OsStr>) -> Self {
        self
    }
    fn with_no_env(self) -> Self {
        self
    }
    fn with_arg(self, _arg: impl AsRef<OsStr>) -> Self {
        self
    }
    fn with_stdin(self, _stdio: std::process::Stdio) -> Self {
        self
    }
    fn with_stdout(self, _stdio: std::process::Stdio) -> Self {
        self
    }
    fn with_stderr(self, _stdio: std::process::Stdio) -> Self {
        self
    }
}

// Bad: a struct-literal initial value where the call is a scrutinee.
// Unbracketed, `Literal { inner }.without_envs(..)` would read as the
// start of the match's block and not parse, so the suggestion brackets
// it.
fn struct_literal_initial(inner: Command) {
    match VARS.iter().fold(Literal { inner }, CommandExtra::without_env) {
        _ => {}
    }
}

// Not flagged: a fold inside a `macro_rules!` of this crate's own. The
// suggestion would replace the definition with text read from a call
// site, and two invocations would earn two suggestions at one span.
macro_rules! scrub {
    ($start:expr) => {
        VARS.iter().fold($start, CommandExtra::without_env)
    };
}

fn in_a_macro_body() {
    let start = Command::new("ls");
    let _ = scrub!(start);
}

// Bad: an overloaded `Deref` written as `*`. Reaching the place runs
// the `deref` body, and the rewrite moves that past the initial value,
// so the fix is withheld.
struct Counted(Vec<String>);

struct Noisy(Counted);

impl std::ops::Deref for Noisy {
    type Target = Counted;

    fn deref(&self) -> &Counted {
        DEREFS.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        &self.0
    }
}

impl<'a> IntoIterator for &'a Counted {
    type Item = &'a String;
    type IntoIter = std::slice::Iter<'a, String>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

static DEREFS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn overloaded_deref(noisy: Noisy) {
    let _ = (*noisy)
        .into_iter()
        .fold(Command::new("ls"), CommandExtra::without_env);
}

// Bad: an overloaded `Deref` that method resolution inserts itself, with
// no `*` written. The initial value reads the counter the `deref` body
// bumps, so the two orders build different commands, and the fix is
// withheld.
fn overloaded_deref_by_autoderef(noisy: Noisy) {
    let _ = noisy.into_iter().fold(
        Command::new(format!(
            "ls{}",
            DEREFS.load(std::sync::atomic::Ordering::SeqCst)
        )),
        CommandExtra::without_env,
    );
}

// An iterator that is `Copy`, so a by-value receiver is copied when it
// is evaluated and keeps the value it had then.
#[derive(Clone, Copy)]
struct Countdown(u8);

impl Iterator for Countdown {
    type Item = &'static str;

    fn next(&mut self) -> Option<&'static str> {
        let remaining = self.0.checked_sub(1)?;
        self.0 = remaining;
        Some("A")
    }
}

fn exhaust(countdown: &mut Countdown) -> Command {
    countdown.0 = 0;
    Command::new("ls")
}

// Bad: a place the initial value writes. The fold copies `countdown`
// before `exhaust` empties it; the plural would copy it afterwards and
// fold over nothing.
fn place_written_by_the_initial(mut countdown: Countdown) -> Command {
    countdown.fold(exhaust(&mut countdown), CommandExtra::without_env)
}

// Bad: a place the initial value only reads. A read cannot change what
// the receiver copies, so the fix is applied.
fn place_read_by_the_initial(countdown: Countdown) -> Command {
    countdown.fold(
        Command::new(countdown.0.to_string()),
        CommandExtra::without_env,
    )
}

// Bad: a std call that panics on its caller's behalf. `unwrap` panics
// before the initial value runs in the fold and after it in the plural,
// so the fix is withheld.
fn panicking_receiver(names: Option<std::vec::IntoIter<String>>) -> Command {
    names
        .unwrap()
        .fold(Command::new("ls"), CommandExtra::without_env)
}

struct Job {
    removed: &'static [&'static str],
}

impl Job {
    fn into_base(self) -> Command {
        Command::new("ls")
    }
}

// Bad: an initial value that consumes the place the receiver is rooted
// at. The fold reads `job.removed` before `job` is moved and the plural
// would read it after, so the fix is withheld.
fn moved_root(job: Job) -> Command {
    job.removed
        .iter()
        .fold(job.into_base(), CommandExtra::without_env)
}

// Bad: an initial value whose type the folder supplies. As the plural's
// receiver, `into` would convert into nothing in particular, so the fix
// is withheld.
fn inferred_initial(start: Command) -> Command {
    VARS.iter().fold(start.into(), Command::without_env)
}

// Bad: a closure folder whose annotation is all that fixes the item
// type. The suggestion drops the closure, so the fix is withheld.
fn item_annotated() -> Command {
    let names = Vec::new();
    names
        .iter()
        .fold(Command::new("ls"), |command, name: &&str| command.with_arg(name))
}

// Bad: a comment the suggestion has no place for, so the fix is
// withheld.
fn dropped_comment() -> Command {
    VARS.iter()
        // kept only by hand
        .fold(Command::new("ls"), CommandExtra::without_env)
}

// Bad: the trait is not in scope at the call site, so the plural the
// suggestion names would not resolve. The receiver is a place whose call
// is std's, so only the import withholds the fix.
mod trait_not_in_scope {
    use super::VARS;
    use std::process::Command;

    fn fold(command: Command) -> Command {
        VARS.iter()
            .fold(command, command_extra::CommandExtra::without_env)
    }
}

// Bad: the trait is not in scope where the crate goes by another name,
// so the import the help names is spelled as the folder spells the
// trait.
mod renamed_crate {
    use super::VARS;
    use std::process::Command;

    fn fold(command: Command) -> Command {
        VARS.iter()
            .fold(command, renamed_extra::CommandExtra::without_env)
    }
}

// A `Deref` the linted crate writes, which every place reached through
// it runs.
struct Backwards(Vec<String>);

impl std::ops::Deref for Backwards {
    type Target = Vec<String>;

    fn deref(&self) -> &Vec<String> {
        &self.0
    }
}

// Bad: `iter` reached through a `Deref` of the linted crate's own, which
// the rewrite would run after the initial value, so the fix is withheld.
fn user_deref(names: &Backwards) -> Command {
    names.iter().fold(Command::new("user-deref"), CommandExtra::without_env)
}

// A `static mut`, which anything can write, a call the initial value
// makes included.
static mut STATIC_COUNTDOWN: Countdown = Countdown(1);

// Bad: a `static mut` receiver, so the fix is withheld.
fn static_mut_place() -> Command {
    unsafe { STATIC_COUNTDOWN.fold(Command::new("static-mut-place"), CommandExtra::without_env) }
}

// Bad: a place the initial value assigns to directly, so the fix is
// withheld.
fn assigned_place(mut countdown: Countdown) -> Command {
    countdown.fold({ countdown.0 = 0; Command::new("assigned-place") }, CommandExtra::without_env)
}

// Bad: a captured place the initial value writes inside a closure, so the
// fix is withheld.
fn written_in_closure(mut countdown: Countdown) -> impl FnMut() -> Command {
    move || countdown.fold(exhaust(&mut countdown), CommandExtra::without_env)
}

// Bad: a copy read through a reference the body took of a local, which
// the initial value then borrows mutably, so the fix is withheld. The
// fold copies `*view` first, and the plural would borrow first, which is
// `E0502`.
fn aliased_copy(mut countdown: Countdown) -> Command {
    let view = &countdown;
    view.fold(exhaust(&mut countdown), CommandExtra::without_env)
}

struct Config {
    flags: [&'static str; 2],
}

fn clear_flags(config: &mut Config) -> Command {
    config.flags = ["", ""];
    Command::new("ls")
}

// Bad: a reference to a local the initial value borrows mutably, whose
// `'static` field is what the receiver keeps, so the fix is withheld.
fn aliased_static_items(mut config: Config) -> Command {
    let view = &config;
    view.flags.into_iter().fold(clear_flags(&mut config), CommandExtra::with_arg)
}

// Bad: a copy read through a raw pointer, which can point anywhere, so
// the fix is withheld.
unsafe fn raw_copy(countdown: *const Countdown) -> Command {
    unsafe { (*countdown).fold(Command::new("raw-copy"), CommandExtra::without_env) }
}

struct Names {
    names: Vec<String>,
}

struct Handle(Names);

impl std::ops::Deref for Handle {
    type Target = Names;

    fn deref(&self) -> &Names {
        &self.0
    }
}

// Bad: a `Deref` of the linted crate's own on the way to a field, rather
// than on the place the call runs on, so the fix is withheld.
fn deref_under_field(handle: Handle) -> Command {
    handle.names.iter().fold(Command::new("deref-under-field"), CommandExtra::without_env)
}

// Bad: a `Deref` the standard library wrote that calls the linted
// crate's own: `Pin`'s calls `Backwards`'s, so the fix is withheld.
fn pinned_deref(names: std::pin::Pin<Backwards>) -> Command {
    names.iter().fold(Command::new("pinned-deref"), CommandExtra::without_env)
}

// A `LazyLock`, whose first `Deref` runs the linted crate's initializer,
// and whose state a shared reference can write.
static LAZY: std::sync::LazyLock<Vec<String>> = std::sync::LazyLock::new(|| vec!["A".to_owned()]);

// Bad: a receiver reached through a `LazyLock`, so the fix is withheld.
fn lazy_lock() -> Command {
    LAZY.iter().fold(Command::new("lazy-lock"), CommandExtra::without_env)
}

fn reset(cell: &std::cell::Cell<std::vec::IntoIter<String>>) -> Command {
    cell.set(Vec::new().into_iter());
    Command::new("ls")
}

// Bad: a write through a shared reference, which leaves `cell` itself
// unmutated as far as the borrow checker is concerned, so the fix is
// withheld.
fn interior_mutable(cell: std::cell::Cell<std::vec::IntoIter<String>>) -> Command {
    cell.take().fold(reset(&cell), CommandExtra::without_env)
}

struct Borrowed(Vec<String>);

impl<'a> IntoIterator for &'a Borrowed {
    type Item = &'a String;
    type IntoIter = std::slice::Iter<'a, String>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

// Bad: a std trait's method whose body is the linted crate's own:
// `Borrowed`'s `into_iter`, so the fix is withheld.
fn user_into_iter(borrowed: Borrowed) -> Command {
    borrowed.into_iter().fold(Command::new("user-into-iter"), CommandExtra::without_env)
}

struct Item(String);

impl Clone for Item {
    fn clone(&self) -> Self {
        Item(self.0.clone())
    }
}

impl AsRef<OsStr> for Item {
    fn as_ref(&self) -> &OsStr {
        self.0.as_ref()
    }
}

// Bad: a std method that runs the linted crate's own code: cloning a
// `vec::IntoIter` clones each item, and `Item`'s `clone` is this
// crate's, so the fix is withheld.
fn user_item_clone(items: std::vec::IntoIter<Item>) -> Command {
    items.clone().fold(Command::new("user-item-clone"), CommandExtra::without_env)
}

// Bad: `into` through a binding that names no type, so the fix is
// withheld.
fn inferred_binding(names: &[&str]) -> Command {
    let inferred_binding = Command::new("ls").into();
    names.iter().fold(inferred_binding, Command::without_env)
}

// Bad: a closure parameter that names no type, so the fix is withheld.
fn inferred_closure_parameter(names: &'static [&'static str]) -> impl Fn(Command) -> Command {
    |inferred_closure_parameter| names.iter().fold(inferred_closure_parameter, Command::without_env)
}

// Bad: a `let` pattern binding that names no type, so the fix is
// withheld.
fn inferred_let_pattern(names: &[&str]) -> Command {
    let (inferred_let_pattern, _) = (Command::new("ls").into(), 0);
    names.iter().fold(inferred_let_pattern, Command::without_env)
}

// Bad: a `match` arm binding that names no type, so the fix is withheld.
fn inferred_match_arm(names: &[&str]) -> Command {
    match Command::new("ls").into() {
        inferred_match_arm => names.iter().fold(inferred_match_arm, Command::without_env),
    }
}

// Bad: a branch that diverges, which fixes no type, beside one whose type
// the fold supplies, so the fix is withheld.
fn diverging_branch(names: &[&str], flag: bool, diverging_branch: Command) -> Command {
    names.iter().fold(if flag { diverging_branch.into() } else { todo!() }, Command::without_env)
}

// Bad: the item type fixed only by a turbofish on `fold`, which the
// suggestion drops, so the fix is withheld.
fn turbofish() -> Command {
    let names = Vec::new();
    names.into_iter().fold::<Command, fn(Command, &'static str) -> Command>(Command::new("turbofish"), CommandExtra::with_arg)
}

struct Defaults {
    defaults: &'static [&'static str],
}

impl CommandExtra for Defaults {
    fn with_current_dir(self, _dir: impl AsRef<std::path::Path>) -> Self {
        self
    }
    fn with_env(self, _key: impl AsRef<OsStr>, _value: impl AsRef<OsStr>) -> Self {
        self
    }
    fn without_env(self, _key: impl AsRef<OsStr>) -> Self {
        self
    }
    fn with_no_env(self) -> Self {
        self
    }
    fn with_arg(self, _arg: impl AsRef<OsStr>) -> Self {
        self
    }
    fn with_stdin(self, _stdio: std::process::Stdio) -> Self {
        self
    }
    fn with_stdout(self, _stdio: std::process::Stdio) -> Self {
        self
    }
    fn with_stderr(self, _stdio: std::process::Stdio) -> Self {
        self
    }
}

// Bad: an initial value that is the receiver's root, moved into the fold
// after the receiver has borrowed through it, so the fix is withheld. The
// plural would move it first, which is `E0382`.
fn initial_root(initial_is_the_root: Defaults) -> Defaults {
    initial_is_the_root.defaults.iter().fold(initial_is_the_root, CommandExtra::with_arg)
}

const OVERRIDDEN_VARS: &[&str] = &["a"];

// A type whose impl writes its own body for the plural.
struct Overriding;

impl CommandExtra for Overriding {
    fn with_current_dir(self, _dir: impl AsRef<std::path::Path>) -> Self {
        self
    }
    fn with_env(self, _key: impl AsRef<OsStr>, _value: impl AsRef<OsStr>) -> Self {
        self
    }
    fn without_env(self, _key: impl AsRef<OsStr>) -> Self {
        self
    }
    fn with_no_env(self) -> Self {
        self
    }
    fn with_arg(self, _arg: impl AsRef<OsStr>) -> Self {
        self
    }
    fn with_stdin(self, _stdio: std::process::Stdio) -> Self {
        self
    }
    fn with_stdout(self, _stdio: std::process::Stdio) -> Self {
        self
    }
    fn with_stderr(self, _stdio: std::process::Stdio) -> Self {
        self
    }
    fn without_envs<Keys>(self, _keys: Keys) -> Self
    where
        Keys: IntoIterator,
        Keys::Item: AsRef<OsStr>,
    {
        self
    }
}

// Bad: the accumulator's impl writes its own body for the plural, so the
// fix is withheld. The override keeps the trait's signature, so the
// rewrite would compile, but it would run that body in place of the fold.
fn overriding(overriding: Overriding) -> Overriding {
    OVERRIDDEN_VARS.iter().fold(overriding, CommandExtra::without_env)
}

const AMBIGUOUS_VARS: &[&str] = &["a"];

struct Ambiguous;

impl CommandExtra for Ambiguous {
    fn with_current_dir(self, _dir: impl AsRef<std::path::Path>) -> Self {
        self
    }
    fn with_env(self, _key: impl AsRef<OsStr>, _value: impl AsRef<OsStr>) -> Self {
        self
    }
    fn without_env(self, _key: impl AsRef<OsStr>) -> Self {
        self
    }
    fn with_no_env(self) -> Self {
        self
    }
    fn with_arg(self, _arg: impl AsRef<OsStr>) -> Self {
        self
    }
    fn with_stdin(self, _stdio: std::process::Stdio) -> Self {
        self
    }
    fn with_stdout(self, _stdio: std::process::Stdio) -> Self {
        self
    }
    fn with_stderr(self, _stdio: std::process::Stdio) -> Self {
        self
    }
}

trait SameName {
    fn without_envs<Keys: IntoIterator>(self, keys: Keys) -> Self;
}

impl SameName for Ambiguous {
    fn without_envs<Keys: IntoIterator>(self, _keys: Keys) -> Self {
        self
    }
}

// Bad: another trait also gives the accumulator a method named like the
// plural, so wherever both traits are in scope the rewrite is `E0034`,
// and the fix is withheld.
fn ambiguous(ambiguous: Ambiguous) -> Ambiguous {
    AMBIGUOUS_VARS.iter().fold(ambiguous, CommandExtra::without_env)
}

fn main() {}
