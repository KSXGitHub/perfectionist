// run-rustfix
// rustfix-only-machine-applicable
// aux-build:command_extra_second_trait.rs
// edition:2024
//
// Which `CommandExtra` import puts the plural in scope. A path folder
// needs no import, so the fold compiles where the plural the suggestion
// names would not resolve. The import counts only if it resolves to the
// trait the folder names, not to any trait of that name from a crate of
// that name. The other trait here is `command_extra::other::CommandExtra`,
// which the stub declares itself: compiletest reaches an auxiliary crate
// only by its crate name and writes two crates of one name to one file,
// so a fixture cannot link a second crate compiled as `command_extra`.

#![feature(register_tool)]
#![register_tool(perfectionist)]
#![allow(dead_code, unused, reason = "ui fixture")]

extern crate command_extra;

const VARS: &[&str] = &["A"];

// Bad: the module imports the trait the folder names, so the fix is
// applied.
mod the_trait_imported {
    use super::VARS;
    use command_extra::CommandExtra;
    use std::process::Command;

    fn fold(command: Command) -> Command {
        VARS.iter()
            .fold(command, command_extra::CommandExtra::without_env)
    }
}

// Bad: the module imports `command_extra::other::CommandExtra`, which
// shares the name and crate of the trait the folder names but lacks the
// plural, so the plural would not resolve and the fix is withheld.
mod another_trait_imported {
    use super::VARS;
    use command_extra::other::CommandExtra;
    use std::process::Command;

    fn fold(command: Command) -> Command {
        VARS.iter()
            .fold(command, command_extra::CommandExtra::without_env)
    }
}

fn main() {}
