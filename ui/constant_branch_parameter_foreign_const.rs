// edition:2024
// aux-build:constant_branch_const.rs
//
//! A parameter whose every call passes a `const` that another crate
//! declares is left alone. The rule reads a `const`'s value from the
//! expression the `const` is written as, and only a `const` the linted
//! crate declares has one to read, so such an argument counts as
//! computed and spares the parameter it is passed to.

#![feature(register_tool)]
#![register_tool(perfectionist)]
#![allow(dead_code, unused, reason = "ui fixture")]

extern crate constant_branch_const;

fn work(value: u32) -> u32 {
    value
}

// Not flagged: every call passes a `const`, and the body branches on
// the parameter, but another crate declares that `const`, so the rule
// has no expression to read its value from.
fn rendered(items: &[u32], verbose: bool) -> u32 {
    if verbose { work(items.len() as u32) } else { 0 }
}

fn renders(items: &[u32]) -> u32 {
    rendered(items, constant_branch_const::VERBOSE)
        + rendered(items, constant_branch_const::VERBOSE)
}

fn main() {}
