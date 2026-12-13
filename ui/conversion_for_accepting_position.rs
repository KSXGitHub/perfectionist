// run-rustfix
// rustfix-only-machine-applicable
// edition:2024
//
// Which conversions this rule reads as redundant on a comparison
// operand, and which shapes keep their conversion.

#![feature(register_tool)]
#![register_tool(perfectionist)]
#![allow(dead_code, unused, reason = "ui fixture")]

use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::path::Path;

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

// Bad: a view taken of a `Cow`, whose payload is what decides the
// family it compares in.
fn viewed_cow(text: &str, owned: &Cow<'_, str>) -> bool {
    text == owned.as_ref()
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
// wrapper is what says the answer is componentwise.
fn path_against_a_wrapped_literal(path: &Path) -> bool {
    path == Path::new("a/b")
}

// Not flagged: the conversion is not the comparison's operand, the
// `Some` is, and an `Option`'s comparison is not one this rule can
// name, so it declines rather than guess what the rewrite would mean.
fn wrapper_under_an_option(path: &Path) -> bool {
    path.file_name() == Some(OsStr::new("main.rs"))
}

// Not flagged: the conversion allocates, which is
// `clippy::cmp_owned`'s report rather than this rule's.
fn allocating_conversion(name: &str) -> bool {
    name == "owned".to_owned()
}

// Not flagged: an allocating constructor is not one of the two this
// rule reads, which both hand back a borrow. Both operands are in the
// byte family, so the conversion set is the only thing declining it.
fn allocating_constructor(name: &OsStr) -> bool {
    name == OsString::from("src")
}

// Not flagged: `OsStr::new` and `Path::new` are the constructors this
// rule reads, and a `new` on any other type is left where it is, even
// where it hands back a borrow the comparison would accept.
struct Wrapper;

impl Wrapper {
    fn new(text: &str) -> &OsStr {
        OsStr::new(text)
    }
}

fn unrecognised_constructor(name: &OsStr) -> bool {
    name == Wrapper::new("src")
}

// Not flagged: a `new` declared in a trait names no type to construct,
// and asking rustc for one raises an internal compiler error.
trait Make {
    fn new(text: &str) -> Self;
}

impl Make for String {
    fn new(text: &str) -> Self {
        text.to_owned()
    }
}

fn new_declared_in_a_trait(name: &str) -> bool {
    name == <String as Make>::new("src")
}

// Not flagged: a `new` in an inherent impl on a trait object has a self
// type that names no struct, so it is left where it is.
trait Tagged {}

impl dyn Tagged {
    fn new(text: &str) -> &OsStr {
        OsStr::new(text)
    }
}

fn new_on_a_trait_object(name: &OsStr) -> bool {
    name == <dyn Tagged>::new("src")
}

// Not flagged: the conversion leaves the type unchanged, which is
// `clippy::useless_asref`'s report rather than this rule's.
fn conversion_to_the_type_it_started_in(left: &Path, right: &Path) -> bool {
    left == Path::new(right)
}

// Not flagged: a sequence of something other than bytes is not a type
// this rule can name, so it declines rather than assume how the
// elements compare.
fn non_byte_sequence(counts: &Vec<i32>, other: &[i32]) -> bool {
    counts.as_slice() == other
}

// Not flagged: an array whose elements are not bytes is not a sequence
// this rule can name, so it declines rather than assume how the
// elements compare.
fn non_byte_array(counts: &[i32; 3], other: &[i32]) -> bool {
    counts.as_slice() == other
}

struct Name;

impl PartialEq<&str> for Name {
    fn eq(&self, _: &&str) -> bool {
        false
    }
}

impl PartialEq<&String> for Name {
    fn eq(&self, _: &&String) -> bool {
        false
    }
}

// Not flagged: the other operand is a type whose equality this rule
// cannot name, and a third-party equality could compare anything, so
// no rewrite of it preserves a known answer.
fn unnameable_other_operand(key: Name, owned: &String) -> bool {
    key == owned.as_str()
}

struct Token;

trait Tokenise {
    fn as_str(&self) -> &Token;
}

impl Tokenise for OsStr {
    fn as_str(&self) -> &Token {
        &Token
    }
}

struct Key;

impl PartialEq<&Token> for Key {
    fn eq(&self, _: &&Token) -> bool {
        false
    }
}

impl PartialEq<&OsStr> for Key {
    fn eq(&self, _: &&OsStr) -> bool {
        false
    }
}

// Not flagged: the conversion hands back a type this rule cannot name,
// because a crate's own `as_str` can hand back anything, so no rewrite
// of the comparison preserves a known answer.
fn unnameable_conversion_target(key: Key, name: &OsStr) -> bool {
    key == name.as_str()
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
