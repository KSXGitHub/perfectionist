// run-rustfix
// rustfix-only-machine-applicable
// edition:2024
#![feature(register_tool)]
#![register_tool(perfectionist)]
#![allow(
    unknown_lints,
    dead_code,
    unused_imports,
    perfectionist::arbitrary_source_item_ordering,
    perfectionist::import_granularity_mismatch,
    perfectionist::wildcard_imports,
    reason = "ui fixture"
)]

extern crate alloc;

// Items for the fixture's ancestor modules to import, each defined and
// made `pub` here so every rewrite names something nameable.
pub mod origin {
    #[derive(Clone)]
    pub struct Thing;

    pub struct Pair(pub u8);

    pub trait Greet {
        fn greet(&self) {}
    }

    impl Greet for Thing {}

    pub enum Kind {
        First,
        Second,
    }

    pub const LIMIT: u8 = 3;

    // `Square` names a type here and a function in `build`, one
    // namespace each, so a module may import both under the one name.
    pub mod shapes {
        pub struct Square {}
    }

    pub mod build {
        #[allow(non_snake_case, reason = "shares its name with a type")]
        pub fn Square() -> super::shapes::Square {
            super::shapes::Square {}
        }
    }
}

// The crate root's own imports, reached from deep in the tree through
// `crate::`. `pub(crate)` at the root binds with the same visibility as
// a plain `use`, so only the written visibility separates the two.
use origin::LIMIT;
pub(crate) use origin::Pair as RootPair;

// Bad: each sibling names the other's struct through `index`'s private
// import, so neither import in `index` is ever reported unused.
mod index {
    mod bar {
        use super::Foo;

        pub struct Bar(pub Option<Box<Foo>>);
    }

    mod foo {
        use super::Bar;

        pub struct Foo(pub Option<Box<Bar>>);
    }

    use bar::Bar;
    use foo::Foo;
}

mod outer {
    use crate::origin::Greet;
    use crate::origin::Kind;
    use crate::origin::Pair;
    use crate::origin::Thing;

    // Not flagged: re-exports written with a visibility, which other
    // modules are meant to name.
    pub use crate::origin::Kind as PublicKind;
    pub(super) use crate::origin::Kind as ParentKind;
    pub(crate) use crate::origin::Kind as CrateKind;

    // Not flagged: an item `outer` defines.
    pub struct Defined;

    // Not flagged: `outer` naming its own import.
    fn own() -> self::Thing {
        Thing
    }

    mod inner {
        // Bad: a `use` of the parent's private import.
        use super::Thing;

        // Bad: a trait imported for its methods.
        use super::Greet;

        // Bad: the import is reached in the middle of the path, and
        // both leaves share that segment, so it is reported once.
        use super::Kind::{First, Second};

        // Bad: a type, an expression, a pattern and a trait reference,
        // each naming the parent's private import outside a `use`.
        fn take(thing: super::Thing) -> u8 {
            let super::Pair(value) = super::Pair(1);
            value
        }

        struct Local;

        impl super::Greet for Local {}

        // Bad: the grandparent's import, through `crate::`.
        fn limit() -> u8 {
            crate::LIMIT
        }

        // Bad: the grandparent's import, through `super::super`. The
        // second `super` is not taken for a name the parent binds.
        use super::super::LIMIT;

        // Bad: a derive copies the field's type into its impl, which
        // is still reported once.
        #[derive(Clone)]
        struct Wrapper(super::Thing);

        // Not flagged: re-exports written with a visibility, at
        // `outer` and at the crate root.
        use super::{CrateKind, ParentKind, PublicKind};
        use crate::RootPair;

        // Not flagged: an item the parent defines.
        use super::Defined;

        // Not flagged: an `extern crate` the crate root holds.
        use crate::alloc::vec::Vec;

        // Not flagged: a path a macro builds, whose expansion may not be
        // the author's to rewrite.
        macro_rules! parent_thing {
            () => {
                super::Thing
            };
        }

        fn built() {
            let _ = parent_thing!();
        }

        // Not flagged: a macro writes the `super` and the caller writes
        // the name after it, so a rewrite of the caller's segment would
        // land in the macro's argument.
        macro_rules! from_parent {
            ($name:ident) => {
                super::$name
            };
        }

        fn named() {
            let _ = from_parent!(Thing);
        }

        // Not flagged: a macro writes a `use` and its `super`, and the
        // caller writes the name the `use` imports.
        macro_rules! use_from_parent {
            ($($entry:tt)*) => {
                use super::{$($entry)*};
            };
        }

        use_from_parent!(Pair);

        mod glob {
            // Not flagged: a glob writes no name for the rule to
            // report, and a name it brings in is resolved in this
            // module's own scope.
            use super::super::*;

            fn through_glob() -> Thing {
                Thing
            }
        }
    }
}

mod split {
    use crate::origin::build::Square;
    use crate::origin::shapes::Square;

    mod inner {
        // Not flagged: the name reaches two imports, one per namespace,
        // and no single path names both items, so there is no one
        // rewrite to offer.
        use super::Square;

        fn make() -> Square {
            Square()
        }
    }
}

mod globbed {
    use crate::origin::*;

    mod inner {
        // Bad: a name the parent binds through a private glob.
        use super::Pair;
    }
}

fn main() {}
