//! Tests of what the scanner offers a decoder of its own: the text of
//! one value, and Go's rule for which field takes a member.

use crate::{Cursor, is_field, parse, raw};

#[test]
fn a_member_goes_to_a_field_whatever_its_case() {
    let taken = [
        ("id", "id"),
        ("ID", "id"),
        ("textdocument", "textDocument"),
        ("TEXTDOCUMENT", "textDocument"),
        // Go folds two characters outside ASCII to a letter.
        ("\u{17f}etting\u{17f}", "settings"),
        ("to\u{212a}en", "token"),
        ("\u{212a}IND", "kind"),
    ];
    for (written, field) in taken {
        assert!(is_field(written, field), "{written} {field}");
    }
    let left = [
        ("", "id"),
        ("i", "id"),
        ("idx", "id"),
        ("i_d", "id"),
        ("i-d", "id"),
        // A dotless i is no i, and a sharp s is no s.
        ("\u{131}d", "id"),
        ("\u{df}ettings", "settings"),
        ("\u{212a}ind", "sind"),
        ("\u{17f}ind", "kind"),
    ];
    for (written, field) in left {
        assert!(!is_field(written, field), "{written} {field}");
    }
}

#[test]
fn a_raw_value_is_its_text_without_the_space_before_it() {
    let text = b" [1, {\"a\":null}] ,\"next\"";
    let mut cursor = Cursor::new(text);
    assert_eq!(raw(&mut cursor, 0), Ok(&b"[1, {\"a\":null}]"[..]));
    assert_eq!(cursor.peek_after_space(), Some(b','));
    cursor.pos += 1;
    assert_eq!(raw(&mut cursor, 0), Ok(&b"\"next\""[..]));
    assert_eq!(cursor.end(), Ok(()));
}

#[test]
fn a_raw_value_is_checked_as_the_parser_checks_it() {
    for text in ["[1,]", "{\"a\":tru}", "\"\\x\"", "01", "[1"] {
        let mut cursor = Cursor::new(text.as_bytes());
        let scanned = raw(&mut cursor, 0).and_then(|_| cursor.end());
        assert_eq!(scanned.err(), parse(text.as_bytes()).err(), "{text}");
        assert!(scanned.is_err(), "{text}");
    }
}

#[test]
fn depth_counts_open_arrays_and_objects_outside_strings() {
    let texts: [&[u8]; 6] = [
        b"1",
        b"[]",
        b"[{},[[]]]",
        br#"{"a":"[[[{"}"#,
        br#"["\"[",[["\\"]]]"#,
        b"[[]][[[]]]",
    ];
    assert_eq!(texts.map(crate::depth), [0, 1, 3, 1, 3, 3]);
}
