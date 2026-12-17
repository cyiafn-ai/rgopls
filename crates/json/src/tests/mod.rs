//! Tests of parsing and writing together. The inputs come from Go's
//! `encoding/json` tests (`scanner_test.go`, `decode_test.go` and
//! `encode_test.go`), and the expected text and offsets are what Go 1.27
//! gives for them.

mod scan;

use std::borrow::Cow;
use std::fs;
use std::path::Path;

use crate::{MAX_DEPTH, Number, Value, parse, to_string, to_string_pretty};

/// The error text and offset for `input`, which must not parse.
fn failure(input: &[u8]) -> (String, usize) {
    let error = parse(input).unwrap_err();
    (error.to_string(), error.offset)
}

/// An input that must not parse, with Go's error text and offset for it.
struct Failure {
    input: &'static [u8],
    message: &'static str,
    offset: usize,
}

const fn fails(input: &'static [u8], message: &'static str, offset: usize) -> Failure {
    Failure {
        input,
        message,
        offset,
    }
}

const FAILURES: [Failure; 34] = [
    fails(b"", "unexpected end of JSON input", 0),
    fails(b" \n\r\t", "unexpected end of JSON input", 4),
    fails(b"[2, 3", "unexpected end of JSON input", 5),
    fails(
        b"{\"X\": \"foo\", \"Y\"}",
        "invalid character '}' after object key",
        17,
    ),
    fails(
        b"[1, 2, 3+]",
        "invalid character '+' after array element",
        9,
    ),
    fails(
        b"{\"X\":12x}",
        "invalid character 'x' after object key:value pair",
        8,
    ),
    fails(
        b"{\"F3\": -}",
        "invalid character '}' in numeric literal",
        9,
    ),
    fails(
        b"\x01 42",
        "invalid character '\\x01' looking for beginning of value",
        1,
    ),
    fails(
        b" 42 \x01",
        "invalid character '\\x01' after top-level value",
        5,
    ),
    fails(
        b" false \x01",
        "invalid character '\\x01' after top-level value",
        8,
    ),
    fails(
        b" 3.4 \x01",
        "invalid character '\\x01' after top-level value",
        6,
    ),
    fails(
        b" \"string\" \x01",
        "invalid character '\\x01' after top-level value",
        11,
    ),
    fails(
        b"{\"X\": \"foo\" \"Y\": \"bar\"}",
        "invalid character '\"' after object key:value pair",
        13,
    ),
    fails(
        b"[1,2,true,4,5}",
        "invalid character '}' after array element",
        14,
    ),
    fails(
        b"[,",
        "invalid character ',' looking for beginning of value",
        2,
    ),
    fails(b"[true:", "invalid character ':' after array element", 6),
    fails(b"{\"x\"=", "invalid character '=' after object key", 5),
    fails(
        b"nul#",
        "invalid character '#' in literal null (expecting 'l')",
        4,
    ),
    fails(
        b"{\"a\":1,}",
        "invalid character '}' looking for beginning of object key string",
        8,
    ),
    fails(b"01", "invalid character '1' after top-level value", 2),
    fails(b"1.", "unexpected end of JSON input", 0),
    fails(b"1.x", "invalid character 'x' in numeric literal", 3),
    fails(b"1ex", "invalid character 'x' in numeric literal", 3),
    fails(
        b"\"\\u12g4\"",
        "invalid escape sequence `\\u12g4` in string",
        7,
    ),
    fails(b"\"\\x\"", "invalid escape sequence `\\x` in string", 3),
    fails(b"\"a\nb\"", "invalid character '\\n' in string", 3),
    fails(b"\"ab\\", "unexpected end of JSON input", 3),
    fails(b"\"ab\\u12", "unexpected end of JSON input", 3),
    fails(b"\"a\xc3", "unexpected end of JSON input", 2),
    fails(b"[1e", "unexpected end of JSON input", 1),
    fails(
        b"[\xc3\xa9]",
        "invalid character 'é' looking for beginning of value",
        3,
    ),
    fails(
        b"\"\\u1\"]",
        "invalid escape sequence `\\u1\"]` in string",
        6,
    ),
    fails(
        b"[\"\\ \xc3\xa9\"]",
        "invalid escape sequence \"\\\\ \" in string",
        4,
    ),
    fails(
        b"\xff",
        "invalid character '\\xff' looking for beginning of value",
        1,
    ),
];

#[test]
fn syntax_errors_match_go() {
    for case in FAILURES {
        let shown = String::from_utf8_lossy(case.input);
        let want = (case.message.to_owned(), case.offset);
        assert_eq!(failure(case.input), want, "input {shown:?}");
    }
}

#[test]
fn validity_matches_go() {
    let cases = [
        ("foo", false),
        ("}{", false),
        ("{]", false),
        ("{}", true),
        ("{\"foo\":\"bar\"}", true),
        ("{\"foo\":\"bar\",\"bar\":{\"baz\":[\"qux\"]}}", true),
    ];
    for (input, valid) in cases {
        assert_eq!(parse(input.as_bytes()).is_ok(), valid, "input {input}");
    }
}

/// A string literal and the value it decodes to.
struct Decoding(&'static [u8], &'static str);

#[test]
fn strings_decode_as_go_decodes_them() {
    let cases: [Decoding; 11] = [
        Decoding(b"\"a\\u1234\"", "a\u{1234}"),
        Decoding(b"\"\\\"\\\\\\/\\b\\f\\n\\r\\t\"", "\"\\/\u{8}\u{c}\n\r\t"),
        Decoding(b"\"hello\\ud800world\"", "hello\u{fffd}world"),
        Decoding(
            b"\"hello\\ud800\\ud800world\"",
            "hello\u{fffd}\u{fffd}world",
        ),
        Decoding(b"\"hello\\ud800\\udc00world\"", "hello\u{10000}world"),
        Decoding(b"\"hello\\udc00world\"", "hello\u{fffd}world"),
        Decoding(b"\"hello\xffworld\"", "hello\u{fffd}world"),
        Decoding(b"\"hello\xc2\xc2world\"", "hello\u{fffd}\u{fffd}world"),
        Decoding(b"\"hello\xc2\xffworld\"", "hello\u{fffd}\u{fffd}world"),
        Decoding(b"\"a\\n\xffb\"", "a\n\u{fffd}b"),
        Decoding(b"\"\xe2\x82\"", "\u{fffd}\u{fffd}"),
    ];
    for Decoding(input, want) in cases {
        let shown = String::from_utf8_lossy(input);
        assert_eq!(
            parse(input).unwrap().as_str(),
            Some(want),
            "input {shown:?}"
        );
    }
}

#[test]
fn strings_borrow_unless_they_have_escapes() {
    let borrows = |input: &[u8]| matches!(parse(input), Ok(Value::String(Cow::Borrowed(_))));
    assert!(borrows(b"\"plain text\""), "no escapes");
    assert!(!borrows(b"\"one\\nescape\""), "an escape");
    let object = parse(b"{\"key\": 1}").unwrap();
    assert_eq!(object.get("key").and_then(Value::as_i64), Some(1), "member");
}

#[test]
fn numbers_keep_integers_exact() {
    let number = |input: &str| parse(input.as_bytes()).unwrap().as_number().unwrap();
    assert_eq!(number("0"), Number::Int(0), "zero");
    assert_eq!(number("-12"), Number::Int(-12), "negative");
    assert_eq!(
        number("9223372036854775807"),
        Number::Int(i64::MAX),
        "largest"
    );
    assert_eq!(number("1e2"), Number::Float(100.0), "exponent");
    assert_eq!(number("1.5"), Number::Float(1.5), "fraction");
    assert_eq!(
        number("12345678901234567890"),
        Number::Float(1.234_567_890_123_456_8e19),
        "overflow"
    );
    let negative_zero = number("-0").as_f64();
    assert!(
        negative_zero == 0.0 && negative_zero.is_sign_negative(),
        "negative zero"
    );
}

#[test]
fn nesting_is_limited() {
    let nested = |depth: usize| [b"[".repeat(depth), b"]".repeat(depth)].concat();
    assert!(parse(&nested(MAX_DEPTH)).is_ok(), "at the limit");
    let (message, offset) = failure(&nested(MAX_DEPTH + 1));
    assert_eq!(
        (message.as_str(), offset),
        ("exceeded max depth", MAX_DEPTH + 1),
        "beyond it"
    );
    let unclosed = b"[{\"a\":".repeat(400);
    assert_eq!(
        failure(&unclosed).0,
        "unexpected end of JSON input",
        "deep and unclosed"
    );
}

#[test]
fn duplicate_keys_keep_the_last_value() {
    let object = parse(b"{\"a\":1,\"b\":2,\"a\":3}").unwrap();
    assert_eq!(
        object.get("a").and_then(Value::as_i64),
        Some(3),
        "last wins"
    );
    assert_eq!(
        object.as_object().map(crate::Object::len),
        Some(3),
        "all members kept"
    );
}

#[test]
fn strings_are_escaped_as_go_escapes_them() {
    let cases = [
        ("\u{0}", "\"\\u0000\""),
        ("\u{7}", "\"\\u0007\""),
        ("\u{8}", "\"\\b\""),
        ("\t", "\"\\t\""),
        ("\n", "\"\\n\""),
        ("\u{b}", "\"\\u000b\""),
        ("\u{c}", "\"\\f\""),
        ("\r", "\"\\r\""),
        ("\u{1f}", "\"\\u001f\""),
        ("\u{7f}", "\"\u{7f}\""),
        ("a\"b\\c", "\"a\\\"b\\\\c\""),
        (
            "<a href=\"x\">&</a>",
            "\"\\u003ca href=\\\"x\\\"\\u003e\\u0026\\u003c/a\\u003e\"",
        ),
        ("x\u{2028}y\u{2029}z", "\"x\\u2028y\\u2029z\""),
        ("é\u{2027}日本\u{1f600}", "\"é\u{2027}日本\u{1f600}\""),
        ("", "\"\""),
    ];
    for (text, want) in cases {
        assert_eq!(to_string(&Value::from(text)), want, "text {text:?}");
    }
}

#[test]
fn numbers_are_written_as_go_writes_them() {
    let floats = [
        (0.0, "0"),
        (-0.0, "-0"),
        (1.5, "1.5"),
        (100.0, "100"),
        (1e-6, "0.000001"),
        (1e-7, "1e-7"),
        (1.5e-7, "1.5e-7"),
        (-2.5e-9, "-2.5e-9"),
        (1e20, "100000000000000000000"),
        (1e21, "1e+21"),
        (1.234e25, "1.234e+25"),
        (f64::NAN, "null"),
        (f64::INFINITY, "null"),
    ];
    for (float, want) in floats {
        assert_eq!(to_string(&Value::from(float)), want, "float {float}");
    }
    let ints = [
        (0, "0"),
        (-1, "-1"),
        (i64::MAX, "9223372036854775807"),
        (i64::MIN, "-9223372036854775808"),
    ];
    for (int, want) in ints {
        assert_eq!(to_string(&Value::from(int)), want, "integer {int}");
    }
}

#[test]
fn compact_and_indented_layouts_match_go() {
    let input = b" { \"a\" : 1 , \"b\" : [ 1 , true , null ] , \"c\" : { } , \"d\" : [ ] , \"e\" : { \"f\" : \"g\" } } ";
    let value = parse(input).unwrap();
    assert_eq!(
        to_string(&value),
        "{\"a\":1,\"b\":[1,true,null],\"c\":{},\"d\":[],\"e\":{\"f\":\"g\"}}",
        "compact"
    );
    let indented = "{\n\t\"a\": 1,\n\t\"b\": [\n\t\t1,\n\t\ttrue,\n\t\tnull\n\t],\n\t\"c\": {},\n\t\"d\": [],\n\t\"e\": {\n\t\t\"f\": \"g\"\n\t}\n}";
    assert_eq!(to_string_pretty(&value, "\t"), indented, "indented");
    assert_eq!(
        to_string_pretty(&Value::from(3), "  "),
        "3",
        "indented scalar"
    );
}

#[test]
fn every_json_file_of_the_marker_tests_round_trips() {
    let root = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../third_party/gopls/marker/testdata"
    );
    let paths = txtar::files_under(Path::new(root)).unwrap();
    let mut checked = 0;
    for path in paths {
        let data = fs::read(&path).unwrap();
        let archive = txtar::parse(&data);
        let json_files = archive
            .files
            .iter()
            .filter(|file| file.name.ends_with(".json"));
        for file in json_files {
            let Ok(value) = parse(&file.data) else {
                continue;
            };
            let compact = to_string(&value);
            let same = parse(compact.as_bytes()).is_ok_and(|again| again == value);
            assert!(
                same,
                "{} in {} changed in a round trip",
                file.name,
                path.display()
            );
            let owned = value.clone().into_owned();
            assert!(owned == value, "{} changed when made owned", file.name);
            checked += 1;
        }
    }
    assert!(checked >= 97, "only {checked} JSON files were checked");
}

/// One line of a fixture file written by `tools/gofixtures`: an input and
/// what Go's `encoding/json` made of it.
struct Fixture<'line> {
    input: Vec<u8>,
    verdict: &'line str,
    offset: usize,
    /// The error text, or the compact and the indented output.
    outputs: Vec<Vec<u8>>,
}

fn unhex(text: &str) -> Vec<u8> {
    let digit = |pair: &[u8]| u8::from_str_radix(str::from_utf8(pair).unwrap(), 16).unwrap();
    text.as_bytes().chunks(2).map(digit).collect()
}

fn fixture(line: &str) -> Fixture<'_> {
    let fields: Vec<&str> = line.split('\t').collect();
    Fixture {
        input: unhex(fields[0]),
        verdict: fields[1],
        offset: fields[2].parse().unwrap(),
        outputs: fields[3..].iter().map(|field| unhex(field)).collect(),
    }
}

/// `value` as Go holds it after decoding into `any`: every number a float
/// and every object a map, which has one value per key and is written sorted.
fn as_go_any(value: &Value<'_>) -> Value<'static> {
    match value {
        Value::Number(number) => Value::from(number.as_f64()),
        Value::Array(elements) => Value::Array(elements.iter().map(as_go_any).collect()),
        Value::Object(object) => {
            let mut map = crate::Object::new();
            for (key, member) in object.iter() {
                map.insert(key.to_owned(), as_go_any(member));
            }
            map.sort_keys();
            Value::Object(map)
        }
        Value::Null | Value::Bool(_) | Value::String(_) => value.clone().into_owned(),
    }
}

fn agrees_with_go(fixture: &Fixture<'_>) -> bool {
    if !crate::scan::agrees_with_parse(&fixture.input) {
        return false;
    }
    match (fixture.verdict, parse(&fixture.input)) {
        ("E", Err(error)) => {
            error.offset == fixture.offset && error.to_string().as_bytes() == fixture.outputs[0]
        }
        ("V", Ok(value)) => {
            let value = as_go_any(&value);
            to_string(&value).as_bytes() == fixture.outputs[0]
                && to_string_pretty(&value, "\t").as_bytes() == fixture.outputs[1]
        }
        // Go rejects a number too large for a float; this parser reads it as
        // infinity.
        ("O", _) => true,
        _ => false,
    }
}

/// Compares this crate with Go on a fixture file, when `JSON_GO_FIXTURES`
/// names one. `crates/json/CLAUDE.md` says how to make the file.
#[test]
fn parsing_and_writing_agree_with_go_on_fixtures() {
    let Ok(path) = std::env::var("JSON_GO_FIXTURES") else {
        return;
    };
    let text = fs::read_to_string(path).unwrap();
    let disagreements: Vec<String> = text
        .lines()
        .map(fixture)
        .filter(|fixture| !agrees_with_go(fixture))
        .map(|fixture| String::from_utf8_lossy(&fixture.input).into_owned())
        .collect();
    let first = disagreements.first();
    assert!(
        first.is_none(),
        "{} inputs differ from Go, first {first:?}",
        disagreements.len()
    );
}

#[test]
fn raw_messages_are_compacted_as_go_compacts_them() {
    let cases = [
        (" { \"a\" : [ 1 , 2 ] }\n", "{\"a\":[1,2]}"),
        ("\"a b\\\" c \\\\\" ", "\"a b\\\" c \\\\\""),
        ("\"\\u0041 <&>\"", "\"\\u0041 \\u003c\\u0026\\u003e\""),
        ("\"x\u{2028}y\u{2029}\"", "\"x\\u2028y\\u2029\""),
        ("[ \"é\" , null ]", "[\"é\",null]"),
    ];
    for (raw, want) in cases {
        let mut out = String::new();
        crate::write_compact(&mut out, raw.as_bytes());
        assert_eq!(out, want, "{raw:?}");
    }
}
