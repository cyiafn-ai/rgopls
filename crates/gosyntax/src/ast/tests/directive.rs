//! Tests of directive comments, on the tables of Go's `directive_test.go`.

use super::super::Directive;

/// What `Directive::parse` gives for `text`, as `tool|name|args|offset`.
fn parsed(text: &str) -> Option<String> {
    let directive = Directive::parse(text.as_bytes())?;
    let part = String::from_utf8_lossy;
    Some(format!(
        "{}|{}|{}|{}",
        part(directive.tool),
        part(directive.name),
        part(directive.args),
        directive.args_offset
    ))
}

/// The arguments of the directive `//go:x` followed by `args`, as
/// `offset:arg` joined with `|`, where offsets count from the start of
/// `args`.
fn arguments(args: &str) -> Option<String> {
    let text = format!("//go:x{args}");
    let directive = Directive::parse(text.as_bytes())?;
    let shown: Vec<String> = directive
        .parse_args()?
        .iter()
        .map(|arg| format!("{}:{}", arg.offset - 6, String::from_utf8_lossy(&arg.arg)))
        .collect();
    Some(shown.join("|"))
}

#[test]
fn a_directive_is_its_tool_its_name_and_its_arguments() {
    let cases = [
        (
            "//go:generate stringer -type Op -trimprefix Op",
            "go|generate|stringer -type Op -trimprefix Op|14",
        ),
        ("//go:build ignore", "go|build|ignore|11"),
        ("//go:build  foo bar", "go|build|foo bar|12"),
        ("//go:build foo ", "go|build|foo|11"),
        ("//go:embed", "go|embed||10"),
        ("//go:embed \t ", "go|embed||13"),
        ("//lint123:ignore\u{a0}x\u{3000}", "lint123|ignore|x|18"),
        ("//a:b:c d", "a|b:c|d|8"),
    ];
    for (text, want) in cases {
        assert_eq!(parsed(text).as_deref(), Some(want), "{text}");
    }
}

#[test]
fn an_ordinary_comment_is_no_directive() {
    let comments = [
        "// not a directive",
        "go:generate",
        "",
        "//",
        "//go:",
        "//:generate",
        "//Go:inline",
        "//go:Inline",
        "//go: inline",
        "//go:*",
        "//export foo",
        "//extern foo",
        "//line x.go:1",
        "/*go:embed x*/",
    ];
    for text in comments {
        assert_eq!(parsed(text), None, "{text}");
    }
}

#[test]
fn arguments_are_words_and_string_literals() {
    let cases = [
        (" stringer -type Op", "1:stringer|10:-type|16:Op"),
        (" \"foo bar\" baz", "1:foo bar|11:baz"),
        (" `foo bar` baz", "1:foo bar|11:baz"),
        (
            " \"foo\\U0001F60Abar\" `a\\tb`",
            "1:foo\u{1f60a}bar|20:a\\tb",
        ),
        ("", ""),
        ("   foo   bar  ", "3:foo|9:bar"),
        (" a\"b c", "1:a\"b|5:c"),
        (" \"a\"\u{2003}b", "1:a|7:b"),
    ];
    for (args, want) in cases {
        assert_eq!(arguments(args).as_deref(), Some(want), "{args}");
    }
}

#[test]
fn a_wrong_string_literal_spoils_the_arguments() {
    for args in [" `foo", " \"foo\"bar", " a \"b\\q\"", " \"a\"\u{e9}"] {
        assert_eq!(arguments(args), None, "{args}");
    }
}
