//! Finds code written twice, so that it gets shared instead.
//!
//! Two detectors run over the token stream, so whitespace and comments never
//! matter: copied blocks (the same tokens in two places) and twin functions
//! (bodies that differ only in local names and literal values).

use std::collections::hash_map::Entry;
use std::collections::{BTreeMap, HashMap};
use std::hash::{DefaultHasher, Hash as _, Hasher as _};
use std::ptr;

use super::{RustFile, Violation};
use crate::lexer::{Kind, Token};

/// The name of this check in reports.
const CHECK: &str = "duplicate";
/// The shortest run of identical tokens reported as a copied block.
const MIN_COPIED_TOKENS: usize = 60;
/// The shortest function body compared against others for twins.
const MIN_TWIN_TOKENS: usize = 40;

pub fn scan(files: &[RustFile<'_>]) -> Vec<Violation> {
    let mut violations = copied_blocks(files);
    violations.extend(twin_functions(files));
    violations
}

/// Where a window of tokens starts.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Site {
    file: usize,
    token: usize,
}

/// Consecutive windows in one file that all repeat consecutive earlier windows.
struct Run {
    start: usize,
    origin: Site,
    windows: usize,
}

fn copied_blocks(files: &[RustFile<'_>]) -> Vec<Violation> {
    let mut seen: HashMap<u64, Site> = HashMap::new();
    let mut violations = Vec::new();
    for (file, source) in files.iter().enumerate() {
        let code = &source.tokens.code;
        let mut run: Option<Run> = None;
        for (token, window) in code.windows(MIN_COPIED_TOKENS).enumerate() {
            let here = Site { file, token };
            let origin = match seen.entry(fingerprint(window)) {
                Entry::Vacant(slot) => {
                    slot.insert(here);
                    None
                }
                Entry::Occupied(slot) => {
                    Some(*slot.get()).filter(|&origin| repeats(files, origin, here))
                }
            };
            let extended = extend(run.as_mut(), origin);
            if !extended {
                violations.extend(
                    run.take()
                        .and_then(|ended| describe_copy(files, file, &ended)),
                );
                run = origin.map(|origin| Run {
                    start: token,
                    origin,
                    windows: 1,
                });
            }
        }
        violations.extend(run.and_then(|ended| describe_copy(files, file, &ended)));
    }
    violations
}

/// A hash of the texts of `window`; equal windows always hash equally.
fn fingerprint(window: &[Token<'_>]) -> u64 {
    let mut hasher = DefaultHasher::new();
    for token in window {
        token.text.hash(&mut hasher);
    }
    hasher.finish()
}

/// Whether the window at `here` really repeats the one at `origin`: the same
/// tokens (not just the same hash), and not the window overlapping itself.
fn repeats(files: &[RustFile<'_>], origin: Site, here: Site) -> bool {
    let apart = origin.file != here.file || origin.token + MIN_COPIED_TOKENS <= here.token;
    apart && texts(files, origin).eq(texts(files, here))
}

fn texts<'files>(files: &'files [RustFile<'_>], site: Site) -> impl Iterator<Item = &'files str> {
    let code = files
        .get(site.file)
        .map_or_default(|file| file.tokens.code.as_slice());
    code.iter()
        .skip(site.token)
        .take(MIN_COPIED_TOKENS)
        .map(|token| token.text)
}

/// Grows `run` by one window if `origin` continues it; reports whether it did.
const fn extend(run: Option<&mut Run>, origin: Option<Site>) -> bool {
    let (Some(run), Some(origin)) = (run, origin) else {
        return false;
    };
    let continues =
        origin.file == run.origin.file && origin.token == run.origin.token + run.windows;
    if continues {
        run.windows += 1;
    }
    continues
}

fn describe_copy(files: &[RustFile<'_>], file: usize, run: &Run) -> Option<Violation> {
    let length = MIN_COPIED_TOKENS + run.windows - 1;
    let (here, origin) = (files.get(file)?, files.get(run.origin.file)?);
    let span = |source: &RustFile<'_>, start: usize| {
        let first = source.tokens.code.get(start)?.line;
        let last = source.tokens.code.get(start + length - 1)?.line;
        Some((first, last))
    };
    let (first, last) = span(here, run.start)?;
    let (origin_first, origin_last) = span(origin, run.origin.token)?;
    let message = format!(
        "{length} tokens up to line {last} repeat {}:{origin_first}-{origin_last}; \
         move the shared code to one place and use it from both",
        origin.path.display()
    );
    Some(Violation::new(here.path, first, CHECK, message))
}

fn twin_functions(files: &[RustFile<'_>]) -> Vec<Violation> {
    let mut seen: BTreeMap<String, (usize, &Token<'_>)> = BTreeMap::new();
    let mut violations = Vec::new();
    for (file, source) in files.iter().enumerate() {
        for (name, body) in functions(&source.tokens.code) {
            if body.len() < MIN_TWIN_TOKENS {
                continue;
            }
            let (origin_file, origin_name) = *seen.entry(shape(body)).or_insert((file, name));
            let Some(origin) = files
                .get(origin_file)
                .filter(|_| !ptr::eq(origin_name, name))
            else {
                continue;
            };
            let message = format!(
                "`{}` has the same body as `{}` at {}:{} up to local names and literal values; \
                 merge them into one function that takes the differences as parameters",
                name.text,
                origin_name.text,
                origin.path.display(),
                origin_name.line
            );
            violations.push(Violation::new(source.path, name.line, CHECK, message));
        }
    }
    violations
}

/// Every function with a body in `code`, nested ones included, as its name
/// token and the tokens between its braces.
fn functions<'tokens, 'src>(
    code: &'tokens [Token<'src>],
) -> impl Iterator<Item = (&'tokens Token<'src>, &'tokens [Token<'src>])> {
    code.windows(2)
        .enumerate()
        .filter_map(move |(index, pair)| {
            let [keyword, name] = pair else { return None };
            let named = keyword.is_ident("fn") && name.kind == Kind::Ident;
            let after = code.get(index + 2..).filter(|_| named)?;
            Some((name, body(after)?))
        })
}

/// The tokens between the braces of the function whose signature starts
/// `after`; `None` for a declaration without a body.
fn body<'tokens, 'src>(after: &'tokens [Token<'src>]) -> Option<&'tokens [Token<'src>]> {
    let mut nesting = 0_usize;
    let open = after.iter().position(|token| {
        if token.is_punct("(") || token.is_punct("[") {
            nesting += 1;
        } else if token.is_punct(")") || token.is_punct("]") {
            nesting = nesting.saturating_sub(1);
        }
        nesting == 0 && (token.is_punct("{") || token.is_punct(";"))
    })?;
    let inside = after
        .get(open + 1..)
        .filter(|_| after.get(open).is_some_and(|token| token.is_punct("{")))?;
    let mut depth = 1_usize;
    let close = inside.iter().position(|token| {
        if token.is_punct("{") {
            depth += 1;
        } else if token.is_punct("}") {
            depth -= 1;
        }
        depth == 0
    })?;
    inside.get(..close)
}

/// A function body with what a copy would change abstracted away: literals
/// become one placeholder and local names are numbered by first appearance.
fn shape(body: &[Token<'_>]) -> String {
    let mut locals: Vec<&str> = Vec::new();
    let mut shape = String::new();
    for (index, token) in body.iter().enumerate() {
        let previous = index.checked_sub(1).and_then(|before| body.get(before));
        if token.kind == Kind::Literal {
            shape.push_str("$lit");
        } else if is_local_name(previous, token, body.get(index + 1)) {
            let known = locals.iter().position(|local| *local == token.text);
            let number = known.unwrap_or_else(|| {
                locals.push(token.text);
                locals.len() - 1
            });
            shape.push('$');
            shape.push_str(&number.to_string());
        } else {
            shape.push_str(token.text);
        }
        shape.push(' ');
    }
    shape
}

/// Whether `token` names something local to a function: a lifetime, or a
/// lower-case identifier that is not a keyword, a field or method (after `.`),
/// a path segment or annotated name (next to `:`), or a call or macro (before
/// `(` or `!`).
fn is_local_name(
    previous: Option<&Token<'_>>,
    token: &Token<'_>,
    next: Option<&Token<'_>>,
) -> bool {
    if token.kind != Kind::Ident {
        return token.kind == Kind::Lifetime;
    }
    let lower_case = token
        .text
        .starts_with(|first: char| first == '_' || first.is_lowercase());
    let qualified = previous.is_some_and(|before| before.is_punct(".") || before.is_punct(":"));
    let callee_or_path =
        next.is_some_and(|after| after.is_punct("(") || after.is_punct("!") || after.is_punct(":"));
    lower_case && !qualified && !callee_or_path && !KEYWORDS.contains(&token.text)
}

/// Rust's keywords, which are structure rather than names.
const KEYWORDS: [&str; 38] = [
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub",
    "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
    "where", "while", "yield",
];

#[cfg(test)]
mod tests {
    use super::scan;
    use crate::checks::testing::{lines, rust_file};

    /// A function long enough for both detectors.
    const TOTAL: &str = "fn total(items: &[Item]) -> u64 {\n\
        let mut sum = 0;\n\
        for item in items {\n\
            if item.enabled && item.weight > 10 {\n\
                sum += item.weight * item.count;\n\
            } else {\n\
                sum += item.count;\n\
            }\n\
        }\n\
        report(sum, items.len());\n\
        sum\n\
    }\n";

    #[test]
    fn a_copied_block_is_reported_where_it_recurs() {
        let reformatted = TOTAL.replace('\n', " // noise\n\n");
        let files = [rust_file("a.rs", TOTAL), rust_file("b.rs", &reformatted)];
        let violations = scan(&files);
        assert_eq!(
            lines(&violations),
            [1, 1],
            "one copied block and one twin function"
        );
        assert!(
            violations
                .iter()
                .all(|violation| violation.path.ends_with("b.rs")),
            "b.rs is the copy"
        );
    }

    #[test]
    fn a_function_copied_within_its_file_is_reported() {
        let source = format!("{TOTAL}\nmod inner {{\n{TOTAL}}}\n");
        assert_eq!(lines(&scan(&[rust_file("a.rs", &source)])), [15, 15]);
    }

    /// [`TOTAL`] as a hasty copy would leave it: new names and a new constant.
    fn renamed_total() -> String {
        TOTAL
            .replace("total", "grand_total")
            .replace("sum", "acc")
            .replace("item ", "entry ")
            .replace("item.", "entry.")
            .replace("10", "25")
    }

    #[test]
    fn renaming_locals_and_changing_literals_makes_a_twin() {
        let violations = scan(&[
            rust_file("a.rs", TOTAL),
            rust_file("b.rs", &renamed_total()),
        ]);
        assert_eq!(
            lines(&violations),
            [1],
            "only the twin detector sees through renames"
        );
        assert!(
            violations
                .iter()
                .all(|violation| violation.message.contains("`total`")),
            "names the original"
        );
    }

    #[test]
    fn different_logic_is_not_a_twin() {
        let renamed = renamed_total();
        let other_call = renamed.replace("report(", "record(");
        let other_field = renamed.replace(".weight", ".height");
        let other_type = renamed.replace("acc = 0", "acc = Sum::ZERO");
        for different in [other_call, other_field, other_type] {
            let violations = scan(&[rust_file("a.rs", TOTAL), rust_file("b.rs", &different)]);
            assert!(violations.is_empty(), "{different} is different code");
        }
    }

    #[test]
    fn short_or_bodiless_functions_are_ignored() {
        let source = "trait T { fn f(&self) -> [u8; 4]; }\n\
                      fn a(x: u32) -> u32 { x + 1 }\n\
                      fn b(y: u32) -> u32 { y + 2 }\n";
        assert!(
            scan(&[rust_file("a.rs", source)]).is_empty(),
            "nothing here is worth sharing"
        );
    }
}
