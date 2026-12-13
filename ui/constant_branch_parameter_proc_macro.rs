// aux-build:proc_macro_synth_binding.rs

// Regression test: `constant_branch_parameter` must not report a parameter
// a proc-macro derive declared, where the expansion stamps the user's
// span on it. The rule reports at the parameter's own span, so a
// user-spanned parameter slips past `report_in_external_macro: false`;
// the function's `def_span` reads as user-written too, so the rule's
// own `Span::from_expansion` check has nothing to find, and so does a
// check of the enclosing item's span. The text-based
// `is_from_proc_macro` in `check_fn` is what holds.
//
// The two calls below are hand-written, so each `true` carries the
// author's own span and the rule's argument-side guard passes on it.
// That leaves `check_fn`'s guard as the only thing stopping the
// diagnostic, which is what makes this fixture fail when that guard is
// removed. `ui/constant_branch_argument_proc_macro.rs` is the mirror,
// synthesising the calls against a hand-written callee.

#![allow(dead_code, unused, reason = "ui fixture")]

extern crate proc_macro_synth_binding;

use proc_macro_synth_binding::SynthConstantBranchParameter;

#[derive(SynthConstantBranchParameter)]
#[synth_constant_branch_parameter]
struct UsesSynthConstantBranchParameter;

fn calls_synth_render() -> u32 {
    synth_render(true) + synth_render(true)
}

fn main() {}
