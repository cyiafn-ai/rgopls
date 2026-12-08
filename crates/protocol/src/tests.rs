//! Tests against what gopls's `protocol` package answers. Each case is a
//! line of the Go program in `tools/gofixtures`: a kind, the input fields
//! and Go's answer, separated by tabs, with texts in hex.

use std::env;
use std::fs;

use crate::{
    Edit, Mapper, Position, Range, TextEdit, apply, apply_text_edits, path_of, uri_from_path,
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
const CASES: &[&str] = &[
    "A\t09090a20092061e4b80a090a0d610d0a20f09f9880\t0 1 1 2 ,3 3 3 3 ,2 1 0 2 \tE start (offset 11) > end (offset 2)",
    "A\t090d0affe4b896620a610a0af09f9880\t3 0 1 0 0d0a3f,2 1 1 4 ,1 3 0 4 \tE start (offset 11) > end (offset 3)",
    "A\t090d0d0a0a0a20e4b896e4b896f09f9880\t0 0 0 0 09\t= 09090d0d0a0a0a20e4b896e4b896f09f9880",
    "A\t0a090a0ae4b89620f09f988020e4b8096209e4b8960dff0a0961\t2 4 0 3 ,0 4 0 4 0a\tE column is beyond end of line",
    "A\t0a090ae4b896\t2 1 0 1 ,1 4 2 2 \tE column is beyond end of line",
    "A\t0a20c3a90a61610af09f98806262ff62f09f988020200d0aff\t1 2 3 1 3f62,1 4 2 0 \tE column is beyond end of line",
    "A\t0a20c3a90a61610af09f98806262ff62f09f988020200d0aff\t3 0 1 0 \tE start (offset 8) > end (offset 1)",
    "A\t0a610a090a0909612061\t3 4 0 2 610d0a\tE column is beyond end of line",
    "A\t0a62c3a90ae4b8960a0d0a200d\t0 4 0 4 f09f9880f09f9880,0 4 0 4 09\tE column is beyond end of line",
    "A\t0ae4b8966209ff6261c3a9e4b8960ae4b80d09e4b896610d0a620d\t2 1 2 1 \tE buffer contains invalid UTF-8 text",
    "A\t0ae4b896ff61f09f98800d0a62f09f9880\t\t= 0ae4b896ff61f09f98800d0a62f09f9880",
    "A\t0aff0a090a090d0a0d09e4b809\t3 2 3 1 0d0a,0 2 3 1 \tE start (offset 7) > end (offset 6)",
    "A\t0aff0dff0d20f09f9880\t2 2 2 2 ,2 1 2 1 ,2 0 2 0 610a\tE column is beyond end of file",
    "A\t0d0a0ae4b896e4b80ac3a90dff0d0ae4b8ffe4b80d0af09f9880\t0 4 2 3 20\tE column is beyond end of line",
    "A\t0d0a0d\t3 4 0 2 ,1 0 1 0 f09f988062\tE line number 3 out of range 0-2",
    "A\t0d0affff09e4b8960ac3a9202020ff0a20610d\t3 2 3 2 c3a9,2 2 2 2 \t= 0d0affff09e4b8960ac3a9202020ff0a2061c3a90d",
    "A\t0dc3a90a6262\t1 2 3 3 c3a9\tE line number 3 out of range 0-2",
    "A\t0dfff09f98800d0a0ac3a9ff0d610a0a0d0de4b896e4b8\t2 0 3 4 ,1 2 0 1 \tE column is beyond end of line",
    "A\t200909e4b8960a62e4b862\t\t= 200909e4b8960a62e4b862",
    "A\t20e4b896e4b8\t0 4 1 3 c3a90d,1 4 1 4 ,2 4 2 4 \tE buffer contains invalid UTF-8 text",
    "A\t20ffc3a90d0affc3a90df09f98800a0d0a20\t3 3 3 3 09,3 3 3 3 ,3 2 1 1 0d09\tE column is beyond end of file",
    "A\t610ac3a9e4b8e4b8200a\t0 0 0 0 62,2 1 2 1 f09f98803f,0 2 0 2 0d0a\tE column is beyond end of file",
    "A\t6120e4b8e4b8096120e4b80d0af09f98800de4b8960a090a0a0a\t2 1 1 3 0a\tE start (offset 23) > end (offset 18)",
    "A\t616220c3a961200a\t2 4 2 4 3ff09f9880\tE column is beyond end of file",
    "A\t61c3a9e4b8\t\t= 61c3a9e4b8",
    "A\t61f09f9880e4b896c3a9e4b896c3a90d0ae4b8f09f988020e4b896ffc3a9\t3 0 3 0 0a\tE line number 3 out of range 0-2",
    "A\t620a0d0d610d0a61e4b809fff09f98806162f09f9880ff\t\t= 620a0d0d610d0a61e4b809fff09f98806162f09f9880ff",
    "A\t6262c3a9\t\t= 6262c3a9",
    "A\tc3a909e4b8960909ff0d0a62ff0d0a20f09f98800d0ac3a9200961c3a90d0d0a\t0 1 0 4 e4b896,0 3 0 3 3f,2 2 2 2 \tE diff has overlapping edits",
    "A\tc3a90dc3a9e4b8e4b80d0ac3a92061e4b861fff09f9880200962e4b89662c3a9\t3 0 2 0 \tE line number 3 out of range 0-2",
    "A\tc3a920ff0d0a090d0de4b896\t0 2 1 1 e4b896e4b896\t= c3a920e4b896e4b8960d0de4b896",
    "A\tc3a9610d0a09ffe4b862ff61c3a9c3a9\t2 4 2 4 0d0a,2 2 2 2 61,1 2 1 1 \tE column is beyond end of file",
    "A\tc3a961f09f98800a0a0a0d2020\t3 3 0 1 20,1 4 3 0 0a0d\tE start (offset 13) > end (offset 2)",
    "A\tc3a9620de4b80d0a0aff62\t2 2 3 4 610d\tE buffer contains invalid UTF-8 text",
    "A\te4b8\t0 2 0 2 f09f9880\tE buffer contains invalid UTF-8 text",
    "A\te4b8090a6220c3a9e4b8960d0af09f98800a0d0a0ac3a9ff620de4b8\t0 4 0 4 0a09\tE buffer contains invalid UTF-8 text",
    "A\te4b80d0a0d09\t1 2 1 3 203f,3 2 3 2 ,3 4 3 1 3f\tE column is beyond end of file",
    "A\te4b8610af09f988062c3a90d0aff61c3a96161e4b8c3a9\t2 3 0 1 0d62\tE buffer contains invalid UTF-8 text",
    "A\te4b8960a200d0af09f98800a200d0ac3a90d62e4b820\t3 4 3 4 ,0 2 0 2 c3a9,2 3 3 4 \tE column is beyond end of line",
    "A\te4b896620ae4b896\t3 1 3 1 ,1 4 3 2 ,0 2 0 2 e4b896\tE line number 3 out of range 0-2",
    "A\te4b89662e4b8090d0a0d0a0af09f9880\t0 2 0 2 \t= e4b89662e4b8090d0a0d0a0af09f9880",
    "A\te4b896e4b8960a0d096162c3a90d61\t\t= e4b896e4b8960a0d096162c3a90d61",
    "A\te4b896e4b8960a0d096162c3a90d61\t1 1 0 1 ,0 1 2 4 c3a93f\tE start (offset 8) > end (offset 3)",
    "A\te4b896e4b8960a0d096162c3a90d61\t2 1 2 1 0920,1 0 1 0 09,2 2 1 0 \tE column is beyond end of file",
    "A\te4b896f09f988062ff6161ff09ff610de4b8f09f98800d0a200de4b809\t2 2 0 3 613f\tE column is beyond end of file",
    "A\tf09f9880\t2 4 2 4 ,1 4 1 1 0a\tE line number 2 out of range 0-1",
    "A\tf09f98800d0a0d0ae4b89620f09f9880610a20f09f9880ff20e4b8\t2 1 2 1 0d0a,1 0 2 2 0d20\tE diff has overlapping edits",
    "A\tf09f98800d0a62c3a90de4b8e4b896e4b820c3a90af09f98800a0de4b8960d62e4b8960d0ae4b809\t0 1 2 0 ,0 2 2 1 0d0a,1 1 2 1 \tE diff has overlapping edits",
    "A\tff0920620d61\t3 4 1 3 \tE line number 3 out of range 0-1",
    "A\tff0d0a610d0a09e4b8090a6109f09f98800d0a620d09\t2 0 3 3 0a,1 2 1 2 0a62\t= ff0d0a610d0a620a0af09f98800d0a620d09",
    "A\tff200a0d0a0d0ac3a9f09f9880200a626209e4b8c3a90d0a\t\t= ff200a0d0a0d0ac3a9f09f9880200a626209e4b8c3a90d0a",
    "A\tfff09f9880e4b80d62\t3 1 1 1 61,0 4 0 2 \tE line number 3 out of range 0-1",
    "A\tffff0d0d0affe4b8960d2020f09f9880c3a9\t1 4 0 3 e4b896\tE buffer contains invalid UTF-8 text",
    "F\t66696c653a2f2f2f\t= 2f",
    "F\t66696c653a2f2f2f242e433a7e\t= 2f242e433a7e",
    "F\t66696c653a2f2f2f25352543242e2f40433a\tE",
    "F\t66696c653a2f2f2f2535432533462e2e25433325254139\tE",
    "F\t66696c653a2f2f2f25433325413f392e2e253235\tE",
    "F\t66696c653a2f2f2f26254333254139402e2e257e\tE",
    "F\t66696c653a2f2f2f2b\t= 2f2b",
    "F\t66696c653a2f2f2f2b622532306361402c25433325474139\tE",
    "F\t66696c653a2f2f2f2c2f2e2e433a66\t= 2f2c2f2e2e433a66",
    "F\t66696c653a2f2f2f2e2543332541392e61433a253346\t= 2f2ec3a92e61433a3f",
    "F\t66696c653a2f2f2f3a2e2e3a2e2e3a66\t= 2f3a2e2e3a2e2e3a66",
    "F\t66696c653a2f2f2f40662b\t= 2f40662b",
    "F\t66696c653a2f2f2f433a23\t= 433a23",
    "F\t66696c653a2f2f2f433a2b2b3b40\t= 433a2b2b3b40",
    "F\t66696c653a2f2f2f433a3b2425433325413925333a46\tE",
    "F\t66696c653a2f2f2f472532332e2e7e\t= 2f47232e2e7e",
    "F\t66696c653a2f2f2f613025323561\t= 2f61302561",
    "F\t66696c653a2f2f2f782e676f2c2532332425433325413926\t= 2f782e676f2c2324c3a926",
    "L\t09c3a9c3a90d\t4\t1 5",
    "L\t0a090a0ae4b89620f09f988020e4b8096209e4b8960dff0a0961\t16\t4 13",
    "L\t0a0ac3a962\t4\t3 3",
    "L\t0a0ae4b8200df09f98800df09f98800a0d0a61\t9\t3 8",
    "L\t0a0d09ff61620d0a0d0d0aff0d0a0a09e4b89661\t8\t3 1",
    "L\t0ae4b861c3a9610a0d0ae4b896c3a9f09f9880610d0ac3a9f09f98800a090de4b8966161\t8\t3 1",
    "L\t0d0a20f09f9880c3a909e4b896c3a96209e4b896610ae4b80920c3a909\t3\t2 2",
    "L\t0d0ae4b8e4b8e4b896f09f9880e4b896e4b8f09f9880fff09f9880c3a9f09f98800ae4b896ff\t25\t2 24",
    "L\t0d0ae4b8e4b8e4b896f09f9880e4b896e4b8f09f9880fff09f9880c3a9f09f98800ae4b896ff\t34\t3 1",
    "L\t0d0d61\t1\t1 2",
    "L\t0de4b896616161200ae4b80ac3a920c3a9612020ff0d0a0a\t9\t2 1",
    "L\t2062f09f9880e4b80d0a0affc3a9e4b896f09f9880e4b809ff0d0aff09ffff\t23\t3 13",
    "O\t\t2\tE invalid offset 2 (want 0-0)",
    "O\t0a090a0ae4b89620f09f988020e4b8096209e4b8960dff0a0961\t11\t3 5",
    "O\t0a20620de4b862f09f98800a200961e4b8620aff6220ffc3a9\t14\t2 2",
    "O\t0a61\t4\tE invalid offset 4 (want 0-2)",
    "O\t0d0a090d0a0a0d0ae4b8960a0a0a62ff0d0d0a090d0d0ae4b80d\t27\tE invalid offset 27 (want 0-26)",
    "O\t0d20e4b89662610d0a0d0ae4b89661f09f9880e4b896e4b8e4b89620ff0d0a20c3a90d\t36\tE invalid offset 36 (want 0-35)",
    "O\t0d61200d0aff0d0a0d090a0920e4b8960909f09f98800a0a620a\t24\t5 0",
    "O\t0dc3a9200a62f09f98806120090d0a0a09c3a90d0ae4b8e4b896620ac3a909\t20\t3 2",
    "O\t0de4b8960aff0909f09f9880090d\t15\tE invalid offset 15 (want 0-14)",
    "O\t20e4b86120e4b8960af09f9880ff20090d61200a202062e4b8960d09\t29\tE invalid offset 29 (want 0-28)",
    "O\t610d2062\t3\t0 3",
    "O\t62c3a90d0a0a610920e4b896ff0d\t15\tE invalid offset 15 (want 0-14)",
    "O\tc3a909e4b8960909ff0d0a62ff0d0a20f09f98800d0ac3a9200961c3a90d0d0a\t11\t1 0",
    "O\tc3a90d0ac3a9f09f98800a0d0a62f09f98800df09f98800a0af09f98800ac3a9e4b8e4b861\t2\t0 1",
    "O\tc3a962fff09f98800d0af09f988020610a61e4b80d0de4b8620af09f988061c3a9e4b896c3a9\t2\t0 1",
    "O\te4b896620ae4b896\t8\t1 1",
    "O\te4b896e4b8960a0d096162c3a90d61\t11\t1 4",
    "O\te4b896f09f988062ff6161ff09ff610de4b8f09f98800d0a200de4b809\t12\t0 8",
    "O\tf09f9880e4b8c3a961f09f9880090a61e4b8e4b89609e4b8ff\t26\tE invalid offset 26 (want 0-25)",
    "O\tffff0d0d0affe4b8960d2020f09f9880c3a9\t9\t1 2",
    "P\t\t2 3\tE line number 2 out of range 0-1",
    "P\t09\t0 4\tE column is beyond end of file",
    "P\t09090a20092061e4b80a090a0d610d0a20f09f9880\t0 4\tE column is beyond end of line",
    "P\t0a\t1 8\tE column is beyond end of file",
    "P\t0a\t2 0\t1",
    "P\t0a0a0a096109200a62090d0a20e4b8\t2 6\tE column is beyond end of line",
    "P\t0a0ae4b8200df09f98800df09f98800a0d0a61\t5 3\tE column is beyond end of file",
    "P\t0d0a090d0a0a0d0ae4b8960a0a0a62ff0d0d0a090d0d0ae4b80d\t7 7\tE buffer contains invalid UTF-8 text",
    "P\t0d0a2009\t1 1\t3",
    "P\t0d0a200d610a0d620df09f98806209f09f988062f09f9880e4b89620200a09ff\t5 2\tE line number 5 out of range 0-4",
    "P\t0d0de4b809e4b80a20e4b896\t0 3\tE buffer contains invalid UTF-8 text",
    "P\t0d0de4b809e4b80a20e4b896\t0 5\tE buffer contains invalid UTF-8 text",
    "P\t0d20090ac3a90a0d\t1 4\tE column is beyond end of line",
    "P\t0d20e4b89662610d0a0d0ae4b89661f09f9880e4b896e4b8e4b89620ff0d0a20c3a90d\t3 4\tE column is beyond end of file",
    "P\t0d620dff0d0a6261c3a961f09f9880fff09f98800dc3a90a0d0a0d\t5 1\tE line number 5 out of range 0-4",
    "P\t206161ff0a0d0a0de4b8\t2 3\tE buffer contains invalid UTF-8 text",
    "P\t2062f09f9880e4b80d0a0affc3a9e4b896f09f9880e4b809ff0d0aff09ffff\t0 5\tE buffer contains invalid UTF-8 text",
    "P\t2062f09f9880e4b80d0a0affc3a9e4b896f09f9880e4b809ff0d0aff09ffff\t1 8\tE column is beyond end of line",
    "P\t20e4b8f09f9880c3a9ffe4b8fffff09f988062e4b8ff0aff0d0ae4b8\t3 0\t28",
    "P\t61610d0a0d0ac3a9ffe4b8c3a9e4b8610d0ae4b896c3a9e4b896c3a9c3a920c3a90a\t4 2\tE column is beyond end of file",
    "P\t61610d0a0d0ac3a9ffe4b8c3a9e4b8610d0ae4b896c3a9e4b896c3a9c3a920c3a90a\t4 3\tE column is beyond end of file",
    "P\t61e4b8ff0ae4b80a0d0a096161c3a9e4b8f09f9880e4b8200ac3a9c3a9c3a9\t6 7\tE line number 6 out of range 0-5",
    "P\t620a610a0d0d0a610af09f9880e4b89661c3a9610d0a2020c3a9e4b8c3a909c3a90a\t5 2\t24",
    "P\t6261e4b896ff0d0a0ae4b89620610d0a62ff0d0d20c3a909090a0ae4b80a\t5 8\tE buffer contains invalid UTF-8 text",
    "P\t62e4b80a20c3a90d0a0d0a0d0ac3a90a0d0a0a0ae4b896e4b80af09f9880c3a90a200a\t6 4\tE column is beyond end of line",
    "P\t62f09f98800a0a0a620909ff0a0d200a6261610d0a61f09f988020e4b8\t0 0\t0",
    "P\t62ff200a0af09f98800d0a61e4b89620\t1 4\tE column is beyond end of line",
    "P\tc3a90a0a\t0 0\t0",
    "P\tc3a90d\t0 2\t3",
    "P\tc3a90d610d0a200df09f98800af09f9880\t2 1\t13",
    "P\tc3a961ffc3a90d0af09f98800d0ae4b896\t0 3\tE buffer contains invalid UTF-8 text",
    "P\tc3a9c3a90a\t0 8\tE column is beyond end of line",
    "P\te4b809f09f98800d20e4b8960d0a0affe4b896\t4 2\tE line number 4 out of range 0-3",
    "P\te4b8960a09200a0afff09f98800de4b8ffe4b896\t4 5\tE column is beyond end of file",
    "P\te4b8960d0aff0d0aff0ac3a909c3a9f09f98800d0a20620d0a0df09f988062090de4b8960a\t2 0\t8",
    "P\te4b896c3a90d0af09f9880f09f9880f09f98800ae4b8960dffc3a9090d0a200a0d0d0a626209f09f98800ac3a9\t7 0\t45",
    "P\tf09f98800a62f09f9880c3a90dff0d0de4b80a0d0a620d09f09f9880e4b89609\t0 2\t4",
    "P\tf09f98800a62f09f9880c3a90dff0d0de4b80a0d0a620d09f09f9880e4b89609\t5 1\tE line number 5 out of range 0-4",
    "P\tf09f98800d0a20090a620d0a62e4b896200a0d0a\t3 2\t16",
    "P\tf09f988020090af09f9880e4b8fff09f9880e4b8960af09f98800d0ae4b8e4b8\t0 7\tE column is beyond end of line",
    "P\tff0d0a610d0a09e4b8090a6109f09f98800d0a620d09\t2 4\tE buffer contains invalid UTF-8 text",
    "P\tff0d0d0af09f9880200d0a090df09f9880f09f9880e4b80d0d\t4 2\tE line number 4 out of range 0-3",
    "P\tff20e4b896e4b8c3a90ae4b8960a0ae4b896200d0a62e4b8960ae4b8960a620d0d0a6220\t8 6\tE column is beyond end of file",
    "Q\t\t2 1 3 1\tE line number 2 out of range 0-1",
    "Q\t090d0d0a0a0a20e4b896e4b896f09f9880\t2 4 3 2\tE column is beyond end of line",
    "Q\t0a\t1 4 0 1\tE column is beyond end of file",
    "Q\t0a090ae4b896\t3 0 2 1\t6 6",
    "Q\t0a0a090a6220\t3 0 1 3\tE column is beyond end of line",
    "Q\t0a61\t1 0 0 0\tE start (offset 1) > end (offset 0)",
    "Q\t0a610a090a0909612061\t1 0 0 4\tE column is beyond end of line",
    "Q\t0af09f9880620ae4b8960920610d0a090a620d0a0a0d0a610a0aff2020ff\t2 3 3 2\tE column is beyond end of line",
    "Q\t0d0a09\t3 0 1 3\tE line number 3 out of range 0-2",
    "Q\t0d0a0a0a0d0a0d0a0d0a0a0a0d0d0a61090affe4b862\t0 0 1 0\t0 2",
    "Q\t0d0a0d0ae4b8960a61\t3 4 1 3\tE column is beyond end of file",
    "Q\t0d0a0d62e4b8ffffe4b896f09f98800ae4b8\t1 4 2 3\tE buffer contains invalid UTF-8 text",
    "Q\t0d0a0d62e4b8ffffe4b896f09f98800ae4b8\t3 2 2 4\tE column is beyond end of file",
    "Q\t0d0ac3a909ff0afff09f988009e4b8fff09f9880f09f98800d0a09\t1 3 0 4\tE buffer contains invalid UTF-8 text",
    "Q\t0d0aff62c3a9\t2 1 2 1\tE column is beyond end of file",
    "Q\t0d0d0a62f09f9880620a090d0a0d0a620d0a0d0d0a610a620de4b8e4b8ff0a\t1 4 1 4\t9 9",
    "Q\t0d0de4b809e4b80a20e4b896\t0 2 2 0\t2 12",
    "Q\t0d61f09f9880f09f9880622062e4b896e4b896c3a962610ae4b8c3a9e4b80d\t3 4 0 0\tE line number 3 out of range 0-2",
    "Q\t0d61fff09f988061090a0d0a200ac3a9e4b896f09f9880ff200a20e4b8f09f9880\t1 2 2 2\tE column is beyond end of line",
    "Q\t0dc3a90d0af09f9880f09f9880\t1 3 3 3\tE line number 3 out of range 0-2",
    "Q\t0de4b8960d0a0dc3a9c3a909\t1 4 3 1\tE line number 3 out of range 0-2",
    "Q\t0de4b8960d0a61ff0a096161e4b80ae4b80a0a0a090a0d62ffff\t3 3 0 4\tE buffer contains invalid UTF-8 text",
    "Q\t200909e4b8960a62e4b862\t1 4 0 2\tE buffer contains invalid UTF-8 text",
    "Q\t202061c3a9e4b8c3a9f09f9880620ae4b896e4b89662f09f9880620d0aff09\t0 4 0 3\tE start (offset 5) > end (offset 3)",
    "Q\t20f09f988020\t0 4 1 1\tE column is beyond end of file",
    "Q\t20ff0d20ff090d0a0d0ae4b86161ff0d0d62c3a961\t3 3 0 2\tE column is beyond end of file",
    "Q\t610a0d0a620af09f98800d0d61ff0ae4b89609200de4b8960de4b8960de4b8\t3 3 0 2\tE column is beyond end of line",
    "Q\t610d0af09f9880e4b8620a0a20c3a9e4b8f09f9880090a620d\t0 0 1 0\t0 3",
    "Q\t61f09f98800a61e4b896f09f988061c3a9e4b80d0af09f9880092062610a09c3a96161\t2 2 3 4\t25 35",
    "Q\t61f09f98800d0a0a0aff6162c3a90a0909e4b89609ff\t0 3 0 2\tE start (offset 5) > end (offset 1)",
    "Q\t6261e4b896ff0d0a0ae4b89620610d0a62ff0d0d20c3a909090a0ae4b80a\t0 1 0 0\tE start (offset 1) > end (offset 0)",
    "Q\t6262c3a9\t3 4 1 4\tE line number 3 out of range 0-1",
    "Q\t62e4b89662\t0 2 0 1\tE start (offset 4) > end (offset 1)",
    "Q\tc3a9096161e4b80dff\t2 4 0 1\tE line number 2 out of range 0-1",
    "Q\tc3a90d\t0 0 1 4\tE column is beyond end of file",
    "Q\te4b8090a6220c3a9e4b8960d0af09f98800a0d0a0ac3a9ff620de4b8\t1 1 3 0\t5 18",
    "Q\te4b8960de4b862\t0 4 2 1\tE buffer contains invalid UTF-8 text",
    "Q\te4b89662e4b8090d0a0d0a0af09f9880\t3 2 0 2\tE start (offset 16) > end (offset 4)",
    "Q\te4b896e4b8960a612020\t1 0 1 1\t7 8",
    "Q\te4b8c3a9e4b896ffc3a90dc3a90d0a090af09f9880\t3 0 1 0\tE start (offset 21) > end (offset 15)",
    "Q\te4b8f09f9880200a62ff0a0a610d0a0d0a090a200d0aff090d0ac3a90d0a0909\t3 2 2 4\tE column is beyond end of line",
    "Q\tf09f98800d0a0d0ae4b89620f09f9880610a20f09f9880ff20e4b8\t0 3 0 1\tE start (offset 5) > end (offset 0)",
    "Q\tf09f988061200dffc3a90a610d620d0a6209ff62ff\t2 2 2 3\tE buffer contains invalid UTF-8 text",
    "Q\tf09f9880e4b8c3a961f09f9880090a61e4b8e4b89609e4b8ff\t3 0 0 1\tE line number 3 out of range 0-2",
    "Q\tf09f9880f09f9880090d0aff0d0a0d0af09f988061090d0a09ff20f09f98800d0af09f98800a\t2 1 2 1\t15 15",
    "Q\tf09f9880f09f988061e4b80d61e4b80a0a20200a20e4b80ae4b8960d0de4b896ffe4b80d0a\t3 0 3 1\t20 21",
    "Q\tff200a0d0a0d0ac3a9f09f9880200a626209e4b8c3a90d0a\t2 4 0 1\tE column is beyond end of line",
    "Q\tff61e4b896f09f98800a626262e4b80d62e4b89662090ac3a9\t2 3 2 1\tE column is beyond end of file",
    "Q\tff620a0d61c3a90d0d0a62620a\t1 0 3 0\t3 13",
    "R\t\t1 1\tE start: invalid offset 1 (want 0-0)",
    "R\t09\t0 0\t0 0 0 0",
    "R\t09090a20092061e4b80a090a0d610d0a20f09f9880\t4 19\t1 1 4 3",
    "R\t09c3a9c3a90d\t0 8\tE end: invalid offset 8 (want 0-6)",
    "R\t0a090d0a622009e4b89620f09f9880f09f988020e4b8960affe4b89662610961620a\t5 1\tE start offset (5) > end (1)",
    "R\t0a0ac3a90d200dc3a90d0aff0d\t10 9\tE start offset (10) > end (9)",
    "R\t0a0d09ff61620d0a0d0d0aff0d0a0a09e4b89661\t14 21\tE end: invalid offset 21 (want 0-20)",
    "R\t0a0d0ae4b820f09f988061ff0d0d0a0d0a09e4b896ffe4b80d0a6261ffe4b8ff20c3a9\t20 24\t4 3 4 5",
    "R\t0a610de4b8c3a90ac3a90a0a09c3a9e4b820e4b896f09f9880610d0a0d2009620d0a\t16 28\t4 3 5 0",
    "R\t0d0a0d\t4 4\tE start: invalid offset 4 (want 0-3)",
    "R\t0d0a0d0a620d0a\t5 9\tE end: invalid offset 9 (want 0-7)",
    "R\t0d0ac3a909ff0afff09f988009e4b8fff09f9880f09f98800d0a09\t28 28\tE start: invalid offset 28 (want 0-27)",
    "R\t0d0ac3a90a0a61ff610de4b896c3a9ff20c3a9ffc3a9\t9 14\t3 3 3 6",
    "R\t0d0d0a0a0ae4b896e4b89661fff09f9880\t8 15\t3 1 3 6",
    "R\t0de4b8960aff0909f09f9880090d\t10 10\t1 5 1 5",
    "R\t20090d0d0a0ac3a9090920\t0 8\t0 0 2 1",
    "R\t200a09c3a9200dc3a961e4b89662f09f988020\t20 19\tE start offset (20) > end (19)",
    "R\t20ff0d20ff090d0a0d0ae4b86161ff0d0d62c3a961\t0 22\tE end: invalid offset 22 (want 0-21)",
    "R\t61\t2 0\tE start offset (2) > end (0)",
    "R\t610de4b862c3a9e4b89609610a20e4b861ffe4b896f09f9880620a\t13 15\t1 0 1 2",
    "R\t6161\t4 2\tE start offset (4) > end (2)",
    "R\t61e4b80d0a20f09f98806109e4b80ae4b8e4b80a\t20 17\tE start offset (20) > end (17)",
    "R\t62f09f9880090a09e4b80a0d0a0d0a0a20612020ff0d0a0d0a200d0ae4b8\t16 32\tE end: invalid offset 32 (want 0-30)",
    "R\t62f09f98800a0a0a620909ff0a0d200a6261610d0a61f09f988020e4b8\t20 25\t5 3 6 4",
    "R\tc3a909e4b8960909ff0d0a62ff0d0a20f09f98800d0ac3a9200961c3a90d0d0a\t1 34\tE end: invalid offset 34 (want 0-32)",
    "R\tc3a90a0ae4b80a\t9 9\tE start: invalid offset 9 (want 0-7)",
    "R\tc3a9e4b896\t6 7\tE start: invalid offset 6 (want 0-5)",
    "R\te4b809f09f98800d20e4b8960d0a0affe4b896\t19 21\tE end: invalid offset 21 (want 0-19)",
    "R\te4b8960d200a\t2 5\t0 2 0 3",
    "R\te4b8960de4b862\t1 5\t0 1 0 3",
    "R\te4b8960de4b862\t1 8\tE end: invalid offset 8 (want 0-7)",
    "R\te4b8c3a90d0a0d0aff09e4b8960d61e4b89620ff20e4b896\t19 5\tE start offset (19) > end (5)",
    "R\tf09f9880620a0a0a61\t11 11\tE start: invalid offset 11 (want 0-9)",
    "R\tf09f988062620d0a09c3a90a0d20610aff\t15 10\tE start offset (15) > end (10)",
    "U\t2f23c3a9253d782e676f3d\t66696c653a2f2f2f2532332543332541392532353d782e676f3d",
    "U\t2f24253d3b5c433a\t66696c653a2f2f2f242532353d3b253543433a",
    "U\t2f25433a2b\t66696c653a2f2f2f253235433a2b",
    "U\t2f2e2e\t66696c653a2f2f2f",
    "U\t2f3b2e2e2e\t66696c653a2f2f2f3b2e2e2e",
    "U\t2f61\t66696c653a2f2f2f61",
    "U\t2f61255c\t66696c653a2f2f2f61253235253543",
    "U\t2f782e676f2e2ec3a925433a\t66696c653a2f2f2f782e676f2e2e254333254139253235433a",
    "U\t2f7e253a232e\t66696c653a2f2f2f7e2532353a2532332e",
    "U\t2f7e2f5c7e4040\t66696c653a2f2f2f7e2f2535437e4040",
    "U\t433a402e\t66696c653a2f2f2f433a402e",
    "D\t0af09f9880\t0 0 ,0 2 ,3 4 \t= 9f80",
    "D\t0d0affe4b8\t1 1 efbfbd,2 2 0a0a,2 3 \t= 0defbfbd0a0a0ae4b8",
    "L\t0d0affe4b8\t1\t1 1",
    "P\tefbfbd61e4b89661\t0 1\t3",
    "U\t633a23\t66696c653a2f2f2f433a253233",
    "U\t2f2e\t66696c653a2f2f2f",
    "U\t2f402f2e2e2f\t66696c653a2f2f2f",
    "F\t66696c653a2f2f2f3f\t= 2f",
    "F\t66696c653a2f2f6c6f63616c686f73742f\t= 2f",
    "F\t66696c653a2f2f2f633a3b\t= 433a3b",
    "F\t66696c653a2f2f2f433a\t= 2f433a",
    "D\te4b896\t0 2 efbfbd62,0 0 e4b896\t= e4b896efbfbd6296",
    "D\t0defbfbd\t1 0 3f\tE diff has out-of-bounds edits",
    "D\t\t0 1 \tE diff has out-of-bounds edits",
    "D\tf09f9880\t2 2 ,1 3 ,2 2 \tE diff has overlapping edits",
    "D\t0d0affe4b8\t1 1 f09f9880\t= 0df09f98800affe4b8",
    "U\t\t",
    "F\t\t= ",
    "F\t687474703a2f2f6c6f63616c686f73742f612e676f\tE",
    "F\t2f612e676f\tE",
];

#[test]
fn answers_are_gopls_answers() {
    for line in CASES {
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
