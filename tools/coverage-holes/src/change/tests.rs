use super::line_count;

#[test]
fn lines_counted_with_or_without_a_final_newline() {
    assert_eq!(line_count(b""), 0);
    assert_eq!(line_count(b"\n"), 1);
    assert_eq!(line_count(b"a"), 1);
    assert_eq!(line_count(b"a\n"), 1);
    assert_eq!(line_count(b"a\nb"), 2);
    assert_eq!(line_count(b"a\nb\n"), 2);
    assert_eq!(line_count(b"a\n\n\nb\n"), 4);
    assert_eq!(line_count(b"a\r\nb\r\n"), 2);
    assert_eq!(line_count(b"\xff\xfe\n\xff"), 2);
}
