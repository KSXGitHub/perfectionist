// run-rustfix
// rustfix-only-machine-applicable
// aux-build:command_extra.rs
// edition:2024
//
// What the suggestion writes where the fix is applied. The rewrite
// moves the receiver past the initial value, so each case here is one
// where that cannot change what either of them sees, and the receiver,
// the initial value and the item each have to land in the plural's call
// as something that compiles. `folded_command_setter_applicability.rs`
// holds the cases where the fix is withheld.

#![feature(register_tool)]
#![register_tool(perfectionist)]
#![allow(dead_code, unused, reason = "ui fixture")]

extern crate command_extra;

use command_extra::CommandExtra;
use std::process::Command;

const VARS: &[&str] = &["A", "B"];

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

// Bad: a bare place expression as the receiver. Nothing to erase, and
// nothing to evaluate that the initial value could observe out of order,
// so the fix is applied.
fn bare_receiver(names: std::slice::Iter<'_, &'static str>) -> Command {
    let start = Command::new("ls");
    names.fold(start, CommandExtra::without_env)
}

// Bad: `iter` from the standard library, so the fix is applied. The call
// survives the rewrite: no `iter` is erased, because a `Deref` can hand
// `iter` to std while the type keeps an `IntoIterator` of its own.
fn kept_iter_on_a_slice() -> Command {
    let start = Command::new("ls");
    VARS.iter().fold(start, CommandExtra::without_env)
}

// Bad: `into_iter` on the place's own type, so the fix is applied. It is
// the one call that is erased, since the plural calls that very function
// on that very value.
fn erased_into_iter(names: Vec<String>) -> Command {
    let start = Command::new("ls");
    names.into_iter().fold(start, CommandExtra::without_env)
}

// Bad: `iter` over an owned collection, read again afterwards to prove
// the borrow ends where it did, so the fix is applied.
fn kept_iter_on_a_vec(names: Vec<String>) -> (Command, usize) {
    let start = Command::new("ls");
    let command = names.iter().fold(start, CommandExtra::without_env);
    (command, names.len())
}

// Bad: a closure forwarding to `with_arg`, whose plural is `with_args`,
// so the fix is applied.
fn forwarding_closure(flags: &[String]) -> Command {
    let start = Command::new("ls");
    flags.iter().fold(start, |command, flag| command.with_arg(flag))
}

// Bad: the `with_env` pair, whose item is an owned pair, so the fix is
// applied.
fn pair_item(pairs: Vec<(String, String)>) -> Command {
    let start = Command::new("ls");
    pairs.into_iter().fold(start, |command, (key, value)| command.with_env(key, value))
}

// Bad: the `with_env` pair over a map reference, so the fix is applied.
fn pair_item_borrowed(pairs: &std::collections::HashMap<String, String>) -> Command {
    let start = Command::new("ls");
    pairs.iter().fold(start, |command, (key, value)| command.with_env(key, value))
}

// Bad: a place the call did not run on, so the fix is applied and keeps
// the call. `iter` is `[T]`'s, reached through `&&Vec<String>`, and
// erasing it would hand the plural a non-iterator.
fn double_reference(names: &&Vec<String>) -> Command {
    let start = Command::new("ls");
    names.iter().fold(start, CommandExtra::without_env)
}

// Bad: `into_iter` reached by an autoref, because the only
// `IntoIterator` is on the reference, so the fix is applied and keeps
// the call. Erasing it would leave `PathBuf`, which is not an iterator.
fn autoref_into_iter(path: std::path::PathBuf) -> Command {
    let start = Command::new("ls");
    path.into_iter().fold(start, CommandExtra::with_arg)
}

struct Shared {
    vars: Vec<String>,
}

// Bad: a field reached through an `Arc`, whose `deref` only projects a
// pointer, so the fix is applied.
fn through_an_arc(shared: std::sync::Arc<Shared>) -> Command {
    let start = Command::new("ls");
    shared.vars.iter().fold(start, CommandExtra::without_env)
}

// Bad: a receiver method resolution reborrowed for the fold, which the
// plural would otherwise move, so the fix is applied with the reborrow
// written out.
fn reborrowed(names: &mut std::vec::IntoIter<String>) -> (Command, usize) {
    let start = Command::new("ls");
    let command = names.fold(start, CommandExtra::without_env);
    (command, names.len())
}

// Bad: a `Copy` iterator behind a reference, which method resolution
// copies out for the fold, so the fix is applied with the copy written
// out. The plural would otherwise take the reference.
fn copied_out(countdown: &Countdown) -> Command {
    let start = Command::new("ls");
    countdown.fold(start, CommandExtra::without_env)
}

struct Wrap {
    name: &'static str,
}

impl Wrap {
    fn build(self) -> Command {
        Command::new(self.name)
    }
}

// Bad: a struct literal at the head of a scrutinee, which the suggestion
// brackets so that it does not read as the start of the match's block,
// so the fix is applied.
fn literal_head() -> usize {
    match VARS.iter().fold(Wrap { name: "ls" }.build(), CommandExtra::without_env) {
        command => command.get_envs().count(),
    }
}

// Bad: a range, which HIR spells as a struct literal, and which needs no
// brackets, so the fix is applied.
fn range_initial() -> Command {
    VARS.iter().fold(Command::new(VARS[0..1][0]), CommandExtra::without_env)
}

struct Build {
    program: String,
    args: Vec<String>,
}

impl Build {
    fn base(&self) -> Command {
        Command::new(&self.program)
    }
}

// Bad: an initial value that moves a field the receiver does not read,
// which leaves the receiver readable in either order, so the fix is
// applied.
fn disjoint_move(build: Build) -> Command {
    build.args.iter().fold(Command::new(build.program), CommandExtra::with_arg)
}

fn base() -> Result<Command, std::io::Error> {
    Ok(Command::new("ls"))
}

// Bad: an initial value behind `?`, which takes its type from its
// operand, so the fix is applied.
fn try_initial() -> Result<Command, std::io::Error> {
    Ok(VARS.iter().fold(base()?, CommandExtra::without_env))
}

// Bad: an `if` whose branches fix their own type, which fixes the type
// of the whole, so the fix is applied.
fn branching_initial(flag: bool) -> Command {
    VARS.iter().fold(if flag { Command::new("a") } else { Command::new("b") }, CommandExtra::without_env)
}

// Bad: a `match` whose arms fix their own type, which fixes the type of
// the whole, so the fix is applied.
fn matching_initial(flag: bool) -> Command {
    VARS.iter().fold(match flag { true => Command::new("a"), false => base().unwrap() }, CommandExtra::without_env)
}

async fn command() -> Command {
    Command::new("ls")
}

// Bad: an initial value behind `.await`, which takes its type from the
// future, so the fix is applied.
async fn awaited_initial() -> Command {
    VARS.iter().fold(command().await, CommandExtra::without_env)
}

// Bad: a reference the body took of a local, against an initial value
// that moves, borrows and writes no local, so nothing it does can reach
// what the reference reads and the fix is applied.
fn read_through_a_binding(names: Vec<String>) -> Command {
    let view = &names;
    view.iter().fold(Command::new("ls"), CommandExtra::without_env)
}

// Bad: a binding the body owns, which method resolution only borrows, so
// no pointer is read through and the fix is applied.
fn owned_binding() -> Command {
    let names = vec![String::from("A")];
    let start = Command::new("ls");
    names.iter().fold(start, CommandExtra::without_env)
}

// Bad: a method whose declared return type names no parameter, called on
// a pattern binding, so the fix is applied.
fn concrete_return(pairs: Vec<(Build, u8)>) -> Vec<Command> {
    let mut commands = Vec::new();
    for (build, _) in pairs {
        commands.push(VARS.iter().fold(build.base(), CommandExtra::without_env));
    }
    commands
}

// Bad: a comment inside the initial value, which the suggestion carries
// over, so the fix is applied.
fn kept_comment() -> Command {
    VARS.iter().fold(Command::new(/* the program */ "ls"), CommandExtra::without_env)
}

// Bad: a renamed import, in a module of its own so the alias is the only
// `CommandExtra` in scope, and the fix is applied. The trait counts as
// imported by what the `use` resolves to rather than by the name it
// binds.
mod renamed_import {
    use super::VARS;
    use command_extra::CommandExtra as Ext;
    use std::process::Command;

    fn spelling() -> Command {
        let start = Command::new("ls");
        VARS.iter().fold(start, Ext::without_env)
    }
}

fn main() {}
