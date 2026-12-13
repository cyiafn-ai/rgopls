//! What no recorded session shows of the texts a definition reads: a
//! function in assembly, and the names of a file that stands for
//! Go's built-ins.

use protocol::{Position, Range};

use super::builtin::{Lost, place};
use super::in_assembly;
use crate::golang::File;

/// The range from `start` to `end` on line `line`.
fn on_line(line: u32, start: u32, end: u32) -> Range {
    let at = |character| Position { line, character };
    Range {
        start: at(start),
        end: at(end),
    }
}

#[test]
fn a_function_in_assembly_is_the_last_fit_of_the_first_line_with_one() {
    let cases = [
        // The `·` is two bytes.
        ("TEXT ·f(SB), $0\n", Some((7, 8))),
        ("TEXT·f<ABIInternal>(SB)", Some((6, 7))),
        ("TEXT runtime·f(SB)", Some((14, 15))),
        // The name must end at a `(` or a `<`, and start at the dot.
        ("TEXT ·f2(SB)\nTEXT ·ff(SB)\nTEXT ·f (SB)\n", None),
        // `TEXT` must end a word, and may be anywhere in the line.
        ("TEXTS ·f(SB)\nTEXT_ ·f(SB)\nTEXT1 ·f(SB)\n", None),
        ("// TEXTS TEXT ·f(SB)", Some((16, 17))),
        ("·f(SB) TEXT", None),
        ("#define TEXT\n", None),
        // The first `TEXT` of a line that ends a word counts.
        ("TEXT \u{b7}f(SB) TEXT", Some((7, 8))),
        ("TEXTS \u{b7}f( TEXT \u{b7}f(SB)", Some((18, 19))),
        // Of several in a line the last, of several lines the first.
        (
            "x\nTEXT ·f(SB) ·f<A>(SB) ·g(SB)\nTEXT ·f(SB)\n",
            Some((17, 18)),
        ),
        // A line ends at a line feed alone.
        ("TEXT\r ·f(SB)", Some((8, 9))),
        ("TEXT\n ·f(SB)", None),
    ];
    for (text, found) in cases {
        assert_eq!(in_assembly(text.as_bytes(), "f"), found, "{text:?}");
    }
    assert_eq!(in_assembly(b"TEXT \xc2\xb7long(SB)", "long"), Some((7, 11)));
}

#[test]
fn a_builtin_is_where_the_parser_of_go_declares_it() {
    let text = "package builtin\n\nfunc (t T) len() {}\n\nvar a, len, b, len int\n\nfunc len()\n\n\
        type int int\n\nconst int = 1\n\nfunc init() {}\n\nimport len \"x\"\n";
    let file = File::parse(text.as_bytes());
    // A method declares nothing, and of a list the last name counts.
    assert_eq!(place(&file, "len", false), Ok(on_line(4, 15, 18)));
    assert_eq!(place(&file, "a", false), Ok(on_line(4, 4, 5)));
    // The first declaration stands.
    assert_eq!(place(&file, "int", false), Ok(on_line(8, 5, 8)));
    assert_eq!(place(&file, "init", false), Err(Lost::Undeclared));
    assert_eq!(place(&file, "x", false), Err(Lost::Undeclared));
    assert_eq!(place(&file, "T", false), Err(Lost::Undeclared));
    let first = File::parse(b"package builtin\n\nfunc len()\n\nvar len int\n");
    assert_eq!(place(&first, "len", false), Ok(on_line(2, 5, 8)));
}

#[test]
fn the_method_of_error_is_the_first_name_of_its_first_element() {
    let method = |text: &str| place(&File::parse(text.as_bytes()), "error", true);
    let good = "package builtin\n\ntype error interface {\n\tFirst() string\n\tError()\n}\n";
    assert_eq!(method(good), Ok(on_line(3, 1, 6)));
    assert_eq!(method("package builtin\n"), Err(Lost::Undeclared));
    // gopls dies of each of these.
    for fatal in [
        "var error int\n",
        "func error()\n",
        "type error int\n",
        "type error interface{}\n",
        "type error interface{ any }\n",
        "var error int\n\ntype error interface{ Error() }\n",
    ] {
        let text = format!("package builtin\n\n{fatal}");
        assert_eq!(method(&text), Err(Lost::Fatal), "{fatal}");
    }
}
