// run-rustfix
// rustfix-only-machine-applicable
// edition:2024
// aux-build:ancestor_private_import_macro.rs
//
// Which rewrite each spelling of the ancestor's import gets: the
// flagged segment alone replaced by a path relative to the ancestor,
// the path's prefix replaced by an absolute one, a `help` spelling the
// separate `use` a brace-list leaf would take, or a `help` with no
// rewrite. `ancestor_private_import_paths.rs` covers what is flagged.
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

extern crate ancestor_private_import_macro;

pub mod origin {
    pub struct Thing;
    pub struct Pair(pub u8);

    pub enum Shape {
        Circle,
        Square,
    }
}

mod relative {
    mod sibling {
        pub struct Local;
        pub struct Other;
    }

    mod r#type {
        pub struct Raw;
    }

    pub enum Kind {
        First,
    }

    use self::sibling::Other;
    use r#type::Raw;
    use sibling::Local;
    use sibling::Local as Renamed;
    use Kind::*;

    pub struct Defined;

    mod inner {
        // Bad: the import names a module `relative` defines, so the
        // flagged segment becomes that path and the path's own `super`
        // stays.
        use super::Local;

        // Bad: the import's leading `self` names `relative`, which the
        // path's `super` already reaches, so the rewrite drops it.
        use super::Other;

        // Bad: the import binds the item under another name, which the
        // rewrite keeps with an `as`.
        use super::Renamed;

        // Bad: an `as` written on the flagged path stays as it is.
        use super::Renamed as Kept;

        // Bad: a leaf of a brace list is rewritten inside the braces,
        // leaving the other leaf alone.
        use super::{Defined, Local as InBraces};

        // Bad: a raw identifier keeps its `r#`.
        use super::Raw;

        // Bad: a variant `relative` binds through a glob of its own
        // enum.
        fn first() -> super::Kind {
            super::First
        }
    }
}

mod absolute {
    use ::std::collections::BTreeMap;
    use crate::origin::Pair as Renamed;
    use crate::origin::Thing;
    use std::collections::HashMap;

    mod inner {
        // Bad: a `crate::` import replaces the whole prefix.
        use super::Thing;

        // Bad: an absolute import binding the item under another name
        // gives the rewrite an `as`.
        use super::Renamed;

        // Bad: an import rooted in an extern crate.
        use super::HashMap;

        // Bad: a leading `::` is kept.
        use super::BTreeMap;

        // Bad: outside a `use`, the path is rewritten where it stands.
        fn make() -> super::Thing {
            let _ = super::Renamed(1);
            super::Thing
        }
    }

    mod shadowed {
        // Bad: an extern crate's name is ambiguous in a module that
        // binds that name itself, so the rewrite is offered without the
        // promise that it compiles.
        mod std {}

        use super::HashMap;
    }
}

mod help_only {
    use super::origin::Thing;
    use crate::origin::Pair;
    use crate::origin::Shape;
    use std::fmt;
    use fmt::Write;

    mod inner {
        // Bad: the import starts at `super`, which names a different
        // module from here, so only a `help` is offered.
        use super::Thing;

        // Bad: the import's first segment is `help_only`'s own import,
        // which a rewrite would go through in turn.
        use super::Write;

        // Bad: an absolute path cannot replace the prefix one leaf of a
        // brace list shares with another, so the `help` spells the
        // separate `use` each leaf would take, its `as` included.
        use super::{Pair, fmt as formatting};

        // Bad: a nested brace list shares the flagged segment between
        // both leaves, so each leaf is reported with a `help` spelling
        // its own `use`.
        use super::{Shape::{Circle, Square}};
    }
}

mod dollar_crate {
    ancestor_private_import_macro::import_thing!();

    mod inner {
        // Bad: another crate's macro wrote the import through `$crate`,
        // which a path outside that macro cannot spell, so only a
        // `help` is offered.
        use super::Thing;
    }
}

fn main() {}
