//! The tests of upstream's `parser_test.go` that do not need a file
//! system or identifier resolution.

use super::super::{Mode, Parsed, parse_expr, parse_file};
use super::{preorder, strings_of};
use crate::ast::{
    BasicLit, Comment, CommentGroup, Decl, Expr, Field, FuncDecl, GenDecl, Id, Node, RangeStmt,
    SelectorExpr, Stmt, TypeSpec, ValueSpec,
};
use crate::scanner::line_column;

/// The text of the comments of `group`, one after the other. Without a
/// group it is empty.
fn comment_text(src: &[u8], parsed: &Parsed, group: Option<Id<CommentGroup>>) -> String {
    let comments = group.map(|group| parsed.tree.get(group).list);
    let comments = parsed.tree.list(comments.unwrap_or_default());
    let text = |comment: &Comment| String::from_utf8(comment.text(src).into_owned()).unwrap();
    comments.iter().map(text).collect()
}

/// Whether `src` parses as an expression without an error.
fn is_expr(src: &str) -> bool {
    parse_expr(src.as_bytes(), Mode::NONE).errors.is_empty()
}

#[test]
fn parse_expr_reads_expressions_and_types_and_nothing_after_them() {
    let sum = parse_expr(b"a + b", Mode::NONE);
    assert_eq!(sum.errors, []);
    assert!(matches!(sum.expr.unwrap().kind(), Expr::Binary(_)));
    let ty = parse_expr(b"struct{x *int}", Mode::NONE);
    assert_eq!(ty.errors, []);
    assert!(matches!(ty.expr.unwrap().kind(), Expr::StructType(_)));
    // An invalid expression still gives a partial result.
    let invalid = parse_expr(b"a + *", Mode::NONE);
    assert_ne!(invalid.errors, []);
    assert!(matches!(invalid.expr.unwrap().kind(), Expr::Binary(_)));
}

#[test]
fn parse_expr_reads_nothing_after_the_expression() {
    // A semicolon is only permitted if the scanner inserted it.
    assert!(is_expr("a + b\n"));
    assert!(!is_expr("a + b;"));
    assert!(!is_expr("a[i] := x"));
    for follower in "!)]};,".chars() {
        assert!(!is_expr(&format!("a + b{follower}dh3*#D)#_")), "{follower}");
    }
    // Whatever the source is, there is an answer.
    for src in strings_of("short_test.go", "valids") {
        let parsed = parse_expr(&src, Mode::NONE);
        assert!(parsed.expr.is_some(), "{}", String::from_utf8_lossy(&src));
    }
}

const COMMENT_GROUPS: &str = r#"
package p /* 1a */ /* 1b */      /* 1c */ // 1d
/* 2a
*/
// 2b
const pi = 3.1415
/* 3a */ // 3b
/* 3c */ const e = 2.7182

// Example from go.dev/issue/3139
func ExampleCount() {
	fmt.Println(strings.Count("cheese", "e"))
	fmt.Println(strings.Count("five", "")) // before & after each rune
	// Output:
	// 3
	// 5
}
"#;

const EXPECTED_GROUPS: [&[&str]; 6] = [
    &["/* 1a */", "/* 1b */", "/* 1c */", "// 1d"],
    &["/* 2a\n*/", "// 2b"],
    &["/* 3a */", "// 3b", "/* 3c */"],
    &["// Example from go.dev/issue/3139"],
    &["// before & after each rune"],
    &["// Output:", "// 3", "// 5"],
];

#[test]
fn comments_are_grouped_by_the_lines_they_are_on() {
    let src = COMMENT_GROUPS.as_bytes();
    let parsed = parse_file(src, Mode::PARSE_COMMENTS);
    assert_eq!(parsed.errors, []);
    let groups = parsed.tree.all::<CommentGroup>();
    let got: Vec<Vec<String>> = (groups.iter())
        .map(|group| parsed.tree.list(group.list))
        .map(|list| {
            list.iter()
                .map(|comment| String::from_utf8(comment.text(src).into_owned()).unwrap())
                .collect()
        })
        .collect();
    assert_eq!(got, EXPECTED_GROUPS);
}

const FIELD_COMMENTS: &str = "
package p
type T struct {
	/* F1 lead comment */
	//
	F1 int  /* F1 */ // line comment
	// F2 lead
	// comment
	F2 int  // F2 line comment
	// f3 lead comment
	f3 int  // f3 line comment

	f4 int   /* not a line comment */ ;
        f5 int ; // f5 line comment
	f6 int ; /* f6 line comment */
	f7 int ; /*f7a*/ /*f7b*/ //f7c
}
";

/// Each field of [`FIELD_COMMENTS`] with its lead and its line comment.
const EXPECTED_FIELD_COMMENTS: [[&str; 3]; 7] = [
    ["F1", "/* F1 lead comment *///", "/* F1 */// line comment"],
    ["F2", "// F2 lead// comment", "// F2 line comment"],
    ["f3", "// f3 lead comment", "// f3 line comment"],
    ["f4", "", ""],
    ["f5", "", "// f5 line comment"],
    ["f6", "", "/* f6 line comment */"],
    ["f7", "", "/*f7a*//*f7b*///f7c"],
];

#[test]
fn fields_get_their_lead_and_line_comments() {
    let src = FIELD_COMMENTS.as_bytes();
    let parsed = parse_file(src, Mode::PARSE_COMMENTS);
    assert_eq!(parsed.errors, []);
    let tree = &parsed.tree;
    let fields = tree.all::<Field>();
    for ([name, lead, line], field) in EXPECTED_FIELD_COMMENTS.iter().zip(fields) {
        let &[ident] = tree.list(field.names) else {
            panic!("{name} is not the only name of its field");
        };
        assert_eq!(tree.get(ident).name(src), name.as_bytes());
        assert_eq!(
            comment_text(src, &parsed, field.doc),
            *lead,
            "lead of {name}"
        );
        assert_eq!(
            comment_text(src, &parsed, field.comment),
            *line,
            "line of {name}"
        );
    }
    assert_eq!(fields.len(), EXPECTED_FIELD_COMMENTS.len());
}

/// Sources with empty statements, from go.dev/issue/9979.
const EMPTY_STATEMENTS: [&str; 10] = [
    "package p; func f() {;}",
    "package p; func f() {L:}",
    "package p; func f() {L:;}",
    "package p; func f() {L:\n}",
    "package p; func f() {L:\n;}",
    "package p; func f() { ; }",
    "package p; func f() { L: }",
    "package p; func f() { L: ; }",
    "package p; func f() { L: \n}",
    "package p; func f() { L: \n; }",
];

#[test]
fn empty_statements_are_inside_the_block_that_holds_them() {
    for src in EMPTY_STATEMENTS {
        let parsed = parse_file(src.as_bytes(), Mode::NONE);
        assert_eq!(parsed.errors, [], "{src}");
        let tree = &parsed.tree;
        let (mut inside_from, mut inside_to) = (0, 0);
        let mut empty = 0;
        for node in preorder(tree) {
            let (pos, end) = (tree.pos(node).offset(), tree.end(node).offset());
            let Node::Stmt(stmt) = node else { continue };
            if matches!(stmt.kind(), Stmt::Block(_)) {
                // Without the braces.
                (inside_from, inside_to) = (pos + 1, end - 1);
            } else if matches!(stmt.kind(), Stmt::Labeled(_)) {
                // Without the label and its colon.
                (inside_from, inside_to) = (pos + 2, end);
            } else if let Stmt::Empty(id) = stmt.kind() {
                assert!(
                    inside_from <= pos && end <= inside_to,
                    "{src}: {pos}..{end}"
                );
                let written = src.as_bytes()[pos] == b';';
                assert_eq!(written, !tree.get(id).implicit, "{src}: semicolon at {pos}");
                empty += 1;
            }
        }
        assert_eq!(empty, 1, "{src}");
    }
}

#[test]
fn the_file_spans_the_whole_source() {
    let src = b"// Copyright\n\n//+build tag\n\n// Package p doc comment.\npackage p\n\nvar lastDecl int\n\n/* end of file */\n";
    let parsed = parse_file(src, Mode::NONE);
    assert_eq!(parsed.errors, []);
    let file = parsed.tree.file();
    assert_eq!(file.start.offset(), 0);
    // The end is the newline that ends the last line.
    let end = line_column(&parsed.lines, u32::try_from(file.end.offset()).unwrap());
    assert_eq!((end.line + 1, end.column + 1), (10, 19));
    assert_eq!(file.end.offset(), src.len());
}

/// Sources without a declaration that parses.
const BARE_FILES: [&str; 4] = ["", "package ", "package p", "type T int"];

/// For each of [`BARE_FILES`], the position, the start and the end of
/// its file as Go's `token.Pos` values: one more than the offset, and
/// zero for none.
const BARE_FILE_EXTENTS: [[usize; 3]; 4] = [[0, 1, 1], [0, 1, 9], [1, 1, 10], [0, 1, 11]];

#[test]
fn a_file_without_declarations_has_a_start_and_an_end() {
    for (src, want) in BARE_FILES.into_iter().zip(BARE_FILE_EXTENTS) {
        let parsed = parse_file(src.as_bytes(), Mode::NONE);
        let file = parsed.tree.file();
        let raw = |pos: crate::ast::Pos| if pos.is_valid() { pos.offset() + 1 } else { 0 };
        let got = [
            raw(parsed.tree.pos(Node::File)),
            raw(file.start),
            raw(file.end),
        ];
        assert_eq!(got, want, "{src:?}");
    }
}

#[test]
fn an_incomplete_selection_is_a_selector_with_a_blank_name() {
    for src in [
        "package p; var _ = fmt.",
        "package p; var _ = fmt.\ntype X int",
    ] {
        let parsed = parse_file(src.as_bytes(), Mode::NONE);
        let messages: Vec<&str> = parsed
            .errors
            .iter()
            .map(|error| error.message.as_str())
            .collect();
        assert!(
            messages
                .iter()
                .any(|message| message.contains("expected selector or type assertion")),
            "{messages:?}"
        );
        let tree = &parsed.tree;
        let &[selector] = tree.all::<SelectorExpr>() else {
            panic!("{src}: not one selector");
        };
        let Expr::Ident(x) = selector.x.kind() else {
            panic!("{src}: the operand is no name");
        };
        let names = [x, selector.sel].map(|ident| tree.get(ident).name(src.as_bytes()));
        assert_eq!(names, [&b"fmt"[..], b"_"], "{src}");
    }
}

#[test]
fn the_comment_on_the_last_line_belongs_to_its_spec() {
    let src = b"package main\ntype x int // comment\n";
    let parsed = parse_file(src, Mode::PARSE_COMMENTS);
    assert_eq!(parsed.errors, []);
    let &[spec] = parsed.tree.all::<TypeSpec>() else {
        panic!("not one type");
    };
    assert_eq!(comment_text(src, &parsed, spec.comment), "// comment");
}

#[test]
fn a_range_statement_knows_where_its_keyword_is() {
    for vars in ["", "i = ", "i := ", "k, v = ", "k, v := "] {
        let src = format!("package p; func _() {{ for {vars}range x {{}} }}");
        let parsed = parse_file(src.as_bytes(), Mode::NONE);
        assert_eq!(parsed.errors, [], "{src}");
        let &[range] = parsed.tree.all::<RangeStmt>() else {
            panic!("{src}: not one range statement");
        };
        assert_eq!(Some(range.range_pos.offset()), src.find("range"), "{src}");
    }
}

#[test]
fn a_line_number_that_overflows_is_an_error_and_no_endless_loop() {
    for directive in [
        ":9223372036854775806",
        ":1:9223372036854775806",
        "file:9223372036854775806",
    ] {
        let src = format!("package p\n//line {directive}\n\n//");
        let parsed = parse_file(src.as_bytes(), Mode::PARSE_COMMENTS);
        assert!(!parsed.errors.is_empty(), "{src}");
    }
}

#[test]
fn a_declaration_that_is_cut_off_ends_past_the_source() {
    // go.dev/issue/57490: the end of the function is one past the end
    // of the source, where its closing brace would be.
    let src = b"package p; func f() { var x struct";
    let parsed = parse_file(src, Mode::NONE);
    assert_ne!(parsed.errors, []);
    let tree = &parsed.tree;
    let &[decl] = tree.list(tree.file().decls) else {
        panic!("not one declaration");
    };
    assert!(matches!(decl.kind(), Decl::Func(_)));
    assert_eq!(tree.end(decl).offset(), src.len() + 1);
}

#[test]
fn a_type_parameter_bound_keeps_its_parentheses() {
    let parsed = parse_file(b"package p; type X[A (B),] struct{}", Mode::PARSE_COMMENTS);
    assert_eq!(parsed.errors, []);
    let &[param] = parsed.tree.all::<Field>() else {
        panic!("not one type parameter");
    };
    assert!(matches!(param.ty.kind(), Expr::Paren(_)));
}

#[test]
fn a_line_directive_is_a_comment_of_its_group() {
    let src = b"package main\nfunc test() {\n//line a:15:1\n\t//\n}\n";
    let parsed = parse_file(src, Mode::PARSE_COMMENTS);
    assert_eq!(parsed.errors, []);
    let &[group] = parsed.tree.all::<CommentGroup>() else {
        panic!("not one comment group");
    };
    let comments = parsed.tree.list(group.list);
    let at: Vec<usize> = (comments.iter())
        .map(|comment| comment.slash.offset() + 1)
        .collect();
    let texts: Vec<_> = comments.iter().map(|comment| comment.text(src)).collect();
    assert_eq!(at, [28, 43]);
    assert_eq!(texts, [&b"//line a:15:1"[..], b"//"]);
}

#[test]
fn a_line_comment_is_kept_when_another_comment_follows_it() {
    let src = b"package test\n\nvar _ int; /* line comment */\n// Doc comment\nfunc _() {}\n\nvar _ int; /* line comment */\n// Some comment\n\nfunc _() {}\n";
    let parsed = parse_file(src, Mode::PARSE_COMMENTS);
    let tree = &parsed.tree;
    let specs = tree.all::<ValueSpec>();
    let funcs = tree.all::<FuncDecl>();
    let line_comments: Vec<String> = specs
        .iter()
        .map(|spec| comment_text(src, &parsed, spec.comment))
        .collect();
    let docs: Vec<String> = funcs
        .iter()
        .map(|func| comment_text(src, &parsed, func.doc))
        .collect();
    assert_eq!(line_comments, ["/* line comment */", "/* line comment */"]);
    assert_eq!(docs, ["// Doc comment", ""]);
    assert_eq!(tree.all::<GenDecl>().len(), 2);
}

#[test]
fn a_literal_ends_where_its_source_text_ends() {
    // A raw string with a carriage return: its value loses the
    // carriage return and its extent does not.
    let lit = "`abc\r\n`";
    let src = format!(
        "package p\n\nimport {lit} ;\n\ntype _ struct{{ x int {lit} }}\n\nconst _ = {lit} ;\n"
    );
    let parsed = parse_file(src.as_bytes(), Mode::PARSE_COMMENTS);
    let literals = parsed.tree.all::<BasicLit>();
    assert_eq!(literals.len(), 3);
    for literal in literals {
        assert_eq!(literal.value(src.as_bytes()).as_ref(), b"`abc\n`");
        let extent = literal.pos.offset()..literal.end.offset();
        assert_eq!(src.as_bytes().get(extent), Some(lit.as_bytes()));
    }
}
