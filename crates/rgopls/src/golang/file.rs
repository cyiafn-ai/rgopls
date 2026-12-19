//! A Go file as the answers read it: gopls's `parsego.File`.

use std::borrow::Cow;
use std::sync::OnceLock;

use gosyntax::ast::{ImportSpec, Pos, Tree};
use gosyntax::literal::unquote_bytes;
use gosyntax::parser::Parsed;
use gosyntax::scanner::{Error, adjusted_error};
use protocol::{Lines, MapError, Mapper, Position, Range};

use super::mend::{self, Mended, Text};
use super::wsymbol::{self, Symbol};

/// A Go file: its text, its tree, and the places of the text as an
/// editor names them. It owns them all, so that one parse can be kept
/// and shared by every answer about the same text.
///
/// Where the file has a syntax error, the text and the tree are what
/// gopls makes of them: [`mend::parse`] may have added to the text, and
/// then the places are those of the text with the additions, as in gopls.
#[derive(Debug)]
pub struct File {
    /// The text as the editor or the disk gave it.
    given: Vec<u8>,
    /// Where the lines of the text start, as editors count them: of
    /// the text with gopls's additions where it has any.
    lines: Lines,
    /// The tree, the syntax errors, the scanner's tables, and the
    /// text with gopls's additions where it has any.
    mended: Mended,
    /// The workspace symbols of the file, found at the first workspace
    /// symbol request that reads it: gopls keeps them in its file cache.
    symbols: OnceLock<Vec<Symbol>>,
}

impl File {
    /// The imports of the file that have a name other than `_`: the import
    /// path and the name, as x/tools' `FileQualifier` gathers them.
    #[must_use]
    pub fn renamed(&self) -> Vec<(String, String)> {
        let (tree, src) = (self.tree(), self.src());
        let named = |spec: &ImportSpec| {
            let name = tree.get(spec.name?).name(src);
            let path = tree.get(spec.path).value(src);
            // A path that is no string literal is the empty path there,
            // which no package has.
            let path = unquote_bytes(&path).ok()?;
            (name != b"_").then(|| {
                let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
                (text(&path), text(name))
            })
        };
        tree.all::<ImportSpec>().iter().filter_map(named).collect()
    }

    /// Parses `src` as gopls parses a file for an answer.
    #[must_use]
    pub fn parse(src: &[u8]) -> Self {
        Self::mapped(Cow::Borrowed(src), None)
    }

    /// [`Self::parse`] for the text `given`, whose lines start as
    /// `lines` says where that is known: for an open file, of which
    /// the server keeps them.
    #[must_use]
    pub fn mapped(given: Cow<'_, [u8]>, lines: Option<&Lines>) -> Self {
        let mended = mend::parse(&given);
        let lines = match (&mended.src, lines) {
            (Some(added), _) => Lines::of(added),
            (None, Some(known)) => known.clone(),
            (None, None) => Lines::of(&given),
        };
        Self {
            given: given.into_owned(),
            lines,
            mended,
            symbols: OnceLock::new(),
        }
    }

    /// The workspace symbols of the file, by [`wsymbol::of_file`] the
    /// first time they are asked for.
    pub fn workspace_symbols(&self) -> &[Symbol] {
        self.symbols.get_or_init(|| wsymbol::of_file(self))
    }

    /// The text, with gopls's additions where it has any.
    #[must_use]
    pub fn src(&self) -> &[u8] {
        self.mended.src.as_deref().unwrap_or(&self.given)
    }

    /// The text as the editor or the disk gave it, before gopls added
    /// to it: what gopls formats when the file has a syntax error.
    #[must_use]
    pub fn given(&self) -> &[u8] {
        &self.given
    }

    /// The tree, mended where the file has a syntax error.
    #[must_use]
    pub const fn tree(&self) -> &Tree {
        &self.mended.parsed.tree
    }

    /// The tree with the scanner's tables of the text, as the type
    /// checker reads a file.
    #[must_use]
    pub const fn parsed(&self) -> &Parsed {
        &self.mended.parsed
    }

    /// The syntax errors of the text as it was given, in the order of
    /// Go's sorted `scanner.ErrorList`: gopls's `ParseErr`.
    #[must_use]
    pub fn errors(&self) -> &[Error] {
        &self.mended.errors
    }

    /// Whether Go places the first syntax error of the text in a file
    /// that a line directive names, which is where gopls then looks
    /// for the place of the error: Go's `Position.Filename` for it is
    /// not the name of this file.
    #[must_use]
    pub fn displaced(&self) -> bool {
        let Some(first) = self.mended.errors.first() else {
            return false;
        };
        let mut directives = self.mended.parsed.directives.iter();
        if !directives.any(|directive| directive.file.is_some()) {
            return false;
        }
        // The tables of the text as it was given, which the errors
        // are of.
        let given = mend::full(&self.given);
        let at = adjusted_error(&self.given, &given.lines, &given.directives, first);
        at.file.is_some()
    }

    /// Whether the file has a syntax error.
    #[must_use]
    pub const fn broken(&self) -> bool {
        !self.mended.errors.is_empty()
    }

    /// Whether gopls changed the text ten times and logged the last
    /// change, which nothing here does yet.
    #[must_use]
    pub const fn stuck(&self) -> bool {
        self.mended.stuck
    }

    /// The positions of the text as gopls reads them.
    #[must_use]
    pub fn text(&self) -> Text<'_> {
        Text {
            src: self.src(),
            lines: &self.mended.parsed.lines,
        }
    }

    /// The file as Go's printer reads it with the file set of the
    /// file: the text, the tree and where its lines start.
    #[must_use]
    pub fn source(&self) -> gofmt::Source<'_> {
        gofmt::Source {
            src: self.src(),
            tree: self.tree(),
            lines: &self.mended.parsed.lines,
        }
    }

    /// The line of `pos` from 1: gopls's `safetoken.Line`, which
    /// counts the lines of the text and reads no `//line` comment.
    #[must_use]
    pub fn line(&self, pos: Pos) -> usize {
        self.text().line(pos)
    }

    /// Where line `line` starts, counted from 1: Go's
    /// `File.LineStart`. Go panics for a line the file does not have,
    /// and here there is no answer.
    #[must_use]
    pub fn line_start(&self, line: usize) -> Option<Pos> {
        self.text().line_start(line)
    }

    /// How an editor names the places of the text.
    #[must_use]
    pub fn mapper(&self) -> Mapper<'_> {
        Mapper::with_lines(self.src(), &self.lines)
    }

    /// Where the selection `selection` starts and ends in the text, as
    /// gopls's `RangePos` gives it.
    ///
    /// # Errors
    ///
    /// gopls's, when the selection is not in the file.
    pub fn positions(&self, selection: Range) -> Result<(Pos, Pos), MapError> {
        let (start, end) = self.mapper().range_offsets(selection)?;
        let pos = |offset: usize| Pos::at(u32::try_from(offset).unwrap_or(u32::MAX));
        Ok((pos(start), pos(end)))
    }

    /// The range from `start` up to `end` as an editor names it, or
    /// nothing where gopls's `PosRange` fails: a position that is not
    /// in the file, or an end before the start.
    #[must_use]
    pub fn range(&self, start: Pos, end: Pos) -> Option<Range> {
        let (start, end) = (self.offset(start)?, self.offset(end)?);
        self.mapper().offset_range(start, end).ok()
    }

    /// The range from `start` up to `end` of the text that was checked,
    /// named in the text as given: gopls's `PosRange` with a mapper of
    /// the content of the file, as the edits of a fix are mapped.
    #[must_use]
    pub fn given_range(&self, start: Pos, end: Pos) -> Option<Range> {
        let (start, end) = (self.offset(start)?, self.offset(end)?);
        Mapper::new(self.given()).offset_range(start, end).ok()
    }

    /// The offset of the place an editor names `position`: gopls's
    /// `Mapper.PositionOffset`.
    ///
    /// # Errors
    ///
    /// gopls's, when the file has no such place.
    pub fn offset_of(&self, position: Position) -> Result<usize, MapError> {
        self.mapper().position_offset(position)
    }

    /// The offset of `pos`: gopls's `safetoken.Offset`, which takes a
    /// position one byte past the end of the file for the end.
    fn offset(&self, pos: Pos) -> Option<usize> {
        let (offset, len) = (pos.offset(), self.src().len());
        if !pos.is_valid() || offset > len + 1 {
            return None;
        }
        Some(offset.min(len))
    }
}
