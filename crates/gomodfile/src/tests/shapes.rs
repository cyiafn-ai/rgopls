//! Go's `TestParsePunctuation` and `TestComments`, and the errors.

use std::fmt::Write as _;

use super::super::{Comments, FileSyntax, LineBlock, ParseError, Position, Run, Stmt, parse};
use super::dump;

/// From Go's `TestParsePunctuation`: a text and its tokens.
const PUNCTUATION: [(&str, &str); 5] = [
    ("require ()", "require ( )"),
    ("require []{},", "require [ ] { } ,"),
    ("require a[b]c{d}e,", "require a [ b ] c { d } e ,"),
    ("require (\n\ta[b]\n)", "require ( a [ b ] )"),
    ("require [v1.0.0, v1.1.0)", "require [ v1.0.0 , v1.1.0 )"),
];

/// From Go's `TestComments`: a text and where each comment ends up.
const COMMENTS: [(&str, &str); 4] = [
    (
        "\n// a\n// b\n",
        "comments before \"// a\"\ncomments before \"// b\"\n",
    ),
    (
        "\n// a\n\n// b\nmodule m // c\n// d\n\n// e\n",
        "comments before \"// a\"\nline before \"// b\"\nline suffix \"// c\"\n\
         comments before \"// d\"\ncomments before \"// e\"\n",
    ),
    (
        "\n// a\n\n// b\nblock ( // c\n\t// d\n\n\t// e\n\tx // f\n\t// g\n\n\t// h\n) // i\n// j\n\n// k\n",
        "comments before \"// a\"\nblock before \"// b\"\nlparen suffix \"// c\"\n\
         blockline before \"// d\"\nblockline before \"\"\nblockline before \"// e\"\n\
         blockline suffix \"// f\"\nrparen before \"// g\"\nrparen before \"\"\n\
         rparen before \"// h\"\nrparen suffix \"// i\"\ncomments before \"// j\"\n\
         comments before \"// k\"\n",
    ),
    ("// a\r\r\n", "comments before \"// a\\r\"\n"),
];

/// Texts that are not files, and Go 1.27.0's error for each with
/// `line:rune:byte` before it.
const ERRORS: [(&str, &str); 15] = [
    ("x \"abc", "1:3:2 go.mod:1:3: unexpected EOF in string"),
    ("x \"abc\\", "1:3:2 go.mod:1:3: unexpected EOF in string"),
    ("x `abc\n", "1:7:6 go.mod:1:7: unexpected newline in string"),
    (
        "x /* y */",
        "1:3:2 go.mod:1:3: mod files must use // comments (not /* */ comments)",
    ),
    (
        "x y/*z",
        "1:4:3 go.mod:1:4: mod files must use // comments (not /* */ comments)",
    ),
    (
        "x\x0by",
        "1:2:1 go.mod:1:2: unexpected input character '\\v'",
    ),
    (
        "a\u{a0}",
        "1:2:1 go.mod:1:2: unexpected input character '\\u00a0'",
    ),
    (
        "a\x00",
        "1:2:1 go.mod:1:2: unexpected input character '\\x00'",
    ),
    (
        "a \x7f",
        "1:3:2 go.mod:1:3: unexpected input character '\\x7f'",
    ),
    (
        "\u{e0001}",
        "1:1:0 go.mod:1: unexpected input character '\\U000e0001'",
    ),
    (
        "\u{e9}\u{4e16} \0",
        "1:4:6 go.mod:1:4: unexpected input character '\\x00'",
    ),
    (
        "x (\n",
        "2:1:4 go.mod:2: syntax error (unterminated block started at go.mod:1:1)",
    ),
    (
        "\n  x (\n y",
        "3:3:9 go.mod:3:3: syntax error (unterminated block started at go.mod:2:3)",
    ),
    (
        "x (\n) y",
        "2:4:7 go.mod:2:4: syntax error (expected newline after closing paren)",
    ),
    (
        "x (\n) (",
        "2:4:7 go.mod:2:4: syntax error (expected newline after closing paren)",
    ),
];

/// The tokens of a file, with the parentheses of its blocks.
fn words(file: &FileSyntax) -> String {
    let mut runs = Vec::new();
    for stmt in file.stmts() {
        match stmt {
            Stmt::Comments(_) => {}
            Stmt::Line(line) => runs.push(texts(file, line.tokens)),
            Stmt::Block(block) => {
                runs.push(texts(file, block.tokens));
                runs.push("(".to_owned());
                runs.extend(block.lines.iter().map(|line| texts(file, line.tokens)));
                runs.push(")".to_owned());
            }
        }
    }
    runs.join(" ")
}

/// The tokens of one run, with a space between them.
fn texts(file: &FileSyntax, run: Run) -> String {
    let tokens = file.tokens(run).iter();
    let texts = tokens.map(|&token| file.text(token).escape_ascii().to_string());
    texts.collect::<Vec<_>>().join(" ")
}

/// One line for each comment of a node, as Go's test prints them.
fn listed(out: &mut String, file: &FileSyntax, node: &str, comments: &Comments) {
    let groups = [("before", comments.before), ("suffix", comments.suffix)];
    for (group, run) in groups {
        for comment in file.comments(run) {
            let token = file.text(comment.token).escape_ascii();
            writeln!(out, "{node} {group} \"{token}\"").unwrap();
        }
    }
}

/// [`listed`] for a block and its parts.
fn listed_block(out: &mut String, file: &FileSyntax, block: &LineBlock) {
    listed(out, file, "block", &block.comments);
    listed(out, file, "lparen", &block.lparen.comments);
    for line in &block.lines {
        listed(out, file, "blockline", &line.comments);
    }
    listed(out, file, "rparen", &block.rparen.comments);
}

#[test]
fn brackets_and_commas_are_tokens_of_their_own() {
    for (text, want) in PUNCTUATION {
        let file = parse("go.mod", text.as_bytes()).unwrap();
        assert_eq!(words(&file), want, "{text:?}");
    }
}

#[test]
fn a_comment_belongs_to_the_node_go_gives_it_to() {
    for (text, want) in COMMENTS {
        let file = parse("go.mod", text.as_bytes()).unwrap();
        let mut out = String::new();
        assert!(file.before().is_empty(), "{text:?}");
        for stmt in file.stmts() {
            match stmt {
                Stmt::Comments(block) => listed(&mut out, &file, "comments", &block.comments),
                Stmt::Line(line) => listed(&mut out, &file, "line", &line.comments),
                Stmt::Block(block) => listed_block(&mut out, &file, block),
            }
        }
        assert_eq!(out, want, "{text:?}");
    }
}

#[test]
fn an_error_has_the_message_and_place_of_go() {
    for (text, want) in ERRORS {
        assert_eq!(dump(text.as_bytes()), format!("error 1 {want}"), "{text:?}");
    }
}

#[test]
fn an_error_without_a_line_names_only_the_file() {
    let error = parse("go.work", b"x \"").unwrap_err();
    assert_eq!(error.to_string(), "go.work:1:3: unexpected EOF in string");
    assert_eq!(error.filename(), "go.work");
    assert_eq!(error.message(), "unexpected EOF in string");
    let nowhere = ParseError::new("go.work", Position::default(), error.message());
    assert_eq!(nowhere.to_string(), "go.work: unexpected EOF in string");
    let unnamed = ParseError::new("", Position::default(), error.message());
    assert_eq!(unnamed.to_string(), "unexpected EOF in string");
}

/// Texts where Go's rules are easy to get wrong, and what Go 1.27.0
/// makes of each, in the form of [`dump`]: a comment that starts where
/// a token ends belongs to it, a blank line of a block is a comment at
/// no position, a position counts characters and not bytes, a line that
/// spans two lines takes no comment, a block on one line takes the
/// comment its `)` would get otherwise, a node can take two comments, a
/// `(` in the middle of a line is a token, and a printed comment loses
/// the white space at its end.
const ODD: [(&str, &str); 8] = [
    (
        "x//y\n",
        "file go.mod\n\
         line 1:1:0 1:2:1 false \"x\" suffix(1:2:1 true \"//y\")\n\
         span 1:1:0 1:2:1\n\
         format \"x //y\\n\"",
    ),
    (
        "// a\n\n// b\nblock ( // c\n\t// d\n\n\t// e\n\tx // f\n\t// g\n\n\t// h\n) // i\n// j\n\n// k\n",
        "file go.mod\n\
         comments 1:1:0 before(1:1:0 false \"// a\")\n\
         span 1:1:0 1:1:0\n\
         block 4:1:11 \"block\" before(3:1:6 false \"// b\")\n\
         lparen 4:7:17 suffix(4:9:19 true \"// c\")\n\
         line 8:2:38 8:3:39 true \"x\" before(5:2:25 false \"// d\") before(0:0:0 false \"\") before(7:2:32 false \"// e\") suffix(8:4:40 true \"// f\")\n\
         rparen 12:1:58 before(9:2:46 false \"// g\") before(0:0:0 false \"\") before(11:2:53 false \"// h\") suffix(12:3:60 true \"// i\")\n\
         span 4:1:11 12:2:59\n\
         comments 13:1:65 before(13:1:65 false \"// j\")\n\
         span 13:1:65 13:1:65\n\
         comments 15:1:71 before(15:1:71 false \"// k\")\n\
         span 15:1:71 15:1:71\n\
         format \"// a\\n\\n// b\\nblock ( // c\\n\\t// d\\n\\n\\t// e\\n\\tx // f\\n// g\\n\\n// h\\n) // i\\n\\n// j\\n\\n// k\\n\"",
    ),
    (
        "x \u{e9} \u{4e16}\u{754c} \u{3001}\n",
        "file go.mod\n\
         line 1:1:0 1:9:15 false \"x\" \"\u{e9}\" \"\u{4e16}\u{754c}\" \"\u{3001}\"\n\
         span 1:1:0 1:9:15\n\
         format \"x \u{e9} \u{4e16}\u{754c} \u{3001}\\n\"",
    ),
    (
        "x \"a\\\nb\" y // c\nz ( ) // d\n",
        "file go.mod before(2:6:11 true \"// c\")\n\
         line 1:1:0 2:5:10 false \"x\" \"\\\"a\\\\\\nb\\\"\" \"y\"\n\
         span 1:1:0 2:5:10\n\
         block 3:1:16 \"z\" suffix(3:7:22 true \"// d\")\n\
         lparen 3:3:18\n\
         rparen 3:5:20\n\
         span 3:1:16 3:6:21\n\
         format \"// c\\nx \\\"a\\\\\\nb\\\" y\\n\\nz (\\n) // d\\n\"",
    ),
    (
        "a // 1\n\"b\\\nc\" // 2\n",
        "file go.mod\n\
         line 1:1:0 1:2:1 false \"a\" suffix(1:3:2 true \"// 1\") suffix(3:4:14 true \"// 2\")\n\
         span 1:1:0 1:2:1\n\
         line 2:1:7 3:3:13 false \"\\\"b\\\\\\nc\\\"\"\n\
         span 2:1:7 3:3:13\n\
         format \"a // 1\\n// 2\\n\\n\\\"b\\\\\\nc\\\"\\n\"",
    ),
    (
        "x ( ) y // c\n",
        "file go.mod\n\
         line 1:1:0 1:8:7 false \"x\" \"(\" \")\" \"y\" suffix(1:9:8 true \"// c\")\n\
         span 1:1:0 1:8:7\n\
         format \"x () y // c\\n\"",
    ),
    (
        "x ( y // c\n",
        "file go.mod\n\
         line 1:1:0 1:6:5 false \"x\" \"(\" \"y\" suffix(1:7:6 true \"// c\")\n\
         span 1:1:0 1:6:5\n\
         format \"x (y // c\\n\"",
    ),
    (
        "x // a \t\r\n// b\u{a0}\r\n(\n) // c\u{3000}\n",
        "file go.mod\n\
         line 1:1:0 1:2:1 false \"x\" suffix(1:3:2 true \"// a \\t\")\n\
         span 1:1:0 1:2:1\n\
         line 3:1:18 3:2:19 false \"(\" before(2:1:10 false \"// b\\u00a0\")\n\
         span 3:1:18 3:2:19\n\
         line 4:1:20 4:2:21 false \")\" suffix(4:3:22 true \"// c\\u3000\")\n\
         span 4:1:20 4:2:21\n\
         format \"x // a\\n\\n// b\\n(\\n\\n) // c\\n\"",
    ),
];

#[test]
fn the_tree_and_the_printed_file_are_those_of_go() {
    for (text, want) in ODD {
        assert_eq!(dump(text.as_bytes()), want, "{text:?}");
    }
}
