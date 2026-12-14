// run-rustfix
// rustfix-only-machine-applicable
//
// The 2015 edition, which this fixture is compiled under by declaring
// none. A `use` path there starts at the crate root, and any other
// path at the module it is written in, so the ancestor's import path
// names something else once it is moved. The rule still reports the
// path, and offers no rewrite: the empty `.diff` beside this fixture
// is that assertion.
#![feature(register_tool)]
#![register_tool(perfectionist)]
#![allow(unknown_lints, dead_code, unused_imports, reason = "ui fixture")]

mod outer {
    use std::collections::HashMap;

    mod inner {
        // Bad: `std` names nothing in this module under the 2015
        // edition, so `std::collections::HashMap` is not offered.
        fn make() -> super::HashMap<u8, u8> {
            super::HashMap::new()
        }
    }
}

fn main() {}
