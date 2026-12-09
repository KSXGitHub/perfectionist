//! The data the page is rendered from. `gen-docs` extracts it from
//! the rule sources, and renders it into its markdown catalogue as
//! well. Kept here, beside the templates that read it, so `gen-docs`
//! depends on this crate and not the other way round.

use std::path::PathBuf;
use strum::AsRefStr;

/// The tool namespace every `perfectionist` lint registers under,
/// including the trailing `::`. Shared between the extractor (which
/// prepends it to build `Rule::namespaced`) and the renderer (which
/// strips it for the index column and re-emits it as a separately
/// styled span in each rule's heading).
pub const NAMESPACE: &str = "perfectionist::";

/// Page-global context threaded through the renderer. Grouping
/// these here keeps the per-article and per-field rendering
/// signatures from collecting more positional string args every
/// time a new contextual field is added.
pub struct RenderContext<'a> {
    /// Human-facing git ref (typically a branch like `master`, a
    /// tag, or whatever the user passed via `--git-ref`). Used in
    /// the page title and banner so a reader can tell *which*
    /// branch they're looking at, those strings being useless
    /// if they read "Showing docs for `60c4549b...`".
    pub git_ref: &'a str,
    /// Commit SHA `git_ref` resolved to. Used for the per-rule
    /// "Source:" blob URLs (which must be permalinks so they don't
    /// drift when the branch advances) and for the footer's
    /// generated-from line, where the exact commit is the useful
    /// piece of information.
    pub commit_sha: &'a str,
    /// Project repository URL, used for the README link in the
    /// banner and as the base for the per-rule blob URLs.
    pub repo_url: &'a str,
}

/// One lint, in the shape the page needs to render.
pub struct Rule {
    /// `perfectionist::lint_attribute_trailing_comment`, used as the
    /// anchor.
    pub namespaced: String,
    /// Whether the rule's pass is registered out of the box, or only
    /// after the user opts in via
    /// `[perfectionist] enable = ["<rule>"]` in `dylint.toml`. Read
    /// from the `const DEFAULT_STATE: DefaultState = ...;` item in
    /// the rule's `Register` impl; a source file stating none implies
    /// [`DefaultState::Active`] (the catalogue default). The runtime side uses its own [`DefaultState`] enum
    /// of the same shape (`src/common.rs`), so the constant's
    /// initializer is read directly here as an enum-variant path
    /// with no `bool` intermediate. The renderer surfaces this as the
    /// "Default state" line in place of the old "Default level"
    /// line. Under the current convention every rule's
    /// `declare_tool_lint!` level is `Warn`, so the user signal worth
    /// surfacing per rule is whether the rule runs at all, not what
    /// level it fires at.
    pub default_state: DefaultState,
    /// The third positional argument to `declare_tool_lint!`.
    pub short_desc: String,
    /// The concatenated `///` doc comment lines, in markdown form.
    pub doc_markdown: String,
    /// Source path relative to the repo root, for cross-linking.
    pub relative_source: PathBuf,
    /// The rule's configuration surface. Every rule declares both a
    /// `CONFIG_KEY` constant and a `Config` struct; a rule with no
    /// knobs uses an empty `Config {}` (e.g. `lint_attribute_trailing_comment`).
    /// "No configuration" therefore has a single representation, an
    /// empty [`ConfigDoc`], that both output modes render as
    /// "Configuration: none." The extractor enforces this, panicking
    /// on any rule file that omits either half, so the field is never
    /// absent here.
    pub config: ConfigDoc,
}

/// Whether a rule's pass is installed by default. Mirrors the
/// `const DEFAULT_STATE: DefaultState = ...;` constant the extractor
/// reads from the rule's `Register` impl. The runtime side defines
/// its own [`DefaultState`] of the same shape; this crate has its own
/// copy because the two crates don't link. Defaults to
/// [`DefaultState::Active`] for a source file that states none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultState {
    Active,
    Inactive,
}

impl DefaultState {
    /// One-word label for the rendered "Default state" line.
    /// Centralised so the per-rule heading, the README's bullet
    /// list, and the HTML badge agree on wording.
    pub fn word(self) -> &'static str {
        match self {
            DefaultState::Active => "active",
            DefaultState::Inactive => "inactive",
        }
    }

    /// CSS class for the HTML state badge. Two distinct classes
    /// rather than reusing a parametric one so future colour /
    /// border tweaks per state are a one-rule CSS change.
    pub fn css_class(self) -> &'static str {
        match self {
            DefaultState::Active => "state state-active",
            DefaultState::Inactive => "state state-inactive",
        }
    }
}

/// The configuration surface of a single rule, as extracted from the
/// rule's `Config` struct paired with its `CONFIG_KEY` constant.
#[derive(Clone)]
pub struct ConfigDoc {
    /// The TOML table key, e.g. `perfectionist::lint_attribute_trailing_comment`.
    /// Read from the file's `CONFIG_KEY` constant verbatim.
    pub key: String,
    /// One entry per named field of the `Config` struct.
    pub fields: Vec<ConfigField>,
    /// Non-built-in types referenced from `Config`'s fields, in the
    /// order the reader is most likely to want them: every type that
    /// appears earlier in the field list comes first.
    pub custom_types: Vec<TypeDoc>,
}

/// One configurable knob. Most rules' `Config` derives
/// `#[serde(default)]`, so their fields are optional in TOML; the
/// renderer marks those with an `optional` badge rather than
/// reproducing the Rust default expression. The prose doc comment
/// states the default in human-readable form. The exception is the
/// mandatory-configuration direction fields (e.g.
/// `import_grouping_mismatch`'s `style`), which are a bare type with
/// no default; those carry [`ConfigField::optionality`] set to
/// [`Optionality::Mandatory`] and render a `mandatory` badge instead.
#[derive(Clone)]
pub struct ConfigField {
    /// The TOML key a reader writes in `dylint.toml`. Resolved in
    /// this order: per-field `#[serde(rename = "...")]` if present;
    /// otherwise the struct-level `#[serde(rename_all = "...")]`
    /// applied to the Rust identifier; otherwise the raw Rust
    /// identifier (the project convention has Configs in
    /// `snake_case` with `rename_all = "snake_case"`, which makes
    /// the Rust ident and the TOML key coincide).
    pub name: String,
    /// TOML label for the field's type (e.g. `[string]`
    /// for `Vec<char>`). See `toml_type_label` for the mapping
    /// rules; the source-level type is intentionally not surfaced,
    /// since TOML authors don't write Rust syntax in `dylint.toml`.
    pub type_label: String,
    /// Per-field `///` doc comment, in markdown form.
    pub doc_markdown: String,
    /// Whether the field is optional or mandatory in TOML.
    pub optionality: Optionality,
}

/// Whether a [`ConfigField`] is optional or mandatory in TOML. Its
/// lower-case string form (`"optional"` / `"mandatory"`) doubles as
/// the HTML badge label and, prefixed with `badge-`, the badge's CSS
/// class, so the HTML renderer reads it off the `strum`-derived
/// `AsRef<str>` rather than hand-writing the two words. The markdown
/// catalogue, where the word opens a sentence-like bullet instead of
/// filling a badge, uses [`Optionality::label`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, AsRefStr)]
#[strum(serialize_all = "snake_case")]
pub enum Optionality {
    Optional,
    Mandatory,
}

impl Optionality {
    /// Sentence-case form of the same word.
    pub fn label(self) -> &'static str {
        match self {
            Optionality::Optional => "Optional",
            Optionality::Mandatory => "Mandatory",
        }
    }
}

/// A non-built-in type that one of the `Config` fields references.
/// Renders as a sub-block under the rule's Configuration section so
/// readers know what shape an enum variant or nested struct takes
/// in TOML without leaving the page.
#[derive(Clone)]
pub struct TypeDoc {
    /// Rust identifier of the type (e.g. `Scope`).
    pub name: String,
    /// Doc comment attached to the `enum` or `struct` definition.
    pub doc_markdown: String,
    /// Whether the type is an enum or a struct, and the per-variant
    /// or per-field detail that comes with it.
    pub kind: TypeKind,
}

#[derive(Clone)]
pub enum TypeKind {
    Enum { variants: Vec<EnumVariant> },
    Struct { fields: Vec<StructField> },
}

#[derive(Clone)]
pub struct EnumVariant {
    /// Rust identifier, e.g. `Line`.
    pub rust_name: String,
    /// The string a TOML author would write, typically
    /// `rust_name` lowercased and snake-cased when the enum carries
    /// `#[serde(rename_all = "snake_case")]`.
    pub serialized: String,
    pub doc_markdown: String,
}

/// A field of a project-local struct surfaced under a rule's
/// Types section. Mirrors [`ConfigField`] for the nested-struct
/// case, but the renderer omits the optional badge here. A custom
/// struct's TOML representation requires every field to be present,
/// since serde's `default` attribute belongs to the top-level
/// `Config` deserialisation, not nested.
#[derive(Clone)]
pub struct StructField {
    /// The TOML key for this field, after applying the struct's
    /// own serde rename rules where present.
    pub name: String,
    /// TOML label for the field's type. See
    /// `toml_type_label` for the mapping.
    pub type_label: String,
    /// Per-field `///` doc comment, in markdown form.
    pub doc_markdown: String,
}
