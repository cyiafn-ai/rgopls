//! What the checker and the parser found wrong with a package, as the
//! editor is told of it: gopls's `typeErrorsToDiagnostics` and
//! `parseErrorDiagnostics`.

use gocheck::{Checked, Code, Error};
use gosyntax::scanner::{Mode, Scanner, literal_text, strip_carriage_returns};
use gosyntax::token::Token;
use protocol::Range;

use crate::golang::File;
use crate::metadata::Uri;

/// Who found a finding.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finder {
    /// The parser: gopls's `ParseError`.
    Parser,
    /// The checker: gopls's `TypeError`.
    Checker,
}

/// Another place a finding is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Related {
    /// The file.
    pub uri: Uri,
    /// Where in the file.
    pub range: Range,
    /// What that place has to do with it.
    pub message: String,
}

/// One thing that is wrong with a file of a package.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    /// The file.
    pub uri: Uri,
    /// Where in the file.
    pub range: Range,
    /// Who found it.
    pub finder: Finder,
    /// The kind of error, when the checker names one.
    pub code: Option<Code>,
    /// What is wrong.
    pub message: String,
    /// The other places it is about.
    pub related: Vec<Related>,
}

/// The bytes that end what gopls takes for the operand at an error.
const ENDS: &[u8] = b" \n,():;[]+-*/";

/// How many bytes of `rest` gopls takes for the token that starts
/// there: up to where the token starts and then the text Go's scanner
/// gives for it, which is none for an operator.
fn token_width(rest: &[u8]) -> usize {
    let mut scanner = Scanner::new(rest, Mode::ScanComments);
    let lexeme = scanner.scan();
    let text = scanner.text(lexeme);
    let token = lexeme.token;
    let width = if token == Token::Semicolon {
        return 0;
    } else if token == Token::Comment {
        strip_carriage_returns(text).len()
    } else if token == Token::String {
        literal_text(text).len()
    } else if token.is_operator() || token == Token::Eof {
        0
    } else {
        text.len()
    };
    usize::try_from(lexeme.pos).map_or(0, |pos| pos + width)
}

/// Where an error that starts at the offset `start` of `src` ends when
/// the checker gave it no end: gopls's `typeErrorEndPos`, the token
/// there and what follows it up to a byte that may end an operand.
pub(super) fn end_of(src: &[u8], start: usize) -> usize {
    let Some(rest) = src.get(start..) else {
        return start;
    };
    let token = token_width(rest);
    let rest = rest.get(token..).unwrap_or_default();
    let operand = rest.iter().position(|byte| ENDS.contains(byte));
    start + token + operand.unwrap_or(0)
}

/// The files of a package after its check, in the row of positions
/// of the store.
#[derive(Debug)]
pub struct Sources<'a> {
    /// The URIs of the files.
    uris: &'a [Uri],
    /// The files, in the same order.
    files: &'a [File<'a>],
    /// Where the positions of each file start in the row.
    shifts: Vec<usize>,
}

impl<'a> Sources<'a> {
    /// The files `files` at `uris` of a package whose first file
    /// stands `base` positions into the row.
    pub fn new(uris: &'a [Uri], files: &'a [File<'a>], base: u32) -> Self {
        let mut shifts = Vec::with_capacity(files.len());
        let mut end = usize::try_from(base).unwrap_or(usize::MAX);
        for file in files {
            shifts.push(end);
            // One position lies between two files, as in Go.
            end = end.saturating_add(file.src().len()).saturating_add(1);
        }
        Self {
            uris,
            files,
            shifts,
        }
    }

    /// The file that the position at `at` of the row is in, and the
    /// offset in its text, which may be one past the end: Go's
    /// `FileSet.File`.
    fn locate(&self, at: usize) -> Option<(usize, usize)> {
        let file = self.shifts.partition_point(|&shift| shift <= at);
        let file = file.checked_sub(1)?;
        let offset = at.checked_sub(*self.shifts.get(file)?)?;
        (offset <= self.files.get(file)?.src().len()).then_some((file, offset))
    }

    /// The file and the range of the error `error` as the editor is
    /// told of them, or nothing where gopls says nothing of the
    /// error: one without a place, in a file of another package, or
    /// with an end outside its file. The second answer is whether the
    /// error keeps its code.
    fn place(&self, error: &Error) -> Option<(usize, Range, bool)> {
        let coded = error.start.is_valid() && error.end.is_valid();
        let (start, end) = if coded {
            (error.start, error.end)
        } else {
            (error.pos, error.pos)
        };
        if !start.is_valid() {
            return None;
        }
        let (file, from) = self.locate(start.offset())?;
        let source = self.files.get(file)?;
        let len = source.src().len();
        let to = if end == start {
            end_of(source.src(), from)
        } else {
            // gopls's `safetoken.Offset` takes the position after the
            // end of the file for the end.
            let shift = *self.shifts.get(file)?;
            let to = end.offset().checked_sub(shift)?;
            if to > len + 1 {
                return None;
            }
            to.min(len)
        };
        let range = source.mapper().offset_range(from, to).ok()?;
        Some((file, range, coded))
    }
}

/// What gopls adds to the words of an error for one of its further
/// parts, with the words `part` of that part.
fn with_part(first: &str, part: &str, related: bool) -> String {
    if related {
        format!("{first} (see details)")
    } else {
        format!("{first} (this error: {part})")
    }
}

/// The findings of one error of the checker and the parts that
/// follow it, `parts`, each of which is at a place of its own: the
/// first is the error, and the others point back to it.
fn batch(sources: &Sources<'_>, parts: &[&Error], related: bool, found: &mut Vec<Finding>) {
    let first = found.len();
    let Some(primary) = parts.first() else {
        return;
    };
    for (index, error) in parts.iter().enumerate() {
        let Some((file, range, coded)) = sources.place(error) else {
            continue;
        };
        let Some(uri) = sources.uris.get(file) else {
            continue;
        };
        let words = error.msg.strip_prefix('\t').unwrap_or(&error.msg);
        let message = if index == 0 {
            primary.msg.clone()
        } else {
            with_part(&primary.msg, words, related)
        };
        let mut finding = Finding {
            uri: uri.clone(),
            range,
            finder: Finder::Checker,
            code: (coded && error.code.number() != 0).then_some(error.code),
            message,
            related: Vec::new(),
        };
        // gopls links a part to the first one that has a place.
        if index > 0
            && let Some(head) = found.get_mut(first)
        {
            head.related.push(Related {
                uri: finding.uri.clone(),
                range,
                message: words.to_owned(),
            });
            finding.related.push(Related {
                uri: head.uri.clone(),
                range: head.range,
                message: String::new(),
            });
        }
        found.push(finding);
    }
}

/// What is wrong with the package of `sources` after the check
/// `checked`: for each file with a syntax error the first of them,
/// and the errors of the checker in the other files. `related` is
/// whether the editor shows the other places of a finding.
pub fn of(sources: &Sources<'_>, checked: &Checked, related: bool) -> Vec<Finding> {
    let mut found = Vec::new();
    let mut unparsable = Vec::new();
    for (file, uri) in sources.files.iter().zip(sources.uris) {
        let Some(error) = file.errors().first() else {
            continue;
        };
        let at = usize::try_from(error.pos).unwrap_or(usize::MAX);
        // gopls looks for the place in the text it mended.
        let Ok(range) = file.mapper().offset_range(at, at) else {
            continue;
        };
        unparsable.push(uri);
        found.push(Finding {
            uri: uri.clone(),
            range,
            finder: Finder::Parser,
            code: None,
            message: error.message.clone(),
            related: Vec::new(),
        });
    }
    let mut errors = checked.errors.iter().peekable();
    let mut by_checker = Vec::new();
    while let Some(error) = errors.next() {
        let mut parts = vec![error];
        while let Some(part) = errors.next_if(|part| part.msg.starts_with('\t')) {
            parts.push(part);
        }
        batch(sources, &parts, related, &mut by_checker);
    }
    // What the checker says of a file that did not parse is likely
    // to be confusing: gopls leaves it out.
    by_checker.retain(|finding| !unparsable.contains(&&finding.uri));
    found.extend(by_checker);
    found
}
