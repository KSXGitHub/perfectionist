// aux-build:proc_macro_synth_binding.rs

// Regression test: `literal_only_parameter` must not fire on a
// `fn render(&self, verbose: bool)` synthesised by a proc-macro derive
// whose expansion stamps the user's span on the whole generated `impl`
// and on the calls it makes, the way an accessor derive spans a
// generated method over the field it reads. The rule reports at the
// parameter's own span, so a user-spanned parameter slips past
// `report_in_external_macro: false`; the method's `def_span` reads as
// user-written too, so the rule's own `Span::from_expansion` check has
// nothing to find; and because each `true` argument carries a user span
// as well, the check that counts a macro-produced argument as computed
// does not spare the parameter either. The text-based
// `is_from_proc_macro` is what holds here. The
// `SynthLiteralOnlyParameter` derive imported below builds that span
// shape on a minimal `#[synth_literal_only_parameter]` attribute. Its
// method takes a `bool` every synthesised call passes as `true`, which
// is the shape the rule reports when hand-written, so without the guard
// the fixture would report rather than pass.

#![allow(dead_code, unused, reason = "ui fixture")]

extern crate proc_macro_synth_binding;

use proc_macro_synth_binding::SynthLiteralOnlyParameter;

#[derive(SynthLiteralOnlyParameter)]
#[synth_literal_only_parameter]
struct UsesSynthLiteralOnlyParameter;

fn main() {}
