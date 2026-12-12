//! Which import counts as `CommandExtra` being in scope for
//! `folded_command_setter`'s rewrite.
//!
//! A path folder needs no import of its own, so the fold can compile
//! where the plural the rewrite names would not resolve, and the rule
//! withholds the fix there. It asks whether the module imports the trait
//! the folder resolves to, rather than any trait of that name from any
//! crate of that name, because a second crate can be compiled as
//! `command_extra` and declare a `CommandExtra` without the plural.
//!
//! That needs two crates of one name linked into one, which a `ui/`
//! fixture cannot have: compiletest builds every auxiliary crate into one
//! directory, where the second `libcommand_extra.rlib` replaces the
//! first. Cargo links each by the key the manifest gives it, so the
//! fixture here is a Cargo project. Both crates are path dependencies
//! inside it, so nothing touches the network.

pub mod _utils;

use _utils::{cargo_manifest_dir, fixture_cargo_toml, run_project_with_config, shared_target_dir};
use text_block_macros::text_block_fnl;

const PACKAGE: &str = "folded_command_setter_imported_trait";

/// The generated manifest with the two crates appended, which
/// [`fixture_cargo_toml`] does not carry. Appending to its output rather
/// than restating it keeps its stanzas in one place.
fn cargo_toml() -> String {
    format!(
        "{}\n[dependencies]\n\
         command-extra = {{ path = \"command-extra\" }}\n\
         fake = {{ package = \"fake-command-extra\", path = \"fake\" }}\n",
        fixture_cargo_toml(PACKAGE),
    )
}

/// A stand-in for `command-extra`, carrying the singular the fold names
/// and the plural the rewrite would call. The plural is a provided method
/// that the impl leaves alone, as in the real crate, so the missing import
/// is the only reason left to withhold the fix.
const STUB_MANIFEST: &str = text_block_fnl! {
    "[package]"
    r#"name = "command-extra""#
    r#"version = "0.0.0""#
    r#"edition = "2024""#
    ""
    "[lib]"
    r#"path = "src/lib.rs""#
};

const STUB_SOURCE: &str = text_block_fnl! {
    "use std::ffi::OsStr;"
    "use std::process::Command;"
    ""
    "pub trait CommandExtra: Sized {"
    "    fn without_env(self, key: impl AsRef<OsStr>) -> Self;"
    ""
    "    fn without_envs<Keys>(self, keys: Keys) -> Self"
    "    where"
    "        Keys: IntoIterator,"
    "        Keys::Item: AsRef<OsStr>,"
    "    {"
    "        keys.into_iter().fold(self, Self::without_env)"
    "    }"
    "}"
    ""
    "impl CommandExtra for Command {"
    "    fn without_env(mut self, key: impl AsRef<OsStr>) -> Self {"
    "        self.env_remove(key);"
    "        self"
    "    }"
    "}"
};

/// A second crate compiled as `command_extra`, whose `CommandExtra` has
/// no plural.
const FAKE_MANIFEST: &str = text_block_fnl! {
    "[package]"
    r#"name = "fake-command-extra""#
    r#"version = "0.0.0""#
    r#"edition = "2024""#
    ""
    "[lib]"
    r#"name = "command_extra""#
    r#"path = "src/lib.rs""#
};

const FAKE_SOURCE: &str = text_block_fnl! {
    "pub trait CommandExtra: Sized {"
    "    fn without_env(self, key: impl AsRef<std::ffi::OsStr>) -> Self;"
    "}"
};

/// The module imports the second crate's trait and not the one the
/// folder names, so the plural would be `E0599`.
const SOURCE: &str = text_block_fnl! {
    "use fake::CommandExtra;"
    "use std::process::Command;"
    ""
    r#"const VARS: &[&str] = &["A"];"#
    ""
    "pub fn fold(command: Command) -> Command {"
    "    VARS.iter()"
    "        .fold(command, command_extra::CommandExtra::without_env)"
    "}"
};

/// The rule reports the fold and withholds the fix for want of the
/// import, which is the help it gives only where the trait is out of
/// scope.
#[test]
fn another_crates_trait_of_the_same_name_is_not_the_import() {
    let (_temp, stderr, success) = run_project_with_config(
        PACKAGE,
        cargo_manifest_dir(),
        &shared_target_dir(),
        &[
            ("Cargo.toml", &cargo_toml()),
            ("src/lib.rs", SOURCE),
            ("command-extra/Cargo.toml", STUB_MANIFEST),
            ("command-extra/src/lib.rs", STUB_SOURCE),
            ("fake/Cargo.toml", FAKE_MANIFEST),
            ("fake/src/lib.rs", FAKE_SOURCE),
        ],
        "",
    );
    assert!(success, "`cargo dylint` failed; stderr was:\n{stderr}");
    assert!(
        stderr.contains("re-implements `without_envs`"),
        "expected the rule to report the fold; stderr was:\n{stderr}",
    );
    assert!(
        stderr.contains("add `use command_extra::CommandExtra;` if it is not"),
        "expected the fix withheld for want of the import; stderr was:\n{stderr}",
    );
}
