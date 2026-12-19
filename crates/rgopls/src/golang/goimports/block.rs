//! The import declaration goimports prints after an import is added:
//! x/tools' `AddNamedImport`, `mergeImports`, `sortImports` and
//! `addImportSpaces`, on lines of text.
//!
//! Go decides by the lines of positions. Merged into the first
//! declaration, a spec of a later one has its path on the line of the
//! first's keyword and its name, if it has one, where it was; the new
//! spec has its name, its path and its end on the line of the spec it
//! follows, and a merge moves only its path. A run of specs is one
//! whose `Pos` is at most a line after the `End` of the one before.
//! `sortImports` puts every spec of a run of two or more where the
//! first one in the source ended, and the printer leaves a blank line
//! before a run whose first spec is more than a line after where the
//! last one printed.

use super::read::{Declared, Line};

/// A spec of the merged declaration, with the lines of its `Pos`, its
/// path and its `End`.
#[derive(Clone, Debug)]
struct Placed {
    line: Line,
    pos: usize,
    path: usize,
    end: usize,
}

/// An import declaration as goimports prints it, from its keyword to
/// its end, and the paths `addImportSpaces` puts a blank line before.
pub(super) struct Block {
    /// The text.
    pub text: Vec<u8>,
    /// The paths that start a new group.
    pub breaks: Vec<Vec<u8>>,
}

/// How a declaration is printed: in parentheses or not, and whether
/// specs of later declarations were merged into it.
#[derive(Clone, Copy)]
struct Form {
    parens: bool,
    merged: bool,
}

/// The import declaration of `declared` with `new` added where it is
/// not there yet. None where the lines of positions move in a way not
/// built here.
///
/// A spec alone outside parentheses keeps the comment at the end of
/// its line where `new` sorts after it. Where `new` sorts first, x/tools
/// leaves the comment where the spec was and it ends up after `)`.
pub(super) fn added(declared: &Declared, new: Line) -> Option<Block> {
    let mut decls = declared.decls.clone();
    let specs = || decls.iter().flat_map(|decl| &decl.specs);
    let count = specs().count();
    let present = specs().any(|spec| spec.line.same(&new));
    if decls.len() > 1 && new.path == b"C" {
        // The merge then starts from the declaration after this one.
        return None;
    }
    let (moved, added) = if present {
        (None, None)
    } else {
        let moved = moved_comment(&mut decls, declared.parens, &new);
        (moved, Some(insert(&mut decls, new)?))
    };
    let total = count + usize::from(!present);
    let parens = decls.len() > 1 || (declared.parens && count > 0) || total > 1;
    let first = decls.first()?.row;
    // A twin dropped from a merged declaration moves the lines after it.
    let first_merges = decls.len() > 1;
    let mut placed = Vec::with_capacity(total);
    for (k, decl) in decls.into_iter().enumerate() {
        for (j, spec) in decl.specs.into_iter().enumerate() {
            let fresh = added == Some((k, j));
            let (pos, path, end) = match (k, spec.line.name.is_empty(), fresh) {
                (0, _, _) => (spec.row, spec.row, spec.row),
                (_, true, false) => (first, first, spec.merged_end),
                (_, false, false) => (spec.row, first, spec.merged_end),
                (_, true, true) => (first, first, spec.row),
                (_, false, true) => (spec.row, first, spec.row),
            };
            placed.push(Placed {
                line: spec.line,
                pos,
                path,
                end,
            });
        }
    }
    let form = Form {
        parens,
        merged: first_merges,
    };
    let mut block = render(placed, form)?;
    if let Some(comment) = moved {
        block.text.push(b' ');
        block.text.extend_from_slice(&comment);
    }
    Some(block)
}

/// The comment of the one spec of `decls`, outside parentheses, that
/// `new` sorts before: x/tools leaves it where the spec was, after the
/// `)`. It is taken off the spec.
fn moved_comment(decls: &mut [super::read::Decl], parens: bool, new: &Line) -> Option<Vec<u8>> {
    let [decl] = decls else { return None };
    let [only] = decl.specs.as_mut_slice() else {
        return None;
    };
    if parens || only.line.comment.is_none() || new.key() >= only.line.key() {
        return None;
    }
    let moved = only.line.text.get(only.line.code..).map(<[u8]>::to_vec);
    only.line.text.truncate(only.line.code);
    moved
}

/// Puts `new` where `AddNamedImport` does and says in which declaration
/// and where: after the spec whose path shares the most elements with
/// its own, preferring the first spec of another module in a
/// declaration for a path of another module, or else in the last empty
/// declaration. The new spec is on the line of the spec it follows, or
/// of the keyword of the empty declaration.
fn insert(decls: &mut [super::read::Decl], new: Line) -> Option<(usize, usize)> {
    let third = new.path.contains(&b'.');
    let mut target = None;
    let mut best: i64 = -1;
    for (k, decl) in decls.iter().enumerate() {
        if decl.specs.is_empty() && best == -1 {
            target = Some((k, None));
        }
        let mut seen_third = false;
        for (j, spec) in decl.specs.iter().enumerate() {
            let shared = match_len(&spec.line.path, &new.path);
            if shared > best || (best == 0 && !seen_third && third) {
                best = shared;
                target = Some((k, Some(j)));
            }
            seen_third |= spec.line.path.contains(&b'.');
        }
    }
    let (k, after) = target?;
    let decl = decls.get_mut(k)?;
    let (at, row) = match after {
        Some(j) => (j + 1, decl.specs.get(j)?.row),
        None => (0, decl.row),
    };
    decl.specs.insert(
        at,
        super::read::Spec {
            literal: new.code,
            line: new,
            row,
            merged_end: row,
        },
    );
    Some((k, at))
}

/// x/tools' `matchLen`: how many slashes the common start of two paths
/// holds.
fn match_len(a: &[u8], b: &[u8]) -> i64 {
    let common = a.iter().zip(b).take_while(|(x, y)| x == y);
    let slashes = common.filter(|(x, _)| **x == b'/').count();
    i64::try_from(slashes).unwrap_or(i64::MAX)
}

/// The lines of a run of specs, and whether a blank line goes before
/// them.
type Run = (bool, Vec<Line>);

/// The runs of `placed`: specs whose `Pos` is at most a line after the
/// `End` of the one before.
fn runs_of(placed: Vec<Placed>) -> Vec<Vec<Placed>> {
    let mut runs: Vec<Vec<Placed>> = Vec::new();
    for spec in placed {
        match runs.last_mut() {
            Some(run) if run.last().is_some_and(|last| spec.pos <= last.end + 1) => run.push(spec),
            _ => runs.push(vec![spec]),
        }
    }
    runs
}

/// The lines of `run` sorted as `sortImports` sorts them, the earlier
/// of two twins dropped where it has no comment. None for a twin in a
/// `merged` declaration.
fn sorted(run: Vec<Placed>, merged: bool) -> Option<Vec<Line>> {
    let mut run: Vec<Line> = run.into_iter().map(|spec| spec.line).collect();
    run.sort_by(|a, b| a.key().cmp(&b.key()));
    let mut kept: Vec<Line> = Vec::with_capacity(run.len());
    for line in run {
        let twin = kept
            .last()
            .is_some_and(|last| last.same(&line) && last.comment.is_none());
        if twin && merged {
            return None;
        }
        if twin {
            kept.pop();
        }
        kept.push(line);
    }
    Some(kept)
}

/// The declaration of `placed`, its runs sorted and rid of twins, in
/// the `form` it has, with the paths `addImportSpaces` puts a blank
/// line before. None for a twin in a merged declaration.
fn render(placed: Vec<Placed>, form: Form) -> Option<Block> {
    // astutil's `Imports` splits the sorted specs where the line of a
    // path is more than one after that of the path before.
    let mut breaks = Vec::new();
    let mut section: Option<(usize, u8)> = None;
    let mut lines: Vec<Run> = Vec::new();
    let mut printed = None;
    for run in runs_of(placed) {
        let slot = run.first()?;
        let (first, long) = (slot.pos, run.len() > 1);
        if long && slot.end > slot.pos {
            // sortImports merges lines of the file then.
            return None;
        }
        let slot_path = slot.path;
        let last = if long { slot.end } else { slot_path };
        let gap = printed.is_some_and(|printed: usize| first > printed + 1);
        printed = Some(last);
        let kept = sorted(run, form.merged)?;
        for (i, line) in kept.iter().enumerate() {
            let path = match (long, i) {
                (false, _) => slot_path,
                (true, 0) => first,
                (true, _) => last,
            };
            if let Some((before, group)) = section
                && path <= before + 1
                && group != line.group
            {
                breaks.push(line.path.clone());
            }
            section = Some((path, line.group));
        }
        lines.push((gap, kept));
    }
    let text = if form.parens {
        parenthesized(lines)
    } else {
        let text = &lines.iter().flat_map(|(_, run)| run).next()?.text;
        [b"import ".as_slice(), text].concat()
    };
    Some(Block { text, breaks })
}

/// `import ( ... )` with a line for each spec and a blank line before
/// each run that has a gap before it.
fn parenthesized(lines: Vec<Run>) -> Vec<u8> {
    let mut out = b"import (\n".to_vec();
    for (gap, run) in lines {
        if gap {
            out.push(b'\n');
        }
        for line in run {
            out.push(b'\t');
            out.extend_from_slice(&line.text);
            out.push(b'\n');
        }
    }
    out.push(b')');
    out
}

/// goimports' `addImportSpaces`: a blank line before the first import
/// line of each path in `breaks`, in turn, from the first line that
/// starts with `import` to one that starts another declaration.
pub(super) fn spaced(text: &[u8], breaks: &[Vec<u8>]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len() + breaks.len());
    let mut breaks = breaks.iter().peekable();
    let (mut inside, mut done) = (false, false);
    for line in text.split_inclusive(|&b| b == b'\n') {
        if !inside && !done && line.starts_with(b"import") {
            inside = true;
        }
        let starts = [&b"var"[..], b"func", b"const", b"type"];
        if inside && starts.iter().any(|word| line.starts_with(word)) {
            (inside, done) = (false, true);
        }
        if inside
            && let Some(&next) = breaks.peek()
            && import_line_path(line) == Some(next.as_slice())
        {
            out.push(b'\n');
            breaks.next();
        }
        out.extend_from_slice(line);
    }
    out
}

/// The path goimports' `impLine` reads from a line:
/// `^\s+(?:[\w\.]+\s+)?"(.+?)"`.
fn import_line_path(line: &[u8]) -> Option<&[u8]> {
    let space = |b: &u8| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'\x0c');
    let word = |b: &u8| b.is_ascii_alphanumeric() || *b == b'_' || *b == b'.';
    let lead = line.iter().take_while(|b| space(b)).count();
    if lead == 0 {
        return None;
    }
    let mut rest = line.get(lead..)?;
    if rest.first() != Some(&b'"') {
        let name = rest.iter().take_while(|b| word(b)).count();
        let gap = rest.get(name..)?.iter().take_while(|b| space(b)).count();
        if name == 0 || gap == 0 {
            return None;
        }
        rest = rest.get(name + gap..)?;
    }
    let body = rest.strip_prefix(b"\"")?;
    if body.first().is_none_or(|&b| b == b'\n') {
        return None;
    }
    let close = 1 + body
        .get(1..)?
        .iter()
        .position(|&b| b == b'"' || b == b'\n')?;
    (body.get(close) == Some(&b'"'))
        .then(|| body.get(..close))
        .flatten()
}
