//! What a Go file says before its first declaration that is no import:
//! its package, its imports, the `#cgo` lines of `import "C"`, and the
//! patterns of its `//go:embed` lines.
//!
//! This is the second half of Go's `readGoInfo`: the parser reads the
//! start of the file that `read.rs` cut out, and for a file that imports
//! `embed` the scanner reads the whole file for `//go:embed` comments.

use gosyntax::ast::{Comment, CommentGroup, Decl, Directive, Id, Spec, SpecId, Tree};
use gosyntax::literal::{is_print, unquote_bytes};
use gosyntax::parser::{Mode, Parsed, parse_file};
use gosyntax::scanner::{
    self, Adjusted, LineDirective, Scanner, adjusted, adjusted_error, strip_carriage_returns,
};
use gosyntax::token::Token;
use gounicode::{lossy, trim_space};

use super::importcomment;
use super::read::{GoHeader, go_header};

/// Where something is in a file, as Go reports it: after the `//line`
/// directives of the file are applied.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// The file name a `//line` directive gives, as written. It is `None`
    /// for the file itself.
    pub file: Option<Box<str>>,
    /// The line, from 1.
    pub line: u32,
    /// The column in bytes, from 1, or 0 where a directive gives none.
    pub column: u32,
}

/// A text of a file and where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Located {
    /// The text: an import path, an embed pattern or an error message.
    pub text: Box<str>,
    /// Where it is.
    pub place: Place,
}

/// What is wrong with the start of a Go file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Wrong {
    /// Nothing.
    #[default]
    Nothing,
    /// The parser's errors. There is at least one. Their order is not
    /// Go's yet: Go sorts them by file name first, which only the
    /// directory gives.
    Syntax(Vec<Located>),
    /// An import path that is no path, and Go's message for it.
    ImportPath(Located),
}

/// What the module loader's reader makes of the imports of a Go file.
///
/// The `go` command finds the imports of a file twice: with the parser
/// for the package, and before that with a reader that knows less of Go
/// for the modules the package needs. The reader takes every string of
/// the import declarations as far as it can follow them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Raw {
    /// The strings of the import declarations, unquoted, in source
    /// order. One may be no import path, and no UTF-8.
    pub paths: Vec<Box<[u8]>>,
    /// Whether one of them is written `"C"`.
    pub imports_c: bool,
    /// Whether the reader refuses the file for a NUL byte that the
    /// parser does not get to.
    pub nul: bool,
}

impl Raw {
    /// What the reader takes the Go file `source` to import, whatever
    /// build the file is for: Go's `ReadImports` as the module loader
    /// calls it for a file named on a command line. There is `None`
    /// for a file it refuses, which is one with a NUL byte where the
    /// reader gets to it.
    #[must_use]
    pub fn read(source: &[u8]) -> Option<Self> {
        let header = go_header(source).ok()?;
        Some(Self::of(&header)).filter(|raw| !raw.nul)
    }

    fn of(header: &GoHeader<'_>) -> Self {
        let unquoted = |literal: &&[u8]| unquote_bytes(literal).ok().map(Box::from);
        Self {
            paths: header.strings.iter().filter_map(unquoted).collect(),
            imports_c: header.strings.contains(&&b"\"C\""[..]),
            nul: header.nul_follows,
        }
    }

    /// Whether the parser found the same in `file`.
    fn is_plain(&self, file: &GoFile) -> bool {
        let parsed = || file.imports.iter().map(|import| import.text.as_bytes());
        !self.nul
            && self.imports_c == file.imports_c()
            && self.paths.iter().map(AsRef::as_ref).eq(parsed())
    }
}

/// What a Go file says before its first declaration that is no import.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GoFile {
    /// The name in the package clause. A file the parser gives up on has
    /// none, and where the clause lacks a name it is `_`.
    pub package: Box<str>,
    /// What is wrong with the file. A file with something wrong has no
    /// imports, patterns or `#cgo` lines here.
    pub wrong: Wrong,
    /// The import paths, in source order, each as often as it is there.
    pub imports: Vec<Located>,
    /// The patterns of the `//go:embed` lines of a file that imports
    /// `embed`, in source order.
    pub embeds: Vec<Located>,
    /// The `#cgo` lines in the comments above the imports of `C`, in
    /// source order, with the white space they start with.
    pub cgo: Vec<Box<str>>,
    /// What the module loader's reader makes of the imports, where that
    /// is not what `imports` has.
    pub raw: Option<Box<Raw>>,
    /// The comments above the package clause that start with
    /// `//go:debug`, in source order, as Go's `Comment.Text` has them.
    pub debug_lines: Vec<Located>,
    /// What follows `import` in a comment on the line of the package
    /// clause, as written: the import comment, which `go/build` reads
    /// for the `go` command outside modules.
    pub import_comment: Option<Box<[u8]>>,
}

/// The tables that turn an offset in a source into a [`Place`].
struct Places<'a> {
    source: &'a [u8],
    lines: &'a [u32],
    directives: &'a [LineDirective],
}

impl Place {
    /// The place `at` of the source `source`, with the file name that a
    /// `//line` directive gives.
    #[must_use]
    pub fn adjusted(source: &[u8], at: Adjusted) -> Self {
        Self {
            file: at.file.map(|name| lossy(name.text(source)).into()),
            line: at.line,
            column: at.column,
        }
    }
}

impl Places<'_> {
    fn place(&self, at: Adjusted) -> Place {
        Place::adjusted(self.source, at)
    }

    fn at(&self, offset: usize) -> Place {
        let offset = u32::try_from(offset).unwrap_or(u32::MAX);
        self.place(adjusted(self.lines, self.directives, offset))
    }

    /// The comments above the package clause of the file that `tree`
    /// is which start with `//go:debug`.
    fn debug_lines(&self, tree: &Tree) -> Vec<Located> {
        let above = tree.all::<Comment>().iter();
        let above = above.take_while(|comment| comment.slash < tree.file().package_pos);
        let mut found = Vec::new();
        for comment in above {
            let offset = comment.slash.offset();
            // Most comments are no directive, which the third byte
            // shows unless Go takes carriage returns out of the comment:
            // looking at each in full was a quarter of a percent of a
            // listing.
            let third = self.source.get(offset.saturating_add(2));
            if comment.carriage_returns == 0 && third != Some(&b'g') {
                continue;
            }
            let text = comment.text(self.source);
            if text.starts_with(b"//go:debug") {
                found.push(Located {
                    text: lossy(&text).into(),
                    place: self.at(offset),
                });
            }
        }
        found
    }

    /// Where Go reports `error`.
    fn of(&self, error: &scanner::Error) -> Place {
        self.place(adjusted_error(
            self.source,
            self.lines,
            self.directives,
            error,
        ))
    }
}

/// Whether `ch` is a graphic character that no import path may have.
const fn is_illegal(ch: char) -> bool {
    matches!(
        ch,
        '!' | '"'
            | '#'
            | '$'
            | '%'
            | '&'
            | '\''
            | '('
            | ')'
            | '*'
            | ','
            | ':'
            | ';'
            | '<'
            | '='
            | '>'
            | '?'
            | '['
            | '\\'
            | ']'
            | '^'
            | '{'
            | '|'
            | '}'
            | '`'
            | '\u{fffd}'
    )
}

/// Whether `path` can be imported: Go's `isValidImport`.
fn is_valid_import(path: &[u8]) -> bool {
    !path.is_empty()
        && lossy(path)
            .chars()
            .all(|ch| ch != ' ' && is_print(ch) && !is_illegal(ch))
}

/// Whether `line` of a comment is a `#cgo` directive.
pub fn is_cgo_line(line: &[u8]) -> bool {
    trim_space(line)
        .strip_prefix(b"#cgo")
        .is_some_and(|rest| rest.starts_with(b" ") || rest.starts_with(b"\t"))
}

/// The file being read, and what was found in it so far.
struct Reading<'a> {
    parsed: &'a Parsed,
    places: Places<'a>,
    found: GoFile,
    imports_embed: bool,
}

impl Reading<'_> {
    const fn tree(&self) -> &Tree {
        &self.parsed.tree
    }

    /// Reads one import spec, whose comment is `doc`. An error is the
    /// message for a path that is no import path.
    fn import(&mut self, spec: SpecId, doc: Option<Id<CommentGroup>>) -> Result<(), Located> {
        let Spec::Import(import) = spec.kind() else {
            return Ok(());
        };
        let import = self.tree().get(import);
        let literal = self.tree().get(import.path).value(self.places.source);
        let path = unquote_bytes(&literal).unwrap_or_default();
        // Go's `ImportSpec.Pos`: the name, or the path without one.
        let pos = import.name.map_or_else(
            || self.tree().get(import.path).pos,
            |name| self.tree().get(name).pos,
        );
        let place = self.places.at(pos.offset());
        if !is_valid_import(&path) {
            let text = format!("invalid import path: {}", lossy(&path));
            return Err(Located {
                text: text.into(),
                place,
            });
        }
        self.imports_embed |= *path == *b"embed";
        if *path == *b"C"
            && let Some(doc) = import.doc.or(doc)
        {
            let text = self.tree().get(doc).text(self.tree(), self.places.source);
            let lines = text.split(|&byte| byte == b'\n');
            let cgo = lines.filter(|line| is_cgo_line(line));
            self.found.cgo.extend(cgo.map(|line| lossy(line).into()));
        }
        self.found.imports.push(Located {
            text: lossy(&path).into(),
            place,
        });
        Ok(())
    }

    /// Reads the import declarations.
    fn imports(&mut self) -> Result<(), Located> {
        let tree = self.tree();
        let decls = tree.list(tree.file().decls).to_vec();
        for decl in decls {
            let Decl::Gen(decl) = decl.kind() else {
                continue;
            };
            let decl = self.tree().get(decl);
            let specs = self.tree().list(decl.specs).to_vec();
            // The comment of a declaration is that of its only spec.
            let doc = decl.doc.filter(|_| specs.len() == 1);
            for spec in specs {
                self.import(spec, doc)?;
            }
        }
        Ok(())
    }
}

/// The patterns of the `//go:embed` comments of `source`, which is a
/// whole file without its byte order mark.
///
/// A line that Go's compiler will refuse, such as one with a string that
/// does not end, has no patterns here: Go lists what it can.
fn embeds(source: &[u8]) -> Vec<Located> {
    let mut found = Vec::new();
    let mut scanner = Scanner::new(source, scanner::Mode::ScanComments);
    loop {
        let lexeme = scanner.scan();
        if lexeme.token == Token::Eof {
            return found;
        }
        if lexeme.token != Token::Comment {
            continue;
        }
        // Go looks at a comment without its carriage returns.
        let text = strip_carriage_returns(scanner.text(lexeme));
        if !text.starts_with(b"//go:embed") {
            continue;
        }
        let directive = Directive::parse(&text).filter(|directive| *directive.name == *b"embed");
        let Some(args) = directive.and_then(|directive| directive.parse_args()) else {
            continue;
        };
        let places = Places {
            source,
            lines: scanner.lines(),
            directives: scanner.directives(),
        };
        let start = usize::try_from(lexeme.pos).unwrap_or(usize::MAX);
        found.extend(args.iter().map(|arg| Located {
            text: lossy(&arg.arg).into(),
            place: places.at(start.saturating_add(arg.offset)),
        }));
    }
}

impl GoFile {
    /// Reads a Go file. `source` is the whole file without its byte order
    /// mark, and `header` what the reader made of its start. The import
    /// comment is looked for where `comments` says so.
    pub(crate) fn read(source: &[u8], header: &GoHeader<'_>, comments: bool) -> Self {
        let mut file = Self::parse(source, header.text);
        if comments {
            file.import_comment = importcomment::find(header.text).map(Box::from);
        }
        if !file.is_written_plainly(header) {
            let raw = Raw::of(header);
            file.raw = (!raw.is_plain(&file)).then(|| Box::new(raw));
        }
        file
    }

    /// Whether the strings the reader found are the imports of this file
    /// written in the common way, `"path"`, with nothing after them that
    /// the reader minds. It is the quick way to know that the reader and
    /// the parser agree, without unquoting anything: an import path has
    /// no backslash, so such a string stands for itself.
    fn is_written_plainly(&self, header: &GoHeader<'_>) -> bool {
        let common = |(literal, import): (&&[u8], &Located)| {
            let quoted = literal.strip_prefix(b"\"");
            quoted.and_then(|rest| rest.strip_suffix(b"\"")) == Some(import.text.as_bytes())
        };
        !header.nul_follows
            && header.strings.len() == self.imports.len()
            && header.strings.iter().zip(&self.imports).all(common)
    }

    /// Whether the parser found an import of `C`.
    #[must_use]
    pub fn imports_c(&self) -> bool {
        self.imports.iter().any(|import| *import.text == *"C")
    }

    /// Whether the module loader's reader refuses the file for a NUL
    /// byte that the parser does not get to.
    #[must_use]
    pub fn loader_refuses(&self) -> bool {
        self.raw.as_ref().is_some_and(|raw| raw.nul)
    }

    /// Whether the module loader's reader finds an import written `"C"`.
    #[must_use]
    pub fn loader_sees_c(&self) -> bool {
        let raw = self.raw.as_ref();
        raw.map_or_else(|| self.imports_c(), |raw| raw.imports_c)
    }

    /// The strings the module loader's reader takes for the imports.
    pub fn loader_paths(&self) -> impl Iterator<Item = &[u8]> {
        let raw = self.raw.as_deref();
        let own = raw.into_iter().flat_map(|raw| &raw.paths);
        let parsed = self.imports.iter().filter(move |_| raw.is_none());
        own.map(AsRef::as_ref)
            .chain(parsed.map(|import| import.text.as_bytes()))
    }

    /// What the parser makes of `header`, the start of the file `source`.
    fn parse(source: &[u8], header: &[u8]) -> Self {
        let parsed = parse_file(header, Mode::IMPORTS_ONLY | Mode::PARSE_COMMENTS);
        let tree = &parsed.tree;
        let name = tree.file().name.map(|name| tree.get(name).name(header));
        let places = Places {
            source: header,
            lines: &parsed.lines,
            directives: &parsed.directives,
        };
        let package: Box<str> = lossy(name.unwrap_or_default()).into();
        if !parsed.errors.is_empty() {
            let located = |error: &scanner::Error| Located {
                text: error.message.as_str().into(),
                place: places.of(error),
            };
            return Self {
                package,
                wrong: Wrong::Syntax(parsed.errors.iter().map(located).collect()),
                ..Self::default()
            };
        }
        let debug_lines = places.debug_lines(tree);
        let mut reading = Reading {
            parsed: &parsed,
            places,
            found: Self {
                package,
                debug_lines,
                ..Self::default()
            },
            imports_embed: false,
        };
        if let Err(wrong) = reading.imports() {
            return Self {
                package: reading.found.package,
                wrong: Wrong::ImportPath(wrong),
                ..Self::default()
            };
        }
        if reading.imports_embed {
            reading.found.embeds = embeds(source);
        }
        reading.found
    }
}
