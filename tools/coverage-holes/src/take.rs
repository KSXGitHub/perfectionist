//! The `take_*` parsers that the LCOV parser and the diff parser share.

use core::str::FromStr;

#[cfg(test)]
mod tests;

/// Takes a non-empty run of ASCII digits from the front of `input` as a
/// number, declining when the digits do not fit in `Number`.
pub(crate) fn take_number<Number: FromStr>(input: &str) -> Option<(Number, &str)> {
    let end = input.bytes().take_while(u8::is_ascii_digit).count();
    let (digits, rest) = input.split_at(end);
    let number = digits.parse().ok()?;
    Some((number, rest))
}
