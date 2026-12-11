//! The files of a package and the positions in them.

use gopath::{clean, dir, is_abs, join};
use gosyntax::ast::Pos;
use gosyntax::parser::Parsed;
use gosyntax::scanner::{Adjusted, adjusted};
use gounicode::lossy;

/// One file of a package: its name, its text and what the parser made
/// of the text.
#[derive(Clone, Copy, Debug)]
pub struct Source<'a> {
    /// The name of the file, as the errors show it.
    pub name: &'a str,
    /// The text.
    pub src: &'a [u8],
    /// The tree and the line tables of the text.
    pub parsed: &'a Parsed,
}

/// The files of a package in one row of positions, as Go's `FileSet`
/// has them.
///
/// A tree's positions start at 1 in every file. The checker compares
/// positions across files and keeps one in each object, so it moves
/// the positions of each file behind those of the file before it,
/// with one position between two files as in Go.
#[derive(Debug)]
pub struct Files<'a> {
    /// The files, in the order given.
    sources: &'a [Source<'a>],
    /// What is added to a position of each file.
    shifts: Vec<u32>,
}

impl<'a> Files<'a> {
    /// The row of the files `sources`.
    pub fn new(sources: &'a [Source<'a>]) -> Self {
        let mut next = 0_u32;
        let shifts = sources.iter().map(|source| {
            let shift = next;
            next = next.saturating_add(size(source)).saturating_add(1);
            shift
        });
        Self {
            sources,
            shifts: shifts.collect(),
        }
    }

    /// The file `file`.
    pub fn get(&self, file: usize) -> Option<&Source<'a>> {
        self.sources.get(file)
    }

    /// How many files there are.
    pub const fn len(&self) -> usize {
        self.sources.len()
    }

    /// The position `pos` of the tree of `file` in the row.
    pub fn lift(&self, file: usize, pos: Pos) -> Pos {
        match self.shifts.get(file) {
            Some(&shift) if pos.is_valid() => pos.plus(shift),
            Some(_) | None => Pos::NONE,
        }
    }

    /// The first position of `file` and the one after its last byte:
    /// Go's `File.Base` and `File.End`.
    pub fn extent(&self, file: usize) -> [Pos; 2] {
        let start = self.lift(file, Pos::at(0));
        let bytes = self.get(file).map_or(0, size);
        [start, start.plus(bytes)]
    }

    /// The file that the position `pos` of the row is in, and the
    /// offset in its text.
    pub fn locate(&self, pos: Pos) -> Option<(usize, u32)> {
        let at = u32::try_from(pos.offset()).ok()?;
        if !pos.is_valid() {
            return None;
        }
        let file = self.shifts.partition_point(|&shift| shift <= at);
        let file = file.checked_sub(1)?;
        let offset = at.checked_sub(*self.shifts.get(file)?)?;
        (offset <= size(self.get(file)?)).then_some((file, offset))
    }

    /// The line of the position after the line directives, as the
    /// `Line` of Go's `FileSet.Position`, and 0 for none.
    pub fn line(&self, pos: Pos) -> u32 {
        self.adjusted(pos).map_or(0, |(_, at)| at.line)
    }

    /// The file of the position and the place in it after the line
    /// directives.
    fn adjusted(&self, pos: Pos) -> Option<(&Source<'a>, Adjusted)> {
        let (file, offset) = self.locate(pos)?;
        let source = self.get(file)?;
        let parsed = source.parsed;
        Some((source, adjusted(&parsed.lines, &parsed.directives, offset)))
    }

    /// The position as Go writes it in a message: the file, the line
    /// and the column after the line directives, as the `String` of
    /// Go's `FileSet.Position`.
    pub fn position(&self, pos: Pos) -> String {
        let Some((source, at)) = self.adjusted(pos) else {
            return "-".to_owned();
        };
        let name = at.file.map_or_else(
            || source.name.to_owned(),
            |written| named(source.name, &lossy(written.text(source.src))),
        );
        let colon = if name.is_empty() { "" } else { ":" };
        if at.column == 0 {
            format!("{name}{colon}{}", at.line)
        } else {
            format!("{name}{colon}{}:{}", at.line, at.column)
        }
    }
}

/// How many bytes the text of `source` has.
fn size(source: &Source<'_>) -> u32 {
    u32::try_from(source.src.len()).unwrap_or(u32::MAX)
}

/// The file name that a line directive in the file `file` gives by
/// writing `written`: Go's scanner cleans it and reads a relative name
/// from the directory of the file. A directive that writes no name
/// and no column gives the empty name.
fn named(file: &str, written: &str) -> String {
    let name = clean(written);
    if written.is_empty() {
        String::new()
    } else if is_abs(&name) {
        name
    } else {
        join(&dir(file), &name)
    }
}
