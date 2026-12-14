//! A crate whose comparison wraps a literal in the type the other
//! operand already compares against, which
//! `perfectionist::conversion_for_accepting_position` drops.
//!
//! The wrapper is the only place this crate names `OsStr`, so the
//! rewrite leaves the import with no remaining use. That is
//! `unused_imports`, whose own suggestion is machine-applicable, so
//! the round's Clippy pass deletes the import after the rule's pass
//! rewrote the comparison. The round's stored diff carries both edits,
//! which is what this crate is here to pin.

use std::ffi::OsStr;
use std::path::Path;

/// Whether `path` ends in the directory name this crate looks for.
pub fn is_source(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == OsStr::new("src"))
}

pub fn report() -> String {
    let matched = is_source(Path::new("crate/src"));
    let skipped = is_source(Path::new("crate/tests"));
    format!("conversion_for_accepting_position: {matched} {skipped}\n")
}

#[cfg(test)]
mod tests {
    /// The directory the crate looks for is still matched once the
    /// wrapper is gone, because `OsStr` compares equal to `str`.
    #[test]
    fn the_source_directory_matches() {
        assert!(super::is_source(std::path::Path::new("crate/src")));
    }

    /// A directory with another name is still refused.
    #[test]
    fn another_directory_does_not() {
        assert!(!super::is_source(std::path::Path::new("crate/tests")));
    }
}
