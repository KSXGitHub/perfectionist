//! Render the collected [`Rule`]s into `index.html` by filling the
//! catalogue page's templates, `_pages::catalogue`. Those templates lay
//! the page out from what they are given; this module decides what that
//! is: each rule's anchor and source link, its badge, and its markdown
//! converted to HTML.

pub(crate) mod config;
pub(crate) mod markdown;

use crate::icons;
use crate::model::{DefaultState, NAMESPACE, RenderContext, Rule};
use crate::render::config::config_section;
use crate::render::markdown::{markdown_inline_to_html, markdown_to_html};
use _pages::catalogue;
use maud::{Markup, PreEscaped};

pub(crate) fn render_page(rules: &[Rule], context: &RenderContext<'_>) -> String {
    let RenderContext {
        git_ref,
        commit_sha,
        repo_url,
    } = *context;
    let nav_items = rules
        .iter()
        .map(|rule| {
            catalogue::nav_item(
                &anchor_for(&rule.namespaced),
                unnamespaced(&rule.namespaced),
            )
        })
        .collect::<Vec<_>>();
    let index_rows = rules.iter().map(index_row).collect::<Vec<_>>();
    let articles = rules
        .iter()
        .map(|rule| rule_article(rule, context))
        .collect::<Vec<_>>();
    catalogue::page(
        git_ref,
        commit_sha,
        repo_url,
        NAMESPACE,
        &nav_items,
        &index_rows,
        &articles,
        PreEscaped(icons::sprite()),
    )
}

fn index_row(rule: &Rule) -> Markup {
    catalogue::index_row(
        &anchor_for(&rule.namespaced),
        unnamespaced(&rule.namespaced),
        state_badge(rule.default_state),
        PreEscaped(markdown_inline_to_html(&rule.short_desc)),
    )
}

fn rule_article(rule: &Rule, context: &RenderContext<'_>) -> Markup {
    let RenderContext {
        commit_sha,
        repo_url,
        ..
    } = *context;
    // Build the URL-friendly path by joining components with `/`
    // instead of `Path::display`, which uses the host's native
    // separator and would emit `\` on Windows.
    let source_path = rule
        .relative_source
        .components()
        .map(|component| component.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/");
    let source_url = format!("{repo_url}/blob/{commit_sha}/{source_path}");
    let anchor = anchor_for(&rule.namespaced);
    catalogue::rule_article(
        &anchor,
        catalogue::rule_heading(&anchor, NAMESPACE, unnamespaced(&rule.namespaced)),
        state_badge(rule.default_state),
        PreEscaped(markdown_inline_to_html(&rule.short_desc)),
        PreEscaped(markdown_to_html(&rule.doc_markdown)),
        config_section(&rule.config),
        catalogue::source_link(&source_url, &source_path),
    )
}

fn state_badge(default_state: DefaultState) -> Markup {
    catalogue::state_badge(default_state == DefaultState::Active, default_state.word())
}

/// Build the in-page anchor for a rule. The fragment is
/// `/rule/<kebab-name>`, a `/rule/` prefix plus the rule's
/// unnamespaced name with `_` swapped for `-`, so a permalink
/// reads `#/rule/path-qualification-mismatch` rather than the old
/// `#perfectionist-path_qualification_mismatch`. The leading slash makes the
/// fragment look like a route, and the value doubles as the
/// target element's `id`. Slashes are legal in an HTML `id`
/// (only ASCII whitespace is forbidden) and in a URL fragment,
/// but they are *not* legal in a bare CSS id selector, so any JS
/// that resolves the fragment must use `getElementById`, not
/// `querySelector("#" + ...)`.
fn anchor_for(namespaced: &str) -> String {
    format!("/rule/{}", unnamespaced(namespaced).replace('_', "-"))
}

fn unnamespaced(namespaced: &str) -> &str {
    namespaced.strip_prefix(NAMESPACE).unwrap_or(namespaced)
}

#[cfg(test)]
mod test_assets;
#[cfg(test)]
mod test_fixtures;
#[cfg(test)]
mod test_nav;
#[cfg(test)]
mod test_rules;
