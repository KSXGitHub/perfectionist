//! Which comparison a pair of string-like types gets, so that dropping
//! a conversion can be checked against the answer it would change.
//!
//! Every type here is compared by content, and the content comes in two
//! kinds. A byte sequence compares byte for byte. A path compares
//! component for component, which makes `"a/b"` and `"a//b"` equal, so
//! the two kinds disagree on inputs a rewrite can reach.
//!
//! std decides which kind runs from *either* operand: the impls pairing
//! a path against an OS string or a `str` all delegate to `Path`'s own
//! equality, so one path operand makes the whole comparison
//! component-wise. [`comparison_kind`] is that rule.
//!
//! A type this module cannot name answers `None`, and a caller that
//! cannot name all three operand types declines to report. The set is
//! deliberately closed: a third-party type's equality could compare
//! anything, so no rewrite of it can be claimed to preserve an answer.

use clippy_utils::sym as clippy_sym;
use rustc_lint::LateContext;
use rustc_middle::ty::{self, Ty};
use rustc_span::{Symbol, sym};

/// How a type's values compare against another's.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Family {
    /// Compared byte for byte: `str`, `OsStr`, `[u8]`, `CStr` and the
    /// owned forms of each.
    Bytes,
    /// Compared component for component: `Path` and `PathBuf`.
    Path,
}

/// The std types compared byte for byte, keyed by `rustc_diagnostic_item`.
const BYTE_TYPES: &[Symbol] = &[
    clippy_sym::OsStr,
    clippy_sym::OsString,
    sym::cstring_type,
    sym::CStr,
];

/// The std types compared component for component, keyed by
/// `rustc_diagnostic_item`.
const PATH_TYPES: &[Symbol] = &[clippy_sym::Path, clippy_sym::PathBuf];

/// The family `ty` compares in, with references and smart pointers
/// peeled, or `None` for a type this module cannot name.
///
/// References come off because a reference compares by comparing what it
/// points at. The pointee is what decides the family, and the reference
/// depth that decides whether a rewrite *compiles* is read from the
/// operand types themselves rather than from here.
pub(super) fn family_of<'tcx>(cx: &LateContext<'tcx>, ty: Ty<'tcx>) -> Option<Family> {
    let ty = ty.peel_refs();
    match ty.kind() {
        ty::Str => return Some(Family::Bytes),
        // A byte-string literal arrives as an array and a slice of it as
        // a slice, and both compare element for element against the
        // other spellings of the same bytes.
        ty::Slice(element) | ty::Array(element, _) if is_byte(*element) => {
            return Some(Family::Bytes);
        }
        ty::Adt(..) => {}
        _ => return None,
    }
    let ty::Adt(adt, arguments) = ty.kind() else {
        return None;
    };
    let did = adt.did();
    // `String` and `Box` are lang items rather than diagnostic items.
    if Some(did) == cx.tcx.lang_items().string() {
        return Some(Family::Bytes);
    }
    // A `Cow<'_, B>` and a `Box<T>` compare as the thing they hold, so
    // the payload decides which family they are in.
    if Some(did) == cx.tcx.lang_items().owned_box() || cx.tcx.is_diagnostic_item(sym::Cow, did) {
        return arguments
            .types()
            .next()
            .and_then(|payload| family_of(cx, payload));
    }
    // A `Vec<u8>` compares against the other spellings of the same
    // bytes element for element, so it joins the byte family directly
    // rather than through a payload that is a byte on its own.
    if cx.tcx.is_diagnostic_item(sym::Vec, did) {
        return arguments
            .types()
            .next()
            .filter(|element| is_byte(*element))
            .map(|_| Family::Bytes);
    }
    if PATH_TYPES
        .iter()
        .any(|name| cx.tcx.is_diagnostic_item(*name, did))
    {
        return Some(Family::Path);
    }
    BYTE_TYPES
        .iter()
        .any(|name| cx.tcx.is_diagnostic_item(*name, did))
        .then_some(Family::Bytes)
}

/// Whether `ty` is the byte a string-like buffer holds.
///
/// The families here are the string-like ones, so a sequence of
/// anything else is left unnamed rather than read as a byte buffer.
fn is_byte(ty: Ty<'_>) -> bool {
    matches!(ty.kind(), ty::Uint(ty::UintTy::U8))
}

/// The family a comparison between `left` and `right` runs in.
///
/// One path operand is enough, because std pairs a path against an OS
/// string or a `str` by delegating to `Path`'s own equality.
pub(super) fn comparison_kind(left: Family, right: Family) -> Family {
    if left == Family::Path || right == Family::Path {
        Family::Path
    } else {
        Family::Bytes
    }
}
