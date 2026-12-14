use super::take_number;

#[test]
fn digits_taken_up_to_the_first_other_byte() {
    assert_eq!(take_number::<u32>("12"), Some((12, "")));
    assert_eq!(take_number::<u32>("12a,3"), Some((12, "a,3")));
    assert_eq!(take_number::<u32>("007 +1"), Some((7, " +1")));
}

/// A sign is no digit, though `str::parse` would read one.
#[test]
fn no_digit_declined() {
    for input in ["", "a1", "+1", "-1", " 1"] {
        assert_eq!(take_number::<u32>(input), None, "{input:?}");
    }
}

#[test]
fn digits_beyond_the_type_declined() {
    assert_eq!(take_number::<u32>("4294967295"), Some((u32::MAX, "")));
    assert_eq!(take_number::<u32>("4294967296"), None);
    assert_eq!(take_number::<u8>("256,"), None);
}
