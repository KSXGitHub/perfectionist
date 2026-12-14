//! The lines a change adds, read from the output of `git diff -U0` run
//! with `--src-prefix=a/ --dst-prefix=b/`.
//!
//! A file header `+++ b/<path>` names the file a patch adds lines to, and
//! `+++ /dev/null` a file the patch deletes. git quotes a path that holds
//! a `"`, a `\`, a control character or, unless `core.quotePath` is off, a
//! byte outside ASCII, and follows a path that holds a space with a tab.
//!
//! A hunk header `@@ -<old>[,<count>] +<new>[,<count>] @@` names the lines
//! the hunk adds, and exactly as many removed and added lines as its
//! counts give follow it, with no context line between them. The parser
//! counts them off, so a removed or added line that starts with `--- `,
//! `+++ ` or `@@ ` is not read as a header.

#[cfg(test)]
pub(crate) mod test_fixtures;

use super::take::take_number;
use core::mem;
use core::ops::RangeInclusive;
use derive_more::Display;

#[cfg(test)]
mod test_added_lines;
#[cfg(test)]
mod test_file_headers;
#[cfg(test)]
mod test_hunks;
#[cfg(test)]
mod test_malformed;
#[cfg(test)]
mod test_quoted_paths;

/// The lines a change adds to one file.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct AddedLines {
    /// The file's path relative to the repository's top level.
    pub(crate) path: String,
    /// The added lines, as runs in ascending order.
    pub(crate) runs: Vec<RangeInclusive<u32>>,
}

#[derive(Debug, Display, PartialEq, Eq)]
#[display("line {line} of the diff: {kind}")]
pub(crate) struct ParseError {
    line: usize,
    kind: ParseErrorKind,
}

#[derive(Debug, Display, PartialEq, Eq)]
pub(crate) enum ParseErrorKind {
    #[display("a file header that is neither `+++ b/<path>` nor `+++ /dev/null`")]
    MalformedFileHeader,
    #[display("a hunk header that is not `@@ -<old>[,<count>] +<new>[,<count>] @@`")]
    MalformedHunkHeader,
    #[display("a hunk before any file header, or one that adds lines to `/dev/null`")]
    HunkOutsideFile,
    #[display("a line beyond its hunk's counts, or one that is neither removed nor added")]
    MalformedHunkLine,
    #[display("the diff ends inside the hunk that starts on this line")]
    TruncatedHunk,
}

impl AddedLines {
    /// Every line of a file of `line_count` lines.
    pub(crate) fn whole_file(path: String, line_count: u32) -> Self {
        let mut runs = Vec::new();
        if line_count > 0 {
            runs.push(1..=line_count);
        }
        AddedLines { path, runs }
    }

    /// The added lines in ascending order.
    pub(crate) fn lines(&self) -> impl Iterator<Item = u32> + '_ {
        self.runs.iter().cloned().flatten()
    }

    /// Whether the change adds any of `lines`.
    pub(crate) fn adds_any(&self, lines: RangeInclusive<u32>) -> bool {
        self.runs
            .iter()
            .filter(|run| run.start() <= lines.end())
            .any(|run| lines.start() <= run.end())
    }
}

/// The file the latest file header names.
enum Target {
    /// No file header yet.
    Start,
    /// `+++ /dev/null`.
    Deleted,
    Added(AddedLines),
}

/// The lines a hunk has left to come.
#[derive(Clone, Copy)]
struct Remaining {
    removed: u32,
    added: u32,
    /// The line of the diff that holds the hunk's header.
    header: usize,
}

/// Parses the output of `git diff -U0` into the lines it adds to each file,
/// leaving out a file it adds no line to.
pub(crate) fn parse_diff(diff: &str) -> Result<Vec<AddedLines>, ParseError> {
    let mut files = Vec::new();
    let mut target = Target::Start;
    let mut remaining: Option<Remaining> = None;
    for (index, line) in diff.lines().enumerate() {
        let error = |kind| ParseError {
            line: index + 1,
            kind,
        };
        if let Some(hunk) = remaining {
            let hunk = take_hunk_line(hunk, line)
                .ok_or_else(|| error(ParseErrorKind::MalformedHunkLine))?;
            remaining = (hunk.removed > 0 || hunk.added > 0).then_some(hunk);
        } else if let Some(name) = line.strip_prefix("+++ ") {
            let path = parse_file_header(name)
                .ok_or_else(|| error(ParseErrorKind::MalformedFileHeader))?;
            let next = match path {
                Some(path) => Target::Added(AddedLines {
                    path,
                    runs: Vec::new(),
                }),
                None => Target::Deleted,
            };
            push_added(&mut files, mem::replace(&mut target, next));
        } else if let Some(header) = line.strip_prefix("@@ ") {
            let hunk = parse_hunk_header(header)
                .ok_or_else(|| error(ParseErrorKind::MalformedHunkHeader))?;
            match (&mut target, hunk.added) {
                (Target::Added(file), 1..) => file.runs.push(hunk.new_lines()),
                (Target::Added(_) | Target::Deleted, 0) => {}
                _ => return Err(error(ParseErrorKind::HunkOutsideFile)),
            }
            remaining = (hunk.removed > 0 || hunk.added > 0).then_some(Remaining {
                removed: hunk.removed,
                added: hunk.added,
                header: index + 1,
            });
        }
    }
    if let Some(hunk) = remaining {
        return Err(ParseError {
            line: hunk.header,
            kind: ParseErrorKind::TruncatedHunk,
        });
    }
    push_added(&mut files, target);
    Ok(files)
}

/// Adds the file `target` names to `files` when the diff adds lines to it.
fn push_added(files: &mut Vec<AddedLines>, target: Target) {
    if let Target::Added(file) = target
        && !file.runs.is_empty()
    {
        files.push(file);
    }
}

/// Counts `line` off the lines `hunk` has left, or declines when the hunk
/// has no line of its kind left.
fn take_hunk_line(hunk: Remaining, line: &str) -> Option<Remaining> {
    match line.bytes().next() {
        Some(b'-') => Some(Remaining {
            removed: hunk.removed.checked_sub(1)?,
            ..hunk
        }),
        Some(b'+') => Some(Remaining {
            added: hunk.added.checked_sub(1)?,
            ..hunk
        }),
        Some(b'\\') => Some(hunk),
        _ => None,
    }
}

/// The counts of a hunk header.
struct HunkHeader {
    removed: u32,
    new_start: u32,
    added: u32,
}

impl HunkHeader {
    /// The lines the hunk adds. Only called with `added` above zero.
    fn new_lines(&self) -> RangeInclusive<u32> {
        self.new_start..=self.new_start + (self.added - 1)
    }
}

/// Parses a hunk header after its leading `@@ `, ignoring whatever follows
/// the ` @@` that closes its ranges.
fn parse_hunk_header(header: &str) -> Option<HunkHeader> {
    let rest = header.strip_prefix('-')?;
    let (_, rest) = take_number::<u32>(rest)?;
    let (removed, rest) = take_count(rest)?;
    let rest = rest.strip_prefix(" +")?;
    let (new_start, rest) = take_number::<u32>(rest)?;
    let (added, rest) = take_count(rest)?;
    if !rest.starts_with(" @@") {
        return None;
    }
    if added > 0 {
        new_start.checked_add(added - 1)?;
    }
    Some(HunkHeader {
        removed,
        new_start,
        added,
    })
}

/// Takes the `,<count>` of a hunk header's range, which defaults to 1 when
/// absent.
fn take_count(input: &str) -> Option<(u32, &str)> {
    match input.strip_prefix(',') {
        Some(rest) => take_number(rest),
        None => Some((1, input)),
    }
}

/// Parses the name of a file header after its leading `+++ ` into the path
/// without its `b/` prefix, or into `None` for `/dev/null`.
fn parse_file_header(name: &str) -> Option<Option<String>> {
    let name = name.strip_suffix('\t').unwrap_or(name);
    if name == "/dev/null" {
        return Some(None);
    }
    let path = if name.starts_with('"') {
        let (path, rest) = take_quoted(name)?;
        rest.is_empty().then_some(path)?
    } else {
        name.to_owned()
    };
    path.strip_prefix("b/").map(str::to_owned).map(Some)
}

/// Takes a `"`-delimited string, undoing the C-style escapes git quotes a
/// path with.
fn take_quoted(input: &str) -> Option<(String, &str)> {
    let mut rest = input.strip_prefix('"')?;
    let mut bytes = Vec::new();
    loop {
        let mut chars = rest.chars();
        match chars.next()? {
            '"' => return Some((String::from_utf8_lossy(&bytes).into_owned(), chars.as_str())),
            '\\' => {
                let (byte, after) = take_escape(chars.as_str())?;
                bytes.push(byte);
                rest = after;
            }
            other => {
                let mut buffer = [0; 4];
                bytes.extend_from_slice(other.encode_utf8(&mut buffer).as_bytes());
                rest = chars.as_str();
            }
        }
    }
}

/// Takes the escape after a backslash in a quoted path, as the byte it
/// stands for.
fn take_escape(input: &str) -> Option<(u8, &str)> {
    let mut chars = input.chars();
    let byte = match chars.next()? {
        'a' => 0x07,
        'b' => 0x08,
        't' => b'\t',
        'n' => b'\n',
        'v' => 0x0b,
        'f' => 0x0c,
        'r' => b'\r',
        '"' => b'"',
        '\\' => b'\\',
        _ => return take_octal_byte(input),
    };
    Some((byte, chars.as_str()))
}

/// Takes three octal digits as the byte they spell.
fn take_octal_byte(input: &str) -> Option<(u8, &str)> {
    let digits = input.get(..3)?;
    // `u8::from_str_radix` accepts a leading `+`, so without this check
    // `\+12` would read as byte 10.
    if !digits.bytes().all(|byte| matches!(byte, b'0'..=b'7')) {
        return None;
    }
    let byte = u8::from_str_radix(digits, 8).ok()?;
    Some((byte, &input[digits.len()..]))
}
