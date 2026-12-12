//! The page's icons: one file under `assets/` each, drawn through a
//! `<use>` of the sprite symbol its `id` names. `gen-docs` rewrites the
//! files into that sprite.

/// One icon: the `id` a `<use>` points at, and the file behind it.
pub struct Icon {
    pub id: &'static str,
    pub source: &'static str,
}

/// Name every icon once, as the stem shared by its `id` and its file.
///
/// Both are derived from that one token, and [`ICONS`] is the same
/// list again, so an `id` cannot name one file while the sprite holds
/// another, and no icon can be left out of the sprite.
macro_rules! icons {
    ($($vis:vis $name:ident = $stem:literal;)*) => {
        $($vis const $name: Icon = Icon {
            id: concat!("icon-", $stem),
            source: include_str!(concat!("assets/", $stem, ".svg")),
        };)*

        /// Every icon the page draws.
        pub const ICONS: &[Icon] = &[$($name),*];
    };
}

icons! {
    pub(crate) SEARCH = "search";
    pub(crate) FILTER = "filter";
    pub(crate) THEME_LIGHT = "theme-light";
    pub(crate) THEME_DARK = "theme-dark";
    pub(crate) THEME_SYSTEM = "theme-system";
    pub(crate) RULE_ANCHOR = "rule-anchor";
    pub(crate) RULE_JUMP = "rule-jump";
    pub(crate) NAV_MENU = "nav-menu";
    pub(crate) SETTINGS = "settings";
    pub(crate) CLOSE = "close";
    pub(crate) DISCLOSURE_CLOSED = "disclosure-closed";
    pub(crate) DISCLOSURE_OPEN = "disclosure-open";
}
