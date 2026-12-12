// run-rustfix
// rustfix-only-machine-applicable
// edition:2024
//
// Which comparisons this rule reads as measuring a conversion's text
// against string literals, and which arms, operators and comparands
// leave it with nothing to measure.

#![feature(register_tool)]
#![register_tool(perfectionist)]
#![allow(dead_code, unused, reason = "ui fixture")]

use std::ffi::{CStr, OsStr};
use std::path::Path;

// Bad: a `match` deciding which of three words a value is, where every
// arm carries a `Some` that no arm asked for.
fn match_over_an_os_string(value: &OsStr) -> Result<bool, ()> {
    match value.to_str() {
        Some("true") => Ok(true),
        Some("false") | Some("") => Ok(false),
        _ => Err(()),
    }
}

// Good: `match_over_an_os_string` as the rule asks for it, with the
// arms spelled as the words they decide between.
fn match_over_an_os_string_rewritten(value: &OsStr) -> Result<bool, ()> {
    match value.as_encoded_bytes() {
        b"true" => Ok(true),
        b"false" | b"" => Ok(false),
        _ => Err(()),
    }
}

// Bad: a `matches!` expands to a `match`, so the rule reads its arms
// as literal patterns.
fn matches_over_a_path(path: &Path) -> bool {
    matches!(path.to_str(), Some("lib.rs" | "main.rs" | "mod.rs"))
}

// Good: `matches_over_a_path` as the rule asks for it. A string
// literal in pattern position matches a `str` and nothing else, so
// this one compares bytes.
fn matches_over_a_path_rewritten(path: &Path) -> bool {
    matches!(
        path.as_os_str().as_encoded_bytes(),
        b"lib.rs" | b"main.rs" | b"mod.rs",
    )
}

// Bad: a `match` whose other arm names the conversion's own failure
// alongside the text it could not place.
fn the_other_arm_names_the_failure(value: &OsStr) -> u8 {
    match value.to_str() {
        Some("true") => 1,
        Some(_) | None => 0,
    }
}

// Good: `the_other_arm_names_the_failure` as the rule asks for it. The
// comparison left behind cannot fail, so the arm that named the
// failure becomes a wildcard.
fn the_other_arm_names_the_failure_rewritten(value: &OsStr) -> u8 {
    match value.as_encoded_bytes() {
        b"true" => 1,
        _ => 0,
    }
}

// Bad: a fallible conversion whose other arm names the error it
// reports.
fn the_other_arm_names_an_error(value: &CStr) -> u8 {
    match value.to_str() {
        Ok("yes") => 1,
        Ok(_) | Err(_) => 0,
    }
}

// Good: `the_other_arm_names_an_error` as the rule asks for it, the
// error arm becoming a wildcard for want of anything left to name.
fn the_other_arm_names_an_error_rewritten(value: &CStr) -> u8 {
    match value.to_bytes() {
        b"yes" => 1,
        _ => 0,
    }
}

// Bad: a guard on a literal arm. The guard weighs something other than
// the text, and a pattern naming only literals leaves it nothing of the
// text to read, so the rewrite carries the guard across untouched.
fn an_arm_carries_a_guard(value: &OsStr, strict: bool) -> u8 {
    match value.to_str() {
        Some("true") if strict => 1,
        _ => 0,
    }
}

// Good: `an_arm_carries_a_guard` as the rule asks for it, the guard
// standing where it was written.
fn an_arm_carries_a_guard_rewritten(value: &OsStr, strict: bool) -> u8 {
    match value.as_encoded_bytes() {
        b"true" if strict => 1,
        _ => 0,
    }
}

// Not flagged: the arm binds the decoded text, so the conversion is
// what lets the arm use it.
fn an_arm_binds_the_text(path: &Path) -> Option<String> {
    match path.to_str() {
        Some("-") => None,
        Some(other) => Some(other.to_owned()),
        None => None,
    }
}

// Not flagged: the arm binds the decoded text for its guard to read, so
// the conversion is what lets the guard ask what it asks.
fn a_guard_reads_the_binding(path: &Path) -> bool {
    match path.to_str() {
        Some(name) if name.starts_with("main") => true,
        _ => false,
    }
}

// Not flagged: the non-UTF-8 case has an outcome of its own, which a
// byte comparison cannot keep apart from unlisted text.
fn the_non_utf8_case_is_distinguished(path: &Path) -> u8 {
    match path.to_str() {
        Some("-") => 0,
        Some(_) => 1,
        None => 2,
    }
}

// Not flagged: the conversion's failure has an outcome of its own
// beside a wildcard for the text the literals do not name, which two
// arms keep apart and one byte comparison cannot.
fn the_failure_arm_stands_beside_a_wildcard(value: &OsStr) -> u8 {
    match value.to_str() {
        Some("yes") => 0,
        None => 1,
        _ => 2,
    }
}

// Not flagged: the error arm binds what the conversion reported, so the
// `match` uses the conversion's answer rather than discarding it.
fn an_error_arm_binds_the_error(value: &CStr) -> usize {
    match value.to_str() {
        Ok("yes") => 0,
        Ok(_) => 1,
        Err(error) => error.valid_up_to(),
    }
}

// Not flagged: an alternation naming both a literal and everything
// else. The arm reaches every input, so the rewrite has nothing to put
// in place of the literal inside it.
fn an_alternation_mixes_a_literal_and_a_wildcard(path: &Path) -> u8 {
    match path.file_name().and_then(|name| name.to_str()) {
        Some("lib.rs") => 1,
        Some("main.rs" | _) | None => 2,
    }
}

// Not flagged: the arm reaching everything else is spelled through the
// conversion's own wrapper. The rewrite leaves that arm as it stands,
// where it names an `Option` the rewritten scrutinee no longer answers
// with, so the rewrite would leave a pattern that does not compile.
fn a_wildcard_arm_names_the_wrapper(value: &OsStr) -> u8 {
    match value.to_str() {
        Some("yes") => 0,
        Some(_) | _ => 1,
    }
}

// Not flagged: no arm names a literal, so the `match` is not asking
// which word the text is.
fn no_arm_names_a_literal(value: &OsStr) -> u8 {
    match value.to_str() {
        _ => 1,
    }
}

const WANTED: &str = "main.rs";

// Not flagged: the arm names a constant rather than a literal. The
// rewrite spells its literals as bytes, which a constant's name does
// not carry.
fn an_arm_names_a_constant(path: &Path) -> u8 {
    match path.to_str() {
        Some(WANTED) => 1,
        _ => 0,
    }
}

struct Expected;

impl Expected {
    const NAME: &str = "main.rs";
}

// Not flagged: the arm names an associated constant. The rewrite
// spells its literals as bytes, which a constant's name does not
// carry, whichever path names it.
fn an_arm_names_an_associated_constant(path: &Path) -> u8 {
    match path.to_str() {
        Some(Expected::NAME) => 1,
        _ => 0,
    }
}

// Not flagged: an ordering comparison rather than an equality. An
// `Option` orders its `None` below every `Some`, which no comparison
// of the value's own form reproduces.
fn an_ordering_comparison(value: &OsStr) -> bool {
    value.to_str() < Some("true")
}

// Not flagged: the comparand is not a literal, so there is nothing to
// compare the native form against.
fn the_comparand_is_not_a_literal(path: &Path, wanted: &str) -> bool {
    path.to_str() == Some(wanted)
}

struct Decoder {
    convert: fn(&OsStr) -> Option<&str>,
}

// Not flagged: the comparand is built by a call the rule cannot look
// inside, so there is no literal behind it.
fn the_comparand_is_a_supplied_call(decoder: &Decoder, value: &OsStr) -> bool {
    value.to_str() == (decoder.convert)(value)
}

macro_rules! word {
    () => {
        "true"
    };
}

// Not flagged: the literal itself comes from a macro, so a rewrite
// would name whatever that expands to today.
fn the_literal_comes_from_a_macro(value: &OsStr) -> bool {
    value.to_str() == Some(word!())
}

// Not flagged: an arm's literal comes from a macro. The rewrite
// spells out each literal it reads, so it would freeze that macro's
// expansion into the source.
fn an_arm_literal_comes_from_a_macro(value: &OsStr) -> u8 {
    match value.to_str() {
        Some(word!()) => 1,
        _ => 0,
    }
}

macro_rules! wrapped {
    ($literal:literal) => {
        Some($literal)
    };
}

// Not flagged: the comparand's wrapper comes from a macro, so a
// rewrite would edit the macro's own text through this one call site.
fn the_comparand_comes_from_a_macro(value: &OsStr) -> bool {
    value.to_str() == wrapped!("true")
}

// Bad: an `if let` asking whether the value is one word, where the
// `Some` carries a question about encoding that the body never asks.
fn an_if_let_over_an_os_string(value: &OsStr) -> u8 {
    if let Some("true") = value.to_str() {
        1
    } else {
        0
    }
}

// Good: `an_if_let_over_an_os_string` as the rule asks for it. The
// pattern names the word, and the `else` answers every other input as
// it did before.
fn an_if_let_over_an_os_string_rewritten(value: &OsStr) -> u8 {
    if let b"true" = value.as_encoded_bytes() {
        1
    } else {
        0
    }
}

// Bad: an `if let` naming two words in one alternation.
fn an_if_let_names_two_words(value: &OsStr) -> u8 {
    if let Some("true" | "yes") = value.to_str() {
        1
    } else {
        0
    }
}

// Good: `an_if_let_names_two_words` as the rule asks for it, each word
// spelled as the bytes it is.
fn an_if_let_names_two_words_rewritten(value: &OsStr) -> u8 {
    if let b"true" | b"yes" = value.as_encoded_bytes() {
        1
    } else {
        0
    }
}

// Bad: the `let` clause of a `let` chain. The clause either matches or
// the whole condition is false, which is what the pattern asks either
// way, so the clauses beside it leave the rewrite alone.
fn a_let_chain_clause(value: &OsStr, strict: bool) -> u8 {
    if let Some("true") = value.to_str()
        && strict
    {
        1
    } else {
        0
    }
}

// Good: `a_let_chain_clause` as the rule asks for it, the clause
// beside it standing where it was written.
fn a_let_chain_clause_rewritten(value: &OsStr, strict: bool) -> u8 {
    if let b"true" = value.as_encoded_bytes()
        && strict
    {
        1
    } else {
        0
    }
}

// Bad: a let-else, whose `else` answers every input the pattern does
// not name.
fn a_let_else_over_a_c_string(value: &CStr) -> u8 {
    let Ok("yes") = value.to_str() else {
        return 0;
    };
    1
}

// Good: `a_let_else_over_a_c_string` as the rule asks for it. The
// comparison left behind cannot fail, so the `Ok` goes with the
// conversion.
fn a_let_else_over_a_c_string_rewritten(value: &CStr) -> u8 {
    let b"yes" = value.to_bytes() else {
        return 0;
    };
    1
}

// Bad: a `while let`, where the loop's exit answers every input the
// pattern does not name.
fn a_while_let_over_an_os_string(values: &mut Vec<&OsStr>) -> usize {
    let mut seen = 0;
    while let Some("more") = values.pop().and_then(|value| value.to_str()) {
        seen += 1;
    }
    seen
}

// Good: `a_while_let_over_an_os_string` as the rule asks for it. The
// adapter's `Option` survives the rewrite, so the `Some` stands.
fn a_while_let_over_an_os_string_rewritten(values: &mut Vec<&OsStr>) -> usize {
    let mut seen = 0;
    while let Some(b"more") = values.pop().map(|value| value.as_encoded_bytes()) {
        seen += 1;
    }
    seen
}

// Not flagged: the pattern names the conversion's own failure, which
// asks whether the input is ill-formed. The bytes hold no answer to
// that.
fn an_if_let_names_the_failure(value: &OsStr) -> u8 {
    if let None = value.to_str() {
        1
    } else {
        0
    }
}

// Not flagged: the pattern asks only whether the conversion succeeded,
// which is whether the input is well-formed. The bytes hold no answer
// to that.
fn an_if_let_tests_validity(value: &OsStr) -> u8 {
    if let Some(_) = value.to_str() {
        1
    } else {
        0
    }
}

// Not flagged: the pattern binds the decoded text, so the conversion
// is what lets the body use it.
fn an_if_let_binds_the_text(path: &Path) -> Option<String> {
    if let Some(name) = path.to_str() {
        Some(name.to_owned())
    } else {
        None
    }
}

// Not flagged: a let-else whose pattern binds the decoded text, so
// the conversion is what lets the body past the `else` use it.
fn a_let_else_binds_the_text(path: &Path) -> Option<String> {
    let Some(name) = path.to_str() else {
        return None;
    };
    Some(name.to_owned())
}

fn main() {}
