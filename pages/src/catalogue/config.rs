//! The per-rule Configuration block: the `<details>` panel
//! listing each TOML key, plus the per-type sub-blocks describing
//! the shape of any project-local enums or structs the fields reach.

use crate::catalogue::{breakable_lint_name, icon};
use crate::icons::{DISCLOSURE_CLOSED, DISCLOSURE_OPEN};
use maud::{Markup, html};

/// The per-rule configuration block, for the `dylint.toml` table `key`:
/// its `fields`, each a [`config_field`], and the `custom_types` they
/// reach, each a [`custom_type`]. Two shapes:
///
/// 1. When the rule has at least one configurable field, wrap the
///    block in a `<details>` element, collapsed by default. The
///    rule's description above is what most catalogue readers came
///    for; configuration is reference material that can stay
///    hidden until clicked. Modern browsers auto-expand a closed
///    `<details>` when find-in-page hits something inside it, so
///    search still works.
/// 2. When the rule has no fields (an empty `Config` struct,
///    e.g. `lint_attribute_trailing_comment`), render a single
///    inline line "Configuration: none." instead, and leave
///    `custom_types` out. The fact that the rule is not
///    configurable is itself information; omitting the section
///    entirely would leave readers wondering whether they missed a
///    knob.
pub fn config_section(key: &str, fields: &[Markup], custom_types: &[Markup]) -> Markup {
    if fields.is_empty() {
        return html! {
            p.config-none {
                strong { "Configuration:" }
                " none."
            }
        };
    }
    html! {
        details.config-details {
            summary.config-summary {
                // Both markers ship; rules.css shows the one that
                // matches the panel's state.
                (icon(DISCLOSURE_CLOSED.id, "disclosure-closed"))
                (icon(DISCLOSURE_OPEN.id, "disclosure-open"))
                "Configuration"
            }
            p {
                "Configure via "
                code { "dylint.toml" }
                " under "
                code { r#"[""# (breakable_lint_name(key)) r#""]"# }
                "."
            }
            dl.config {
                @for field in fields { (field) }
            }
            @if !custom_types.is_empty() {
                h4.config-types { "Types" }
                @for custom_type in custom_types { (custom_type) }
            }
        }
    }
}

/// One configurable key: its TOML `name` and `type_label`, a badge
/// showing `optionality`, and its `doc`. `mandatory` picks the badge's
/// class: a mandatory key has to be set in `dylint.toml`, while an
/// optional one has a default, which its doc states.
pub fn config_field(
    name: &str,
    type_label: &str,
    mandatory: bool,
    optionality: &str,
    doc: Option<Markup>,
) -> Markup {
    html! {
        dt {
            code.config-key { (name) }
            " : "
            code.config-type { (type_label) }
            " "
            span.badge.badge-mandatory[mandatory].badge-optional[!mandatory] { (optionality) }
        }
        dd { (documentation(doc)) }
    }
}

/// One project-local type a configurable key reaches, as a sub-block: its
/// Rust `name`, its `kind` (`enum` or `struct`), its `doc` where it has
/// one, and its `entries`, each an [`enum_variant`] or a
/// [`struct_field`].
pub fn custom_type(name: &str, kind: &str, doc: Option<Markup>, entries: &[Markup]) -> Markup {
    html! {
        div.custom-type {
            p.custom-type-heading {
                code.custom-type-name { (name) }
                " "
                span.custom-type-kind { (kind) }
            }
            @if let Some(doc) = doc { (doc) }
            @if !entries.is_empty() {
                dl.config {
                    @for entry in entries { (entry) }
                }
            }
        }
    }
}

/// One variant of a project-local enum: the string a TOML author writes
/// for it (`serialized`), the Rust identifier in parentheses where
/// `rust_name` gives one, and its `doc`.
pub fn enum_variant(serialized: &str, rust_name: Option<&str>, doc: Option<Markup>) -> Markup {
    html! {
        dt {
            code.config-key { r#"""# (serialized) r#"""# }
            @if let Some(rust_name) = rust_name {
                " "
                span.config-default {
                    "(Rust: "
                    code { (rust_name) }
                    ")"
                }
            }
        }
        dd { (documentation(doc)) }
    }
}

/// One field of a project-local struct: its TOML `name` and `type_label`,
/// and its `doc`. Unlike a [`config_field`] it carries no badge: a custom
/// struct's TOML representation requires every field to be present.
pub fn struct_field(name: &str, type_label: &str, doc: Option<Markup>) -> Markup {
    html! {
        dt {
            code.config-key { (name) }
            " : "
            code.config-type { (type_label) }
        }
        dd { (documentation(doc)) }
    }
}

/// An item's `doc`, or a note that it has none.
fn documentation(doc: Option<Markup>) -> Markup {
    html! {
        @if let Some(doc) = doc { (doc) } @else {
            p {
                em { "Undocumented." }
            }
        }
    }
}
