// aux-build:proc_macro_synth_binding.rs
// edition:2024

// Regression test: the rule must not fire on a path a proc-macro
// derive synthesised. `SynthAncestorPrivateImportPath` stamps the
// user's span on every token of `let _ = super::LIMIT;`, the way a
// derive reaching for `quote_spanned!` over a field's span does, so the
// path reads as hand-written: its span carries no expansion for
// `report_in_external_macro: false` or the rule's own
// `Span::from_expansion` test to find. What still says where the path
// lives is the enclosing item's `def_span`, left at the derive's call
// site, and `hir_in_external_macro` is the only thing that reads it.
//
// `super::LIMIT` names `outer`'s private import from inside `inner`,
// which the rule reports wherever it is hand-written, so this fixture
// turns red the moment that guard goes.

#![allow(dead_code, unused, reason = "ui fixture")]

extern crate proc_macro_synth_binding;

mod origin {
    pub const LIMIT: u8 = 3;
}

mod outer {
    use crate::origin::LIMIT;

    mod inner {
        use proc_macro_synth_binding::SynthAncestorPrivateImportPath;

        #[derive(SynthAncestorPrivateImportPath)]
        #[synth_ancestor_private_import_path]
        struct UsesSynthAncestorPrivateImportPath;
    }
}

fn main() {}
