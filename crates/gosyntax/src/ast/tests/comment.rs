//! Tests of the text of a comment group, on the tables of Go's own
//! `TestCommentText` and `TestIsDirective`.

use super::super::{group_text, is_directive};

/// Each row is the comments of a group, joined with a NUL, and the text
/// Go gives.
const TEXTS: [[&str; 2]; 25] = [
    ["//", ""],
    ["//   ", ""],
    ["//\0//\0//   ", ""],
    ["// foo   ", "foo\n"],
    ["//\0//\0// foo", "foo\n"],
    ["// foo  bar  ", "foo  bar\n"],
    ["// foo\0// bar", "foo\nbar\n"],
    ["// foo\0//\0//\0//\0// bar", "foo\n\nbar\n"],
    ["// foo\0/* bar */", "foo\n bar\n"],
    ["//\0//\0//\0// foo\0//\0//\0//", "foo\n"],
    ["/**/", ""],
    ["/*   */", ""],
    ["/**/\0/**/\0/*   */", ""],
    ["/* Foo   */", " Foo\n"],
    ["/* Foo  Bar  */", " Foo  Bar\n"],
    ["/* Foo*/\0/* Bar*/", " Foo\n Bar\n"],
    ["/* Foo*/\0/**/\0/**/\0/**/\0// Bar", " Foo\n\nBar\n"],
    ["/* Foo*/\0/*\n*/\0//\0/*\n*/\0// Bar", " Foo\n\nBar\n"],
    ["/* Foo*/\0// Bar", " Foo\nBar\n"],
    ["/* Foo\n Bar*/", " Foo\n Bar\n"],
    ["// foo\0//go:noinline\0// bar\0//:baz", "foo\nbar\n:baz\n"],
    ["// foo\0//lint123:ignore\0// bar", "foo\nbar\n"],
    // Not in Go's table: a form feed is no space to strip, a carriage
    // return is, and a comment that the end of the file cuts short has
    // no text.
    ["// a\x0c \t", "a\x0c\n"],
    ["/* a \r\n b\r*/", " a\n b\n"],
    ["/*", ""],
];

#[test]
fn a_group_has_the_text_go_gives_it() {
    for [comments, text] in TEXTS {
        let got = group_text(comments.split('\0').map(str::as_bytes));
        assert_eq!(String::from_utf8_lossy(&got), text, "{comments}");
    }
}

#[test]
fn a_directive_is_a_tool_a_colon_and_a_name() {
    let directives = [
        "go:inline",
        "lint:ignore",
        "lint:1234",
        "1234:lint",
        "go:x*",
        "export foo",
        "extern foo",
        "line x.go:1",
    ];
    for text in directives {
        assert!(is_directive(text.as_bytes()), "{text}");
    }
    let others = [
        "abc",
        "Go:inline",
        "go:Inline",
        ":inline",
        "go: inline",
        "go:",
        "go:*",
        "expert foo",
        "g-o:inline",
        "",
    ];
    for text in others {
        assert!(!is_directive(text.as_bytes()), "{text}");
    }
}
