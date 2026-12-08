// run-rustfix
// rustfix-only-machine-applicable
// edition:2024
//
// Which conversions this rule reads as redundant on a comparison
// operand, and which shapes keep their conversion.

#![feature(register_tool)]
#![register_tool(perfectionist)]
#![allow(dead_code, unused, reason = "ui fixture")]

use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};

// Bad: a string literal wrapped in the type of the other operand,
// where `OsStr` has compared equal to `str` since Rust 1.0.0.
fn wrapped_literal(name: &OsStr) -> bool {
    name == OsStr::new("src")
}

const CHOSEN: &str = "chosen";

// Bad: a `&str` constant wrapped in the other operand's type,
// reported through `!=`.
fn wrapped_constant(name: &OsStr) -> bool {
    name != OsStr::new(CHOSEN)
}

// Bad: a view taken of an owned OS string that the comparison would
// have taken itself.
fn viewed_os_string(owned: &OsString, borrowed: &OsStr) -> bool {
    owned.as_os_str() == borrowed
}

// Bad: a view taken of an owned string, where `str` compares against
// `String` directly.
fn viewed_string(name: &str, owned: &String) -> bool {
    name == owned.as_str()
}

// Bad: a view taken of an owned byte buffer measured against a
// byte-string literal.
fn viewed_buffer(buffer: &Vec<u8>) -> bool {
    buffer.as_slice() == b"magic"
}

// Bad: an ordering operator is read as an equality is, because `OsStr`
// has a `PartialOrd` against `str` as well as a `PartialEq`.
fn ordered(name: &OsStr) -> bool {
    name < OsStr::new("src")
}

// Not flagged: both operands are `OsStr`, so the comparison is
// bytewise. Dropping the view would compare an `OsStr` against a
// `Path`, which std implements by comparing components, so the answer
// would change for an input such as `"a/b"` against `"a//b"`.
fn byte_comparison_against_a_path(name: &OsStr, path: &Path) -> bool {
    name == path.as_os_str()
}

// Not flagged: a path measured against a wrapped literal keeps its
// wrapper unless `include_path_comparisons` is set, because the
// wrapper is what says the answer is component-wise.
fn path_against_a_wrapped_literal(path: &Path) -> bool {
    path == Path::new("a/b")
}

// Not flagged: an `Option` compares two of the same type, so the
// wrapper is what makes the operands meet at all.
fn wrapper_under_an_option(path: &Path) -> bool {
    path.file_name() == Some(OsStr::new("main.rs"))
}

// Not flagged: std gives `PathBuf` a comparison against `str` and none
// against `&str`, so the literal cannot stand alone here.
fn owned_path_against_a_literal(path: PathBuf) -> bool {
    path == Path::new("a/b")
}

// Not flagged: the conversion allocates, which is
// `clippy::cmp_owned`'s report rather than this rule's.
fn allocating_conversion(name: &str) -> bool {
    name == "owned".to_owned()
}

struct Label(String);

// Not flagged: dropping either view inside the impl that `==`
// dispatches to would spell that impl in terms of itself.
impl PartialEq<String> for Label {
    fn eq(&self, other: &String) -> bool {
        self.0.as_str() == other.as_str()
    }
}

fn main() {}
