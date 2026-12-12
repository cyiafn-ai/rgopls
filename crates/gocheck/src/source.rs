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
/// with one position between two files as in Go. The first file
/// stands behind the files of the packages that were checked into
/// the store before, so that a position names one file of one
/// package.
#[derive(Debug)]
pub struct Files<'a> {
    /// The files, in the order given.
    sources: &'a [Source<'a>],
    /// What is added to a position of each file.
    shifts: Vec<u32>,
    /// What would be added to a position of one more file.
    end: u32,
}

impl<'a> Files<'a> {
    /// The row of the files `sources`, the first of which stands
    /// `base` positions into the row.
    pub fn new(sources: &'a [Source<'a>], base: u32) -> Self {
        let mut shifts = Vec::with_capacity(sources.len());
        let mut end = base;
        for source in sources {
            shifts.push(end);
            end = end.saturating_add(size(source)).saturating_add(1);
        }
        Self {
            sources,
            shifts,
            end,
        }
    }

    /// How far into the row the first file stands.
    pub fn base(&self) -> u32 {
        self.shifts.first().copied().unwrap_or(self.end)
    }

    /// How far into the row the file after the last one would stand.
    pub const fn end(&self) -> u32 {
        self.end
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
        let name = file_name(source, &at);
        let colon = if name.is_empty() { "" } else { ":" };
        if at.column == 0 {
            format!("{name}{colon}{}", at.line)
        } else {
            format!("{name}{colon}{}:{}", at.line, at.column)
        }
    }
}

impl Files<'_> {
    /// The directory of the file that the position `pos` is in, by
    /// its name after the line directives, and `.` for no position
    /// and for a name without a directory: Go's `dir` of the
    /// `Filename` of a position, where a file's imports are looked
    /// for.
    pub fn dir(&self, pos: Pos) -> String {
        let name = self
            .adjusted(pos)
            .map(|(source, at)| file_name(source, &at));
        let name = name.unwrap_or_default();
        match name.rfind(['/', '\\']) {
            Some(end) if end > 0 => name.get(..end).unwrap_or(".").to_owned(),
            Some(_) | None => ".".to_owned(),
        }
    }
}

/// The name of the file `source` at the place `at` in it: its own, or
/// the one that a line directive gives.
fn file_name(source: &Source<'_>, at: &Adjusted) -> String {
    at.file.map_or_else(
        || source.name.to_owned(),
        |written| named(source.name, &lossy(written.text(source.src))),
    )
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
