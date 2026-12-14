//! A crate whose two child modules each name the other's item through
//! a private import in the crate root, which
//! `perfectionist::ancestor_private_import_paths` rewrites to name the
//! sibling module instead.
//!
//! Nothing else in the crate reads the root's imports, so the rewrite
//! leaves them unused, and `unused_imports` removes them. Both land in
//! one round: `cargo fix` recompiles after applying a suggestion and
//! reapplies until the crate reports nothing more, so the removal sees
//! the paths the first rewrite produced.

mod bar;
mod foo;

use bar::Bar;
use foo::Foo;

pub fn report() -> String {
    format!(
        "ancestor_private_import_paths: {} {}\n",
        foo::bar_inside(),
        bar::foo_inside(),
    )
}

#[cfg(test)]
mod tests {
    /// Each child reaches the same item whichever path names it.
    #[test]
    fn each_child_still_reaches_its_sibling() {
        assert_eq!(super::report(), "ancestor_private_import_paths: 2 1\n");
    }
}
