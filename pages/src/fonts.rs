//! The files shipped beside the page that this repository does not
//! hold. They live in the sibling KSXGitHub/perfectionist-binary-assets
//! repo, and `gen-docs` fetches them into the output directory.

/// The files the page downloads and ships beside `index.html`, as
/// `(filename, url)` pairs. `filename` is the name the file is written
/// under in the cache and the output (for the font it must match the name
/// `base.css` references in `url(...)`); `url` is where it is fetched from
/// on a cache miss. Both the variable Cantarell font and the OFL license
/// text it ships under are listed. OFL requires the license to
/// accompany every redistributed copy, and the rendered site is one
/// such copy.
pub const DOWNLOADS: &[(&str, &str)] = &[
    (
        "cantarell.otf",
        "https://raw.githubusercontent.com/KSXGitHub/perfectionist-binary-assets/0b60937fbb/Cantarell/0.303/Cantarell-VF.otf",
    ),
    (
        "Cantarell-OFL.txt",
        "https://raw.githubusercontent.com/KSXGitHub/perfectionist-binary-assets/0b60937fbb/Cantarell/0.303/COPYING",
    ),
];
