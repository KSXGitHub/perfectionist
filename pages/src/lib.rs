//! The page perfectionist's lint catalogue is published as: the maud
//! templates that lay it out, and the stylesheets, scripts and icons it
//! links, each indexed by the module that `include_str!`s it. The
//! JavaScript unit tests and the page that runs them in a browser ship
//! with it.
//!
//! Nothing here knows what a rule is. A template takes what it shows as
//! arguments, text as strings and anything rendered already, such as
//! another template's output, as [`maud::Markup`]. `gen-docs` extracts
//! the rules, converts their markdown, builds the icon sprite, decides
//! what each template is given, and writes what they return to disk.

pub mod catalogue;
pub mod fonts;
pub mod icons;
pub mod test_page;
