//! Tests against what Go's `expect.Parse` returns.

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use crate::{Arg, Note, parse};

/// The answer for `content` in the notation of the Go program in
/// `tools/gofixtures`: `err`, or `ok` and one tab-separated field per note.
fn answer(name: &str, content: &[u8]) -> String {
    let Ok(notes) = parse(name, content) else {
        return "err".to_owned();
    };
    let mut out = "ok".to_owned();
    for note in &notes {
        out.push('\t');
        describe(&mut out, note);
    }
    out
}

fn describe(out: &mut String, note: &Note) {
    write!(out, "{} {}", note.pos, note.name).unwrap_or_default();
    if let Some(args) = &note.args {
        out.push_str(" (");
        for arg in args {
            out.push(' ');
            out.push_str(&value(arg));
        }
        out.push_str(" )");
    }
    let mut named: Vec<_> = note.named.iter().collect();
    named.sort_by(|a, b| a.name.cmp(&b.name));
    for named in named {
        write!(out, " {}=", named.name).unwrap_or_default();
        out.push_str(&value(&named.value));
    }
}

fn value(arg: &Arg) -> String {
    match arg {
        Arg::Nil => "nil".to_owned(),
        Arg::Bool(flag) => format!("b:{flag}"),
        Arg::Int(number) => format!("i:{number}"),
        Arg::Float(number) => format!("f:{:016x}", number.to_bits()),
        Arg::Str(text) => format!("s:{}", hex(text.as_bytes())),
        Arg::Ident(name) => format!("id:{name}"),
        Arg::Regex(regex) => format!("re:{}", hex(regex.as_str().as_bytes())),
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(out, "{byte:02x}").unwrap_or_default();
    }
    out
}

fn unhex(text: &str) -> Vec<u8> {
    let digits: Vec<u32> = text.chars().filter_map(|ch| ch.to_digit(16)).collect();
    digits
        .chunks(2)
        .filter_map(|pair| u8::try_from(pair.iter().fold(0, |acc, digit| acc * 16 + digit)).ok())
        .collect()
}

/// Whether an answer of Go's holds a string that is not UTF-8, which this
/// crate reports as an error: see "Differences from Go" in `CLAUDE.md`.
fn has_raw_bytes(answer: &str) -> bool {
    answer
        .split([' ', '='])
        .filter_map(|field| field.strip_prefix("s:"))
        .any(|text| String::from_utf8(unhex(text)).is_err())
}

/// A file and Go's answer for it.
struct Case {
    name: &'static str,
    content: &'static [u8],
    want: &'static str,
}

/// Go's answers, recorded with `go run . -` in `tools/gofixtures`. In the
/// notation of the answers a string is in hex: 61 is `a`, 62 is `b`.
const CASES: &[Case] = &[
    Case {
        name: "a.go",
        content: b"package p\n//@foo",
        want: "ok\t12 foo",
    },
    Case {
        name: "a.go",
        content: b"package p\n//@foo()",
        want: "ok\t12 foo ( )",
    },
    Case {
        name: "a.go",
        content: b"package p\nvar x = 1 //@ a(x, \"a\", 3), b(-1, re`b`, k=true, j=nil)",
        want: "ok\t23 a ( id:x s:61 i:3 )\t37 b ( i:-1 re:62 ) j=nil k=b:true",
    },
    Case {
        name: "a.go",
        content: b"package p\n/*@foo(0x10, 010, 0b11, 1_0)*/",
        want: "ok\t12 foo ( i:16 i:8 i:3 i:10 )",
    },
    Case {
        name: "a.go",
        content: b"package p\n// //@foo",
        want: "ok\t15 foo",
    },
    Case {
        name: "a.go",
        content: b"package p\n// @foo",
        want: "ok",
    },
    Case {
        name: "a.go",
        content: b"package p\n//@foo(1.5, -2.5e1)",
        want: "ok\t12 foo ( f:3ff8000000000000 f:c039000000000000 )",
    },
    Case {
        name: "a.go",
        content: b"package p\n//@foo(type, func)",
        want: "ok\t12 foo ( id:type id:func )",
    },
    Case {
        name: "a.go",
        content: b"package p\n//@a\n//@b,\n//@c(\n",
        want: "err",
    },
    Case {
        name: "a.go",
        content: b"package p\n//@a(\n\t1,\n\t2,\n)\n",
        want: "err",
    },
    Case {
        name: "a.go",
        content: b"package p\n/*@a\nb(1)\n\nc*/",
        want: "ok\t12 a\t14 b ( i:1 )\t20 c",
    },
    Case {
        name: "a.go",
        content: b"package p\n//@a(k=1, k=2)",
        want: "err",
    },
    Case {
        name: "a.go",
        content: b"package p\n//@a(k=1, 2)",
        want: "err",
    },
    Case {
        name: "a.go",
        content: b"package p\n//@a(k=\n1)",
        want: "err",
    },
    Case {
        name: "a.go",
        content: b"package p\n//@a('c')",
        want: "err",
    },
    Case {
        name: "a.go",
        content: b"package p\n//@a(re 1)",
        want: "err",
    },
    Case {
        name: "a.go",
        content: b"package p\n//@a(re\"(\")",
        want: "err",
    },
    Case {
        name: "a.go",
        content: b"package p\n//@a(99999999999999999999)",
        want: "err",
    },
    Case {
        name: "a.go",
        content: b"package p\n//@a(-9223372036854775808)",
        want: "ok\t12 a ( i:-9223372036854775808 )",
    },
    Case {
        name: "a.go",
        content: b"//@before\npackage p //@after",
        want: "ok\t2 before\t22 after",
    },
    Case {
        name: "a.go",
        content: b"//@lost\npackage",
        want: "ok",
    },
    Case {
        name: "a.go",
        content: b"//@lost\npackage p; \"",
        want: "ok",
    },
    Case {
        name: "a.go",
        content: b"//@lost\npackage p\nimp\xffrt",
        want: "ok",
    },
    Case {
        name: "a.go",
        content: b"//@a\npackage p }\n//@b",
        want: "ok\t2 a\t19 b",
    },
    Case {
        name: "a.go",
        content: b"//@a\npackage p ) \"\n//@b",
        want: "ok\t2 a\t21 b",
    },
    Case {
        name: "a.go",
        content: b"//@a\npackage p, x\n//@b",
        want: "ok",
    },
    Case {
        name: "a.go",
        content: b"package p; var x = \" //@kept",
        want: "ok",
    },
    Case {
        name: "a.go",
        content: b"package p\r\n//@cr(1)\r\n/*@a\r\nb*/",
        want: "ok\t13 cr ( i:1 )\t23 a\t25 b",
    },
    Case {
        name: "a.s",
        content: b"TEXT \xc2\xb7f(SB) //@asm(1)",
        want: "ok\t15 asm ( i:1 )",
    },
    Case {
        name: "a.txt",
        content: b"//@none",
        want: "ok",
    },
    Case {
        name: "go.mod",
        content: b"module m //@a\n\nrequire (\n\tx.y v1.0.0 //@inside\n) //@b\n",
        want: "ok\t11 a",
    },
    Case {
        name: "go.mod",
        content: b"module m\n\nbogus //@a\n",
        want: "err",
    },
    Case {
        name: "go.work",
        content: b"go 1.18 //@a\n\nuse ./x //@b\n",
        want: "ok\t10 a\t24 b",
    },
];

#[test]
fn notes_are_read_as_go_reads_them() {
    for case in CASES {
        let got = answer(case.name, case.content);
        let content = String::from_utf8_lossy(case.content);
        assert_eq!(got, case.want, "{}: {content:?}", case.name);
    }
}

#[test]
fn a_named_argument_is_found_by_its_name() {
    let notes = parse("a.go", b"package p //@f(1, end=x)").unwrap_or_default();
    let found = notes.first().and_then(|note| note.named_arg("end"));
    assert!(
        matches!(found, Some(Arg::Ident(name)) if name == "x"),
        "{found:?}"
    );
    let missing = notes.first().and_then(|note| note.named_arg("start"));
    assert!(missing.is_none(), "{missing:?}");
}

/// The number of notes Go finds in the vendored marker tests, counted by
/// the fixture program on 2026-12-08.
const VENDORED_NOTES: usize = 4068;

#[test]
fn every_vendored_marker_test_has_the_notes_go_finds() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/gopls/marker/testdata");
    let mut count = 0;
    for path in txtar::files_under(&root).unwrap_or_default() {
        let data = fs::read(&path).unwrap_or_default();
        let archive = txtar::parse(&data);
        // A golden file holds expected output, which nothing reads notes from.
        for file in archive
            .files
            .iter()
            .filter(|file| !file.name.starts_with('@'))
        {
            let notes = parse(&file.name, &file.data);
            assert!(
                notes.is_ok(),
                "{}: {}: {notes:?}",
                path.display(),
                file.name
            );
            count += notes.map_or(0, |notes| notes.len());
        }
    }
    assert_eq!(count, VENDORED_NOTES, "notes in the vendored marker tests");
}

/// Compares with the answers of the Go program in `tools/gofixtures`, when
/// `EXPECT_GO_FIXTURES` names its output. See the crate's `CLAUDE.md`.
#[test]
fn fixtures_from_go_agree() {
    let Ok(path) = env::var("EXPECT_GO_FIXTURES") else {
        return;
    };
    let fixtures = fs::read_to_string(&path).unwrap_or_default();
    let mut checked = 0;
    let mut wrong = Vec::new();
    for line in fixtures.lines() {
        let mut fields = line.splitn(3, '\t');
        let (Some(name), Some(content), Some(want)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        let content = unhex(content);
        // Go's parser crashes on a broken note in a file with no package
        // clause; there is no answer to compare with.
        if want == "panic" {
            continue;
        }
        checked += 1;
        let got = answer(name, &content);
        if got != want && !(got == "err" && has_raw_bytes(want)) && wrong.len() < 40 {
            wrong.push(format!(
                "WRONG\t{name}\t{}\t{got}\tWANT\t{want}",
                hex(&content)
            ));
        }
    }
    assert!(checked > 0, "no fixtures in {path}");
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
