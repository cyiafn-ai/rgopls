//! Places in a test: how a marker names one, and how a report shows one.
//! Upstream's `convertLocation`, `fmtLoc` and `fmtPos`.

use std::borrow::Cow;

use goregexp::Regex;
use gosyntax::literal::quote;
use protocol::{Location, Mapper, Range};

use crate::run::{Mark, Run};

/// How a marker names a place on its line.
#[derive(Clone, Copy, Debug)]
pub enum Pattern<'t> {
    /// The first time this text comes.
    Text(&'t str),
    /// The first match of the expression, or of its one group.
    Regex(&'t Regex),
}

/// Where the first occurrence of `needle` starts in `haystack`.
fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() {
        return Some(0);
    }
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

impl Pattern<'_> {
    /// The offsets of the first match in `content`.
    fn first(self, content: &[u8]) -> Result<(usize, usize), String> {
        match self {
            Self::Text(text) => {
                let start = find(content, text.as_bytes())
                    .ok_or_else(|| format!("substring {} not found", quote(text)))?;
                Ok((start, start + text.len()))
            }
            Self::Regex(regex) => {
                let pattern = quote(regex.as_str());
                let Some(groups) = regex.captures(content) else {
                    return Err(format!("no match for regexp {pattern}"));
                };
                let found = match groups.len() {
                    1 => groups.get(0),
                    2 => groups.get(1),
                    _ => None,
                };
                let found = found.ok_or_else(|| {
                    let groups = groups.len() - 1;
                    format!("invalid location regexp {pattern}: expect either 0 or 1 subgroups, got {groups}")
                })?;
                Ok((found.start, found.end))
            }
        }
    }
}

/// The place `pattern` names: its first match from the start of the line
/// of `mark` on. The match has to start before the note does.
pub fn find_on_line(
    run: &Run<'_>,
    mark: &Mark<'_>,
    pattern: Pattern<'_>,
) -> Result<Location, String> {
    let name = &*mark.file.name;
    let before = mark.file.data.get(..mark.note.pos).unwrap_or_default();
    let line = before
        .iter()
        .rposition(|&byte| byte == b'\n')
        .map_or(0, |at| at + 1);
    let content = run
        .editor
        .buffer(name)
        .ok_or_else(|| format!("buffer {} is not open", quote(name)))?;
    let (start, end) = pattern.first(content.get(line..).unwrap_or_default())?;
    if line + start > mark.note.pos {
        return Err("no matching range found starting on the current line".to_owned());
    }
    let range = Mapper::new(content).offset_range(line + start, line + end);
    Ok(Location {
        uri: run.editor.uri(name),
        range: range.map_err(|error| error.to_string())?,
    })
}

/// The name of the file at `uri` below the working directory, or its
/// whole path when it is somewhere else.
pub fn rel_path(run: &Run<'_>, uri: &str) -> String {
    let path = protocol::path_of(uri).unwrap_or(Cow::Borrowed(uri));
    below(run, &path).to_owned()
}

/// `path` from the working directory, or all of it when it is somewhere
/// else.
pub fn below<'p>(run: &Run<'_>, path: &'p str) -> &'p str {
    let below = path.strip_prefix(&run.workdir);
    let below = below.and_then(|rest| rest.strip_prefix('/'));
    below.unwrap_or(path)
}

/// A span as `name:line:column`, with `-line:column` or `-column` for an
/// end that is somewhere else.
fn summarize(name: &str, [line, column, end_line, end_column]: [usize; 4]) -> String {
    let end = if line != end_line {
        format!("-{end_line}:{end_column}")
    } else if column != end_column {
        format!("-{end_column}")
    } else {
        String::new()
    };
    format!("{name}:{line}:{column}{end}")
}

/// The lines and columns of `location` in the open file `name`, counted
/// from 1 and in bytes: upstream's `mapLocation`. A place that is not in
/// the file is at zeros, and why goes to `problems`.
fn line_columns(
    run: &Run<'_>,
    name: &str,
    location: &Location,
    problems: &mut Vec<String>,
) -> [usize; 4] {
    let Some(content) = run.editor.buffer(name) else {
        problems.push(format!("internal error: no mapper for {}", quote(name)));
        return [0; 4];
    };
    let mapper = Mapper::new(content);
    match mapper.range_offsets(location.range) {
        Ok((start, end)) => {
            let (line, column) = mapper.offset_line_col8(start);
            let (end_line, end_column) = mapper.offset_line_col8(end);
            [line, column, end_line, end_column]
        }
        Err(error) => {
            let place = go_value(location);
            problems.push(format!("error formatting location {place}: {error}"));
            [0; 4]
        }
    }
}

/// The pseudo-location a place in Go's `builtin` or `unsafe` package is
/// shown as, so that a test does not depend on the lines of those files.
fn pseudo(location: &Location) -> Option<Location> {
    let name = ["unsafe", "builtin"]
        .into_iter()
        .find(|name| location.uri.ends_with(&format!("src/{name}/{name}.go")))?;
    Some(Location {
        uri: format!("file:///pseudo/{name}/{name}.go"),
        ..Location::default()
    })
}

/// A range as Go's `%v` writes it: lines and characters from 0.
pub fn go_range(Range { start, end }: Range) -> String {
    format!(
        "{}:{}-{}:{}",
        start.line, start.character, end.line, end.character
    )
}

/// A place as Go's `%v` writes it.
pub fn go_value(location: &Location) -> String {
    format!("{{{} {}}}", location.uri, go_range(location.range))
}

/// A place for a report, and for comparing places: for a file of the
/// test, where it is in the file and in the archive. No place at all,
/// and a place the file does not have, are reported as errors of the
/// test, as upstream does.
pub fn show(run: &mut Run<'_>, location: &Location) -> String {
    let mut problems = Vec::new();
    let shown = shown(run, location, &mut problems);
    run.errors.append(&mut problems);
    shown
}

/// A place as expected output holds it: upstream's `fmtLocForGolden`,
/// which leaves out where the place is in the archive and anything
/// about a file outside the test.
pub fn for_golden(run: &mut Run<'_>, location: &Location) -> String {
    if *location == Location::default() {
        return "<invalid location>".to_owned();
    }
    let name = rel_path(run, &location.uri);
    if name.starts_with('/') {
        return "<external>".to_owned();
    }
    let mut problems = Vec::new();
    let span = line_columns(run, &name, location, &mut problems);
    run.errors.append(&mut problems);
    summarize(&name, span)
}

/// A place for a report. What is wrong with the place goes to
/// `problems`.
fn shown(run: &Run<'_>, location: &Location, problems: &mut Vec<String>) -> String {
    if *location == Location::default() {
        let place = go_value(location);
        problems.push(format!("unable to find {place} in test archive"));
        return "<invalid location>".to_owned();
    }
    let location = &pseudo(location).unwrap_or_else(|| location.clone());
    let newlines = |data: &[u8]| data.split(|&byte| byte == b'\n').count() - 1;
    let archive = &run.test.archive;
    let mut lines = newlines(&archive.comment);
    let mut found = false;
    for file in &archive.files {
        lines += 1;
        found = run.editor.uri(&file.name) == location.uri;
        if found {
            break;
        }
        lines += newlines(&file.data);
    }
    let raw = [location.range.start, location.range.end]
        .map(|at| [at.line, at.character].map(|number| usize::try_from(number).unwrap_or(0)));
    let [[line, column], [end_line, end_column]] = raw;
    if !found {
        return summarize(&location.uri, [line, column, end_line, end_column]);
    }
    let name = rel_path(run, &location.uri);
    let [line, column, end_line, end_column] = line_columns(run, &name, location, problems);
    let inner = summarize(&name, [line, column, end_line, end_column]);
    let outer = [lines + line, column, lines + end_line, end_column];
    format!("{inner} ({})", summarize(&run.test.name, outer))
}

/// Where the note of `mark` is, for a report.
pub fn show_mark(run: &Run<'_>, mark: &Mark<'_>) -> String {
    let name = &*mark.file.name;
    let range = run.editor.buffer(name).and_then(|content| {
        let mapper = Mapper::new(content);
        mapper.offset_range(mark.note.pos, mark.note.pos).ok()
    });
    let Some(range) = range else {
        return format!("{name}: <invalid location>");
    };
    let uri = run.editor.uri(name);
    shown(run, &Location { uri, range }, &mut Vec::new())
}
