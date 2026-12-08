//! The build constraints at the top of a file.

use buildconstraint::{Expr, ParseError};
use gounicode::trim_space;

use super::list::Kind;
use super::read::{self, GoHeader, ReadFault};

/// Why the top of a file cannot be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unread {
    /// The file cannot be opened. The text is Go's, such as
    /// `open /d/x.go: permission denied`.
    Open(Box<str>),
    /// It is no regular file, such as a link to nothing, and cannot be
    /// opened. The text is Go's.
    Irregular(Box<str>),
    /// It has a NUL byte before the end of what Go reads of it.
    Nul,
    /// It is no Go file and a comment at its top is cut off, or a `/`
    /// there starts no comment.
    Syntax,
    /// It has two `//go:build` lines.
    MultipleGoBuild {
        /// Whether it is a Go file that does not start as one and has a
        /// NUL byte after that place: the module loader's reader stops
        /// there before it looks at the lines.
        nul_follows: bool,
    },
}

/// Why the reader stopped, as the reason a file is unread.
const fn unread(fault: ReadFault) -> Unread {
    match fault {
        ReadFault::Nul => Unread::Nul,
        ReadFault::Syntax => Unread::Syntax,
    }
}

impl Unread {
    /// Go's error for the file `name` of the directory `dir`.
    #[must_use]
    pub fn message(&self, dir: &str, name: &str) -> String {
        match self {
            Self::Open(text) | Self::Irregular(text) => text.to_string(),
            Self::Nul => format!("read {}: {}", gopath::join(dir, name), ReadFault::Nul),
            Self::Syntax => format!("read {}: {}", gopath::join(dir, name), ReadFault::Syntax),
            Self::MultipleGoBuild { .. } => format!("{name}: multiple //go:build comments"),
        }
    }
}

/// Why a file cannot be judged for a build.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unmatched {
    /// Its top cannot be read.
    Unread(Unread),
    /// Its `//go:build` line is wrong.
    GoBuild(ParseError),
}

impl Unmatched {
    /// Go's error for the file `name` of the directory `dir`.
    #[must_use]
    pub fn message(&self, dir: &str, name: &str) -> String {
        match self {
            Self::Unread(unread) => unread.message(dir, name),
            Self::GoBuild(wrong) => wrong_go_build(name, wrong),
        }
    }
}

/// Go's error for the file `name` with a `//go:build` line that is wrong.
pub fn wrong_go_build(name: &str, wrong: &ParseError) -> String {
    format!("{name}: parsing //go:build line: {wrong}")
}

/// The leading comments of a file, as far as build constraints may be
/// in them: what Go's `parseFileHeader` finds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Leading<'a> {
    /// The lines up to the last blank line before the first line that is
    /// not a `//` comment. Old `// +build` lines count only here.
    pub lines: &'a [u8],
    /// The `//go:build` line without the space around it. It may also
    /// come after `lines`.
    pub go_build: Option<&'a [u8]>,
    /// Whether a line is `//go:binary-only-package`.
    pub binary_only: bool,
}

impl<'a> Leading<'a> {
    /// The `// +build` lines that count, each without the space around
    /// it.
    pub fn plus_build(&self) -> impl Iterator<Item = &'a [u8]> + use<'a> {
        let lines = self.lines.split(|&byte| byte == b'\n').map(trim_space);
        lines.filter(|line| buildconstraint::is_plus_build(line))
    }
}

/// What is left of a line after the comments it starts with.
enum Rest {
    /// Nothing: the line is comments, or the start of one that goes on.
    Comment,
    /// Something that is not a comment, which ends the top of the file.
    Code,
}

/// Reads the comments that `line` starts with. `in_block` says whether a
/// `/*` comment is open, before and after.
fn skip_comments(mut line: &[u8], in_block: &mut bool) -> Rest {
    while !line.is_empty() {
        if *in_block {
            let Some(end) = line.windows(2).position(|pair| pair == b"*/") else {
                return Rest::Comment;
            };
            *in_block = false;
            line = trim_space(line.get(end + 2..).unwrap_or_default());
        } else if line.starts_with(b"//") {
            return Rest::Comment;
        } else if let Some(rest) = line.strip_prefix(b"/*") {
            *in_block = true;
            line = trim_space(rest);
        } else {
            return Rest::Code;
        }
    }
    Rest::Comment
}

/// Whether `line`, trimmed, is a `//go:build` line. Unlike
/// [`buildconstraint::is_go_build`] it takes one that ends in a carriage
/// return or other space.
fn is_go_build_comment(line: &[u8]) -> bool {
    let Some(rest) = line.strip_prefix(b"//go:build") else {
        return false;
    };
    rest.is_empty() || trim_space(rest).len() < rest.len()
}

/// Finds the leading comments of `content`: Go's `parseFileHeader`.
/// gopls runs it on a whole file to see whether an edit changed the
/// build constraints.
///
/// # Errors
///
/// When there are two `//go:build` lines.
pub fn leading(content: &[u8]) -> Result<Leading<'_>, Unread> {
    let mut top = Leading {
        lines: b"",
        go_build: None,
        binary_only: false,
    };
    // Whether a line that is not blank and no `//` comment was seen.
    let mut ended = false;
    let mut in_block = false;
    let mut rest = content;
    while !rest.is_empty() {
        let line_end = rest.iter().position(|&byte| byte == b'\n');
        let (line, after) = line_end.map_or((rest, &[][..]), |end| {
            (
                rest.get(..end).unwrap_or_default(),
                rest.get(end + 1..).unwrap_or_default(),
            )
        });
        rest = after;
        let line = trim_space(line);
        if line.is_empty() && !ended {
            top.lines = content
                .get(..content.len() - rest.len())
                .unwrap_or_default();
            continue;
        }
        ended |= !line.starts_with(b"//");
        if !in_block && is_go_build_comment(line) {
            if top.go_build.is_some() {
                return Err(Unread::MultipleGoBuild { nul_follows: false });
            }
            top.go_build = Some(line);
        }
        top.binary_only |= !in_block && line == b"//go:binary-only-package";
        if matches!(skip_comments(line, &mut in_block), Rest::Code) {
            break;
        }
    }
    Ok(top)
}

/// What the top of a file says about the builds it is for, before any
/// build is known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Header {
    /// What must hold for the file to be built, `None` for a file that
    /// every build takes, or what is wrong with its `//go:build` line.
    ///
    /// A `//go:build` line decides alone. Without one, it is every
    /// `// +build` line in the leading comments that are followed by a
    /// blank line, and a wrong one of those is passed over.
    pub constraint: Result<Option<Expr>, ParseError>,
    /// Whether the file has the line `//go:binary-only-package`.
    pub binary_only: bool,
}

impl Header {
    /// Reads the constraint lines of `head`, the start of a source file
    /// as `head` cuts it out: Go's `parseFileHeader` and the reading
    /// half of `shouldBuild`.
    ///
    /// # Errors
    ///
    /// When there are two `//go:build` lines.
    pub fn read(head: &[u8]) -> Result<Self, Unread> {
        let top = leading(head)?;
        let constraint = top.go_build.map_or_else(
            || Ok(plus_build(&top)),
            |line| buildconstraint::parse(line).map(Some),
        );
        Ok(Self {
            constraint,
            binary_only: top.binary_only,
        })
    }
}

/// The white space and comments that `source` starts with: what Go reads
/// of a source that is not Go.
///
/// # Errors
///
/// When they have a NUL byte or are cut off.
pub fn comments(source: &[u8]) -> Result<&[u8], Unread> {
    read::comments(source).map_err(unread)
}

/// What Go reads of the Go file `source`: the package clause and the
/// imports.
///
/// # Errors
///
/// When that part has a NUL byte.
pub fn go_header(source: &[u8]) -> Result<GoHeader<'_>, Unread> {
    read::go_header(source).map_err(unread)
}

/// How much of the file `source` of kind `kind` Go reads to judge it.
///
/// # Errors
///
/// As [`comments`] and [`go_header`].
pub fn head(kind: Kind, source: &[u8]) -> Result<&[u8], Unread> {
    if kind == Kind::Go {
        go_header(source).map(|header| header.text)
    } else {
        comments(source)
    }
}

/// What the `// +build` lines of `top` ask for together.
fn plus_build(top: &Leading<'_>) -> Option<Expr> {
    top.plus_build()
        .filter_map(|line| buildconstraint::parse(line).ok())
        .reduce(|all, next| all.and(&next))
}
