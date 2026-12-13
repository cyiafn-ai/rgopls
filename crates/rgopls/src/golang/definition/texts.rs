//! What a definition reads of the text of another file: the header
//! of a Go file and the `TEXT` line of a function in assembly.

use gosyntax::ast::Node;
use gosyntax::parser::{Mode, parse_file};

/// The package clause and the imports of a Go file, by their offsets:
/// what gopls reads of a file in its header mode.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    /// Whether a comment documents the package.
    pub documented: bool,
    /// Where the `package` keyword is.
    pub package: usize,
    /// Where the name of the package starts and ends.
    pub name: (usize, usize),
    /// Where the last import declaration ends, or the name without
    /// one: the end of Go's `File` when the parser stops there.
    pub end: usize,
}

/// The header of the Go file `src`, or nothing for a file whose
/// package clause the parser gives up on. gopls mends nothing a
/// header can hold, so the text is read as it is.
#[must_use]
pub fn header(src: &[u8]) -> Option<Header> {
    let mode = Mode::IMPORTS_ONLY | Mode::PARSE_COMMENTS | Mode::ALL_ERRORS;
    let parsed = parse_file(src, mode);
    let tree = &parsed.tree;
    let file = tree.file();
    let name = tree.get(file.name?);
    let last = tree.list(file.decls).last();
    let end = last.map_or_else(|| name.end(), |&decl| tree.end(Node::Decl(decl)));
    Some(Header {
        documented: file.doc.is_some(),
        package: file.package_pos.offset(),
        name: (name.pos.offset(), name.end().offset()),
        end: end.offset(),
    })
}

/// Whether `byte` is of a word, as `\b` of a Go regular expression
/// counts.
const fn of_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Where the assembly text `content` defines the function `name`.
///
/// The offsets of the name in the first match of gopls's regular
/// expression `TEXT\b.*·(name)[\(<]`. That is, in the first line with
/// a `TEXT` that ends a word and something after it that fits, the
/// last `·name` before a `(` or a `<`.
#[must_use]
pub fn in_assembly(content: &[u8], name: &str) -> Option<(usize, usize)> {
    let symbol = format!("\u{b7}{name}");
    let symbol = symbol.as_bytes();
    let fits = |line: &[u8], at: usize| {
        let rest = line.get(at..).unwrap_or_default();
        let after = rest.get(symbol.len()).copied();
        rest.starts_with(symbol) && matches!(after, Some(b'(' | b'<'))
    };
    let mut start = 0;
    // A line keeps its line feed, which is of no word and no name.
    for text in content.split_inclusive(|&byte| byte == b'\n') {
        let ends_word = |at: &usize| !text.get(at + 4).copied().is_some_and(of_word);
        let keyword = (0..text.len()).find(|at| {
            text.get(*at..)
                .is_some_and(|rest| rest.starts_with(b"TEXT"))
                && ends_word(at)
        });
        let found = keyword.and_then(|at| (at + 4..text.len()).rfind(|&at| fits(text, at)));
        if let Some(at) = found {
            let name_start = start + at + symbol.len() - name.len();
            return Some((name_start, name_start + name.len()));
        }
        start += text.len();
    }
    None
}
