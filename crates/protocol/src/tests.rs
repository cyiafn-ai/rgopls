//! Tests against what gopls's `protocol` package answers. Each case is a
//! line of the Go program in `tools/gofixtures`: a kind, the input fields
//! and Go's answer, separated by tabs, with texts in hex.

use std::env;
use std::fs;

use crate::{
    Edit, Mapper, Position, Range, TextEdit, apply, apply_text_edits, base, cleaned, dir_path,
    parse_document_uri, path_of, uri_from_path,
};

/// The bytes of a hexadecimal field, or nothing for a field that is not
/// one.
fn unhex(text: &str) -> Vec<u8> {
    hexcode::decode(text).unwrap_or_default()
}

/// The numbers of a field such as `3 14`.
fn numbers(field: &str) -> Vec<usize> {
    field
        .split(' ')
        .filter_map(|number| number.parse().ok())
        .collect()
}

fn position(numbers: &[usize]) -> Position {
    let at = |index: usize| {
        let number = numbers.get(index).copied().unwrap_or_default();
        u32::try_from(number).unwrap_or(u32::MAX)
    };
    Position {
        line: at(0),
        character: at(1),
    }
}

fn range(numbers: &[usize]) -> Range {
    Range {
        start: position(numbers),
        end: position(numbers.get(2..).unwrap_or_default()),
    }
}

/// An answer in the notation of the Go program.
fn answer<T, E: ToString>(result: Result<T, E>, show: impl FnOnce(T) -> String) -> String {
    match result {
        Ok(value) => show(value),
        Err(error) => format!("E {}", error.to_string()),
    }
}

/// This crate's answer for the question on a fixture line.
fn solve(kind: &str, fields: &[&str]) -> String {
    let field = |index: usize| fields.get(index).copied().unwrap_or_default();
    let text = unhex(field(0));
    let mapper = Mapper::new(&text);
    let input = numbers(field(1));
    let first = input.first().copied().unwrap_or_default();
    let second = input.get(1).copied().unwrap_or_default();
    match kind {
        "O" => answer(mapper.offset_position(first), |at| {
            format!("{} {}", at.line, at.character)
        }),
        "L" => {
            let (line, column) = mapper.offset_line_col8(first);
            format!("{line} {column}")
        }
        "P" => answer(mapper.position_offset(position(&input)), |offset| {
            offset.to_string()
        }),
        "R" => answer(mapper.offset_range(first, second), |found| {
            let Range { start, end } = found;
            format!(
                "{} {} {} {}",
                start.line, start.character, end.line, end.character
            )
        }),
        "Q" => answer(mapper.range_offsets(range(&input)), |(start, end)| {
            format!("{start} {end}")
        }),
        "A" => edited(&mapper, field(1)),
        "D" => offset_edited(&text, field(1)),
        "U" => hexcode::encode(uri_from_path(&String::from_utf8_lossy(&text)).as_bytes()),
        "F" => path_of(&String::from_utf8_lossy(&text)).map_or_else(
            |_| "E".to_owned(),
            |path| format!("= {}", hexcode::encode(path.as_bytes())),
        ),
        "S" => answer(parse_document_uri(&String::from_utf8_lossy(&text)), |uri| {
            shown(uri.as_bytes())
        }),
        "C" => answer(cleaned(&String::from_utf8_lossy(&text)), |uri| {
            shown(uri.as_bytes())
        }),
        "I" => answer(dir_path(&String::from_utf8_lossy(&text)), |dir| {
            shown(dir.as_bytes())
        }),
        "B" => shown(base(&String::from_utf8_lossy(&text)).as_bytes()),
        _ => format!("unknown kind {kind}"),
    }
}

/// One edit of a list: its numbers and its new text.
struct Listed {
    numbers: Vec<usize>,
    text: String,
}

/// The edits of a list written `numbers hex`, separated by commas.
fn listed(list: &str) -> Vec<Listed> {
    list.split(',')
        .filter(|edit| !edit.is_empty())
        .map(|edit| {
            let text = edit.rsplit(' ').next().unwrap_or_default();
            Listed {
                numbers: numbers(edit),
                text: String::from_utf8_lossy(&unhex(text)).into_owned(),
            }
        })
        .collect()
}

/// An edited text in the notation of the Go program.
fn shown(text: &[u8]) -> String {
    format!("= {}", hexcode::encode(text))
}

/// The answer for a list of text edits written `line char line char hex`.
fn edited(mapper: &Mapper<'_>, list: &str) -> String {
    let listed = listed(list);
    let edits: Vec<TextEdit<'_>> = listed
        .iter()
        .map(|edit| TextEdit {
            range: range(&edit.numbers),
            new_text: &edit.text,
        })
        .collect();
    answer(apply_text_edits(mapper, &edits), |text| shown(&text))
}

/// The answer for a list of edits written `start end hex`.
fn offset_edited(text: &[u8], list: &str) -> String {
    let listed = listed(list);
    let edits: Vec<Edit<'_>> = listed
        .iter()
        .map(|edit| Edit {
            start: edit.numbers.first().copied().unwrap_or_default(),
            end: edit.numbers.get(1).copied().unwrap_or_default(),
            new: &edit.text,
        })
        .collect();
    answer(apply(text, &edits), |text| shown(&text))
}

/// Checks one fixture line.
fn check(line: &str) -> Result<(), String> {
    let fields: Vec<&str> = line.split('\t').collect();
    let Some((kind, rest)) = fields.split_first() else {
        return Ok(());
    };
    let Some((want, input)) = rest.split_last() else {
        return Ok(());
    };
    let got = solve(kind, input);
    // Go returns a path that is not UTF-8 as it is. Here it is an error:
    // see "Differences from Go" in `CLAUDE.md`.
    let raw_path = want
        .strip_prefix("= ")
        .is_some_and(|path| String::from_utf8(unhex(path)).is_err());
    if got == *want || *kind == "F" && got == "E" && raw_path {
        Ok(())
    } else {
        Err(format!("{line}\n got {got}"))
    }
}

/// Answers of Go's, picked from the output of the Go program so that every
/// kind of question and every error is here.
const CASES: &str = include_str!("cases.tsv");

#[test]
fn answers_are_gopls_answers() {
    for line in CASES.lines() {
        assert_eq!(check(line), Ok(()), "a recorded answer of Go's");
    }
}

/// A path that is not absolute is taken from the working directory, and
/// two bytes are too few for a drive letter, a colon and a path.
#[test]
fn relative_paths_start_at_the_working_directory() {
    let here = env::current_dir().unwrap_or_default();
    let here = here.display();
    for path in ["x.go", "C:"] {
        let want = format!("file://{here}/{path}");
        assert_eq!(uri_from_path(path), want, "{path}");
    }
    assert_eq!(
        uri_from_path("sub/../x.go"),
        format!("file://{here}/x.go"),
        "cleaned"
    );
}

/// Compares with the answers of the Go program in `tools/gofixtures`, when
/// `PROTOCOL_GO_FIXTURES` names its output. See the crate's `CLAUDE.md`.
#[test]
fn fixtures_from_go_agree() {
    let Ok(path) = env::var("PROTOCOL_GO_FIXTURES") else {
        return;
    };
    let fixtures = fs::read_to_string(&path).unwrap_or_default();
    let wrong: Vec<String> = fixtures
        .lines()
        .filter_map(|line| check(line).err())
        .take(20)
        .collect();
    assert!(fixtures.lines().count() > 0, "no fixtures in {path}");
    assert!(wrong.is_empty(), "{}", wrong.join("\n\n"));
}
