// What `include_path_comparisons = true` adds, and what it leaves
// where it was.

#![feature(register_tool)]
#![register_tool(perfectionist)]
#![allow(dead_code, unused, reason = "ui fixture")]

use std::ffi::OsStr;
use std::path::Path;

// Bad: with the knob set, a path measured against a wrapped literal
// is reported, and the comparison that remains still compares path
// components.
fn path_against_a_wrapped_literal(path: &Path) -> bool {
    path == Path::new("a/b")
}

// Not flagged: the knob reaches the conversion that hides which
// comparison runs, and not the one whose removal changes the answer.
// Dropping this view would compare an `OsStr` against a `Path`, which
// std implements by comparing components rather than bytes.
fn byte_comparison_against_a_path(name: &OsStr, path: &Path) -> bool {
    name == path.as_os_str()
}

fn main() {}
