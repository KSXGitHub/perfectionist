// A `command-extra` that declares a second `CommandExtra`, in a module of
// its own and without the plural. A check that asks only for a trait's
// name and its crate's name cannot tell the two apart. Only what the
// fixture reaches is declared, under the name the rule looks for.

#![crate_name = "command_extra"]

use std::ffi::OsStr;
use std::process::Command;

pub trait CommandExtra: Sized {
    fn without_env(self, key: impl AsRef<OsStr>) -> Self;

    fn without_envs<Keys>(self, keys: Keys) -> Self
    where
        Keys: IntoIterator,
        Keys::Item: AsRef<OsStr>,
    {
        keys.into_iter().fold(self, Self::without_env)
    }
}

impl CommandExtra for Command {
    fn without_env(mut self, key: impl AsRef<OsStr>) -> Self {
        self.env_remove(key);
        self
    }
}

pub mod other {
    use std::ffi::OsStr;

    pub trait CommandExtra: Sized {
        fn without_env(self, key: impl AsRef<OsStr>) -> Self;
    }
}
