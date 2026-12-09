//! The page perfectionist's lint catalogue is published as: the maud
//! templates that lay it out, and the stylesheets, scripts and icons it
//! links, each indexed by the module that `include_str!`s it. The
//! JavaScript unit tests and the page that runs them in a browser ship
//! with it.
//!
//! Nothing here reads the rule sources or writes a file. `gen-docs`
//! extracts the [`model`] the templates are filled with, and writes what
//! they render to disk.

pub mod fonts;
pub mod model;
pub mod render;
pub mod test_page;

mod icons;
