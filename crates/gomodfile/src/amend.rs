//! The edits of a `go.mod` file that gopls makes: Go's `DropRequire`,
//! `AddReplace`, `SetRequire` and `Cleanup` of `modfile/rule.go`.
//!
//! Go clears a directive that an edit removes and leaves it in its list
//! until `Cleanup`. Here it leaves the list at once, so every directive
//! of a [`File`] names a line with tokens. The line itself stays in the
//! tree, empty, until [`cleanup`], as in Go: a file printed before that
//! shows it as a blank line.

use std::collections::{HashMap, HashSet};
use std::fmt;

use gounicode::{lossy, trim_space};

use crate::collect::is_indirect;
use crate::edit::{self, Hint, Moves};
use crate::rule::{Entry, File, ModVersion, Replace, Require};
use crate::sort;
use crate::tree::{Comment, FileSyntax, LineId, Pos, Run, Stmt, Text};
use crate::word::auto_quote;

/// A module at a version, as the bytes an edit is asked with. The
/// version is empty where there is none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModuleAt<'a> {
    /// The module path, or a directory for what replaces a module.
    pub path: &'a [u8],
    /// The version.
    pub version: &'a [u8],
}

/// A requirement that [`File::set_require`] is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Requirement<'a> {
    /// The module and the least version of it.
    pub module: ModuleAt<'a>,
    /// Whether the line is to end in an `// indirect` comment.
    pub indirect: bool,
}

/// Two versions asked of one module, which is what Go's `SetRequire`
/// panics with.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// The module path.
    pub path: Box<[u8]>,
    /// The version asked first, and the one asked later.
    pub versions: [Box<[u8]>; 2],
}

impl fmt::Display for Conflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [first, second] = self.versions.each_ref().map(|version| lossy(version));
        let path = lossy(&self.path);
        write!(
            f,
            "SetRequire called with conflicting versions for path {path} ({first} and {second})"
        )
    }
}

impl std::error::Error for Conflict {}

/// Says where the line of each directive of `list` is after `moves`. A
/// directive whose line is gone leaves the list.
fn follow<T>(list: &mut Vec<T>, moves: &Moves, syntax: fn(&mut T) -> &mut LineId) {
    list.retain_mut(|item| {
        let id = syntax(item);
        moves.of(*id).map(|to| *id = to).is_some()
    });
}

/// Says where the line of every directive of `file` is after `moves`.
fn relocate(file: &mut File, moves: &Moves) {
    for one in [&mut file.module, &mut file.go, &mut file.toolchain] {
        *one = one.and_then(|entry| {
            let syntax = moves.of(entry.syntax)?;
            Some(Entry { syntax, ..entry })
        });
    }
    follow(&mut file.godebugs, moves, |item| &mut item.syntax);
    follow(&mut file.requires, moves, |item| &mut item.syntax);
    follow(&mut file.excludes, moves, |item| &mut item.syntax);
    follow(&mut file.replaces, moves, |item| &mut item.syntax);
    follow(&mut file.retracts, moves, |item| &mut item.syntax);
    follow(&mut file.tools, moves, |item| &mut item.syntax);
    follow(&mut file.ignores, moves, |item| &mut item.syntax);
}

/// Go's `DropRequire`: removes every requirement of the module at `path`.
pub fn drop_require(file: &mut File, path: &[u8]) {
    let File {
        requires, syntax, ..
    } = file;
    requires.retain(|require| {
        let found = syntax.text(require.module.path) == path;
        if found {
            edit::mark_removed(syntax, require.syntax);
        }
        !found
    });
}

/// Go's `Cleanup`: drops from the tree what the edits left empty. It also
/// drops from the lists, as Go does, every directive whose path, key or
/// versions are empty, though its line stays: Go takes those for cleared.
pub fn cleanup(file: &mut File) {
    file.godebugs.retain(|godebug| !godebug.key.is_empty());
    file.requires
        .retain(|require| !require.module.path.is_empty());
    file.excludes
        .retain(|exclude| !exclude.module.path.is_empty());
    file.replaces.retain(|replace| !replace.old.path.is_empty());
    file.retracts
        .retain(|retract| !(retract.low.is_empty() && retract.high.is_empty()));
    let moves = edit::cleanup(&mut file.syntax);
    relocate(file, &moves);
}

/// The texts of a module version, added to `syntax`.
fn texts(syntax: &mut FileSyntax, module: ModuleAt<'_>) -> ModVersion {
    ModVersion {
        path: syntax.add_text(module.path),
        version: syntax.add_text(module.version),
    }
}

/// Go's `AddReplace`: replaces the module `old`, at its version or at
/// every version when that is empty, with `new`. The first replacement
/// of `old` that is there is rewritten and the others are removed. With
/// none there, a line is added after the last replacement of the same
/// path at another version, or at the end of the file.
pub fn add_replace(file: &mut File, old: ModuleAt<'_>, new: ModuleAt<'_>) {
    let File {
        replaces, syntax, ..
    } = file;
    let (from, to) = (texts(syntax, old), texts(syntax, new));
    let verb = syntax.add_text(b"replace");
    let arrow = syntax.add_text(b"=>");
    let paths = [from.path, to.path].map(|path| auto_quote(syntax, path, path));
    let [old_path, new_path] = paths;
    let tokens = [verb, old_path, from.version, arrow, new_path, to.version];
    let tokens: Vec<Text> = tokens.into_iter().filter(|text| !text.is_empty()).collect();
    let mut need = true;
    // Go means a line with no hint to join the last `replace` statement,
    // and puts it at the end of the file: its hint is a nil pointer in an
    // interface, which is not nil.
    let mut hint = Hint::End;
    replaces.retain_mut(|replace| {
        let same_path = syntax.text(replace.old.path) == old.path;
        let any = old.version.is_empty();
        if !(same_path && (any || syntax.text(replace.old.version) == old.version)) {
            if same_path {
                hint = Hint::After(replace.syntax);
            }
            return true;
        }
        let first = std::mem::take(&mut need);
        if first {
            replace.new = to;
            edit::update_line(syntax, replace.syntax, &tokens);
        } else {
            edit::mark_removed(syntax, replace.syntax);
        }
        first
    });
    if need {
        let added = edit::add_line(syntax, hint, &tokens);
        for replace in replaces.iter_mut() {
            replace.syntax = added.shift.apply(replace.syntax);
        }
        replaces.push(Replace {
            old: from,
            new: to,
            syntax: added.id,
        });
    }
}

/// Go's `setVersion`: the version of a requirement and of its line. A
/// line of a block also loses the blank line before it.
fn set_version(syntax: &mut FileSyntax, require: &mut Require, version: &[u8]) {
    if syntax.text(require.module.version) != version {
        require.module.version = syntax.add_text(version);
    }
    let Some(&line) = syntax.line(require.syntax) else {
        return;
    };
    let before = syntax.comments(line.comments.before);
    let blank = matches!(before, [only] if only.token.is_empty());
    if let Some(line) = edit::line_mut(syntax, require.syntax).filter(|line| line.in_block && blank)
    {
        line.comments.before = Run::default();
    }
    // The tokens of a line of a block are the path and the version, and
    // the verb is before them in a line of its own.
    let at = if line.in_block { 1 } else { 2 };
    if at < line.tokens.len() {
        syntax.set_token(line.tokens.at(at), require.module.version);
    }
}

/// What the first end-of-line comment of a line is to be, for Go's
/// `setIndirect`: `old` with or without the mark that the requirement is
/// indirect. Nothing when the comment is the mark alone and goes.
fn marked(old: &[u8], indirect: bool) -> Option<Vec<u8>> {
    const MARK: &[u8] = b"indirect;";
    let body = trim_space(old.strip_prefix(b"//").unwrap_or(old));
    if indirect {
        let rest = if body.is_empty() { body } else { b"; " };
        return Some([b"// indirect", rest, body].concat());
    }
    if body == b"indirect" {
        return None;
    }
    let at = old.windows(MARK.len()).position(|part| part == MARK);
    let rest = at.and_then(|at| old.get(at + MARK.len()..));
    Some([b"//", rest.unwrap_or(old)].concat())
}

/// Go's `setIndirect`: makes a requirement and the comment of its line
/// say whether it is indirect. What else the comment says is kept.
fn set_indirect(syntax: &mut FileSyntax, require: &mut Require, indirect: bool) {
    require.indirect = indirect;
    if is_indirect(syntax, require.syntax) == indirect {
        return;
    }
    let suffix = syntax.line(require.syntax).map(|line| line.comments.suffix);
    let first = suffix.and_then(Run::first);
    let old = first.and_then(|first| syntax.comments.get(first));
    let old = old.map_or(&b""[..], |comment| syntax.text(comment.token));
    let token = marked(old, indirect).map(|text| syntax.add_text(&text));
    let run = match (token, first) {
        (Some(token), Some(first)) => {
            if let Some(comment) = syntax.comments.get_mut(first) {
                comment.token = token;
            }
            return;
        }
        (Some(token), None) => {
            syntax.comments.push(Comment {
                start: Pos::NOWHERE,
                token,
                suffix: true,
            });
            Run::new(syntax.comments.len() - 1, 1)
        }
        (None, _) => Run::default(),
    };
    if let Some(line) = edit::line_mut(syntax, require.syntax) {
        line.comments.suffix = run;
    }
}

/// Go's `AddNewRequire`: a new line at the end of the last `require`
/// statement.
fn add_new_require(file: &mut File, wanted: Requirement<'_>) {
    let File {
        requires, syntax, ..
    } = file;
    let module = texts(syntax, wanted.module);
    let verb = syntax.add_text(b"require");
    let path = auto_quote(syntax, module.path, module.path);
    let added = edit::add_line(syntax, Hint::Last, &[verb, path, module.version]);
    for require in requires.iter_mut() {
        require.syntax = added.shift.apply(require.syntax);
    }
    let mut require = Require {
        module,
        indirect: false,
        syntax: added.id,
    };
    set_indirect(syntax, &mut require, wanted.indirect);
    requires.push(require);
}

/// Go's `SetRequire`: makes the requirements of `file` those of `wanted`.
/// The first requirement of each path that is there keeps its line, its
/// block and what its comment says. Others are removed, and new ones are
/// added to the last `require` statement. Then the blocks are sorted.
///
/// # Errors
///
/// Two versions of one path in `wanted`, and then nothing is changed.
pub fn set_require(file: &mut File, wanted: &[Requirement<'_>]) -> Result<(), Conflict> {
    let mut need: HashMap<&[u8], Requirement<'_>> = HashMap::with_capacity(wanted.len());
    for want in wanted {
        let before = need.insert(want.module.path, *want);
        let versions = before.map(|before| [before.module.version, want.module.version]);
        if let Some(versions) = versions.filter(|[first, second]| first != second) {
            return Err(Conflict {
                path: want.module.path.into(),
                versions: versions.map(Into::into),
            });
        }
    }
    let File {
        requires, syntax, ..
    } = &mut *file;
    requires.retain_mut(|require| {
        let Some(want) = need.remove(syntax.text(require.module.path)) else {
            edit::mark_removed(syntax, require.syntax);
            // Go clears the requirement and then forgets the path it
            // reads from it, which is the empty one.
            need.remove(&b""[..]);
            return false;
        };
        set_version(syntax, require, want.module.version);
        set_indirect(syntax, require, want.indirect);
        true
    });
    // Go adds the new ones in the order of a map, and sorting the block
    // they are in makes the result the same for every order. Most often
    // there is none, and then no path is looked up again.
    if !need.is_empty() {
        for want in wanted {
            if let Some(want) = need.remove(want.module.path) {
                add_new_require(file, want);
            }
        }
    }
    sort_blocks(file);
    Ok(())
}

/// The lines of the directives of `items` that say what an earlier one
/// said: each item is what a directive says, and its line.
fn repeats<'a, I>(items: I, gone: &mut HashSet<LineId>)
where
    I: Iterator<Item = ([&'a [u8]; 2], LineId)>,
{
    let mut seen = HashSet::new();
    gone.extend(items.filter_map(|(said, id)| (!seen.insert(said)).then_some(id)));
}

/// Go's `removeDups`: takes out an `exclude`, `tool` or `ignore`
/// directive that repeats an earlier one, a `replace` directive that a
/// later one of the same module version overrides, and every block with
/// no lines.
fn remove_dups(file: &mut File) {
    let syntax = &file.syntax;
    let text = |text: Text| syntax.text(text);
    let version = |module: ModVersion| [text(module.path), text(module.version)];
    let path = |entry: &Entry| ([text(entry.value), &b""[..]], entry.syntax);
    let mut gone = HashSet::new();
    let excludes = file.excludes.iter();
    repeats(
        excludes.map(|one| (version(one.module), one.syntax)),
        &mut gone,
    );
    let replaces = file.replaces.iter().rev();
    repeats(
        replaces.map(|one| (version(one.old), one.syntax)),
        &mut gone,
    );
    repeats(file.tools.iter().map(path), &mut gone);
    repeats(file.ignores.iter().map(path), &mut gone);
    let empty = |stmt: &Stmt| matches!(stmt, Stmt::Block(block) if block.lines.is_empty());
    if gone.is_empty() && !syntax.stmts.iter().any(empty) {
        return;
    }
    let moves = edit::remove(&mut file.syntax, &gone);
    relocate(file, &moves);
}

/// Go's `SortBlocks`: removes the directives that repeat or override one
/// another, and sorts the lines of every block.
pub fn sort_blocks(file: &mut File) {
    remove_dups(file);
    // From Go 1.21 on, an `exclude` block is in the order of versions.
    let semantic = file.go.is_some_and(|go| {
        let version = format!("v{}", lossy(file.syntax.text(go.value)));
        gosemver::compare(&version, "v1.21").is_ge()
    });
    if let Some(moves) = sort::sort(&mut file.syntax, semantic) {
        relocate(file, &moves);
    }
}
