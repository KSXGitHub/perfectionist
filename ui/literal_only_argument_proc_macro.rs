// aux-build:proc_macro_synth_binding.rs

// Regression test: `literal_only_parameter` must not read an argument a
// proc-macro derive synthesised as the literal it is written as, where
// the expansion stamps the user's span on it. The rustdoc says an
// argument a macro's body writes counts as computed, and a span check
// cannot tell this one from an argument the author wrote: both the
// argument's span and the enclosing item's `def_span` carry the user's
// `SyntaxContext`, so `Span::from_expansion` and
// `hir_in_external_macro` alike have nothing to find. The text-based
// `is_from_proc_macro` is what holds.
//
// `user_target` below is hand-written, so every guard on the rule's
// definition side passes and the argument side's guard is the only
// thing stopping the diagnostic. The `SynthLiteralOnlyArgument` derive
// imported below synthesises its two calls, each passing `true`, which
// is the shape the rule reports when hand-written: without the guard it
// reports `user_target`'s own parameter, which the author cannot change
// by any edit to this file.

#![allow(dead_code, unused, reason = "ui fixture")]

extern crate proc_macro_synth_binding;

use proc_macro_synth_binding::SynthLiteralOnlyArgument;

fn user_target(flag: bool) -> u32 {
    if flag { 1 } else { 0 }
}

#[derive(SynthLiteralOnlyArgument)]
#[synth_literal_only_argument]
struct UsesSynthLiteralOnlyArgument;

fn main() {}
