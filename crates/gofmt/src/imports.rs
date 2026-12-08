//! Go's `ast.SortImports`: the import specs of each run of consecutive
//! lines in an import block sorted by path, and duplicates removed.
//!
//! Go changes the tree and the line table of the file: the specs of a run
//! trade places, each comment on a line of the run follows its spec, and
//! the line of a removed spec is merged into the next. The tree here does
//! not change. [`Sorted`] holds what the printer reads instead: the specs
//! of each block in their new order with their new places, the new place
//! of each comment that moved, the comment groups in their new order and
//! the line table after the merges.

use std::borrow::Cow;
use std::collections::HashMap;

use gosyntax::ast::{Comment, CommentGroup, Decl, GenDecl, Pos, Spec, SpecId, Tree};
use gosyntax::literal::unquote_bytes;
use gosyntax::scanner::line_column;
use gosyntax::token::Token;

use crate::sort::sort_by;

/// Where a spec of a sorted run is now: the start and end that the spec
/// in this place of the run had in the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Place {
    /// Go's new `NamePos` and `ValuePos`: the name and the path both
    /// count as being here.
    pub start: Pos,
    /// Go's `ImportSpec.EndPos`.
    pub end: Pos,
}

/// One spec of an import block after sorting.
#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub spec: SpecId,
    /// `None` for a spec that is alone in its run: Go leaves it as it is.
    pub place: Option<Place>,
}

/// The slots of one import block in parentheses.
#[derive(Clone, Copy, Debug)]
struct Block {
    lparen: Pos,
    from: usize,
    to: usize,
}

/// A file after `ast.SortImports`, as far as it differs from its tree.
#[derive(Debug)]
pub struct Sorted<'src> {
    tree: &'src Tree,
    src: &'src [u8],
    lines: Cow<'src, [u32]>,
    groups: Cow<'src, [CommentGroup]>,
    /// The new slash of each comment that moved, by its slash in the
    /// source.
    moved: HashMap<Pos, Pos>,
    blocks: Vec<Block>,
    slots: Vec<Slot>,
}

/// What Go compares two import specs by.
#[derive(Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
struct Key<'src> {
    /// The path without its quotes.
    path: Cow<'src, [u8]>,
    name: &'src [u8],
    /// The text of the comment at the end of the line.
    comment: Vec<u8>,
}

/// A spec of a run while the run is sorted.
#[derive(Debug, Default)]
struct Entry<'src> {
    /// Where the spec is in the run in the source.
    index: usize,
    key: Key<'src>,
    has_comment: bool,
}

/// A comment group on the lines of a run, and the spec it belongs to.
#[derive(Clone, Copy, Debug)]
struct Owned {
    /// The index of the group in the comments of the file.
    group: usize,
    /// The index of its spec in the run in the source.
    spec: usize,
    /// Whether the comment is before its spec.
    left: bool,
}

impl<'src> Sorted<'src> {
    /// The file of `tree` with its imports sorted. `None` when it has no
    /// import block in parentheses: nothing changes then.
    #[must_use]
    pub fn of(src: &'src [u8], tree: &'src Tree, lines: &'src [u32]) -> Option<Self> {
        let decls = tree.list(tree.file().decls);
        let imports = || {
            decls
                .iter()
                .map_while(|decl| import_decl(tree, decl.kind()))
        };
        if !imports().any(|d| d.lparen.is_valid()) {
            return None;
        }
        let mut sorted = Self {
            tree,
            src,
            lines: Cow::Borrowed(lines),
            groups: Cow::Borrowed(tree.all::<CommentGroup>()),
            moved: HashMap::new(),
            blocks: Vec::new(),
            slots: Vec::new(),
        };
        for d in imports().filter(|d| d.lparen.is_valid()) {
            sorted.sort_block(d);
        }
        Some(sorted)
    }

    /// The line table of the file after the merges.
    #[must_use]
    pub fn lines(&self) -> &[u32] {
        &self.lines
    }

    /// The comment groups of the file in their new order.
    #[must_use]
    pub fn groups(&self) -> &[CommentGroup] {
        &self.groups
    }

    /// The specs of the import block that opens at `lparen`.
    #[must_use]
    pub fn block(&self, lparen: Pos) -> Option<&[Slot]> {
        let block = self.blocks.iter().find(|block| block.lparen == lparen)?;
        self.slots.get(block.from..block.to)
    }

    /// Go's `Comment.Slash` after sorting.
    #[must_use]
    pub fn slash(&self, comment: Comment) -> Pos {
        if self.moved.is_empty() {
            return comment.slash;
        }
        self.moved
            .get(&comment.slash)
            .copied()
            .unwrap_or(comment.slash)
    }

    /// Go's `lineAt`.
    fn line_at(&self, pos: Pos) -> usize {
        if !pos.is_valid() {
            return 0;
        }
        let offset = u32::try_from(pos.offset()).unwrap_or(u32::MAX);
        usize::try_from(line_column(&self.lines, offset).line).map_or(usize::MAX, |line| line + 1)
    }

    /// Go's `File.LineStart`.
    fn line_start(&self, line: usize) -> Pos {
        let start = line.checked_sub(1).and_then(|index| self.lines.get(index));
        start.map_or(Pos::NONE, |&offset| Pos::at(offset))
    }

    /// Go's `File.MergeLine`: `line` and the line after it become one.
    /// Go panics for a line that is not there. No call here names one.
    fn merge_line(&mut self, line: usize) {
        let mut number = 0;
        self.lines.to_mut().retain(|_| {
            number += 1;
            number != line + 1
        });
    }

    /// Go's `CommentGroup.Pos`.
    fn group_pos(&self, group: CommentGroup) -> Pos {
        let first = self.tree.list(group.list).first();
        first.map_or(Pos::NONE, |&first| self.slash(first))
    }

    /// Go's `CommentGroup.End`.
    fn group_end(&self, group: CommentGroup) -> Pos {
        let last = self.tree.list(group.list).last();
        last.map_or(Pos::NONE, |&last| {
            let length = last.end.offset().saturating_sub(last.slash.offset());
            let length = u32::try_from(length).unwrap_or(u32::MAX);
            self.slash(last).plus(length).minus(last.carriage_returns)
        })
    }

    /// The loop of Go's `SortImports` for one import block.
    fn sort_block(&mut self, d: GenDecl) {
        let tree = self.tree;
        let specs = tree.list(d.specs);
        let from = self.slots.len();
        // Where the run that is open starts.
        let mut start = 0;
        let mut prev_end = Pos::NONE;
        for (at, &spec) in specs.iter().enumerate() {
            if at > start && self.line_at(tree.pos(spec)) > 1 + self.line_at(prev_end) {
                self.sort_specs(d.rparen, specs.get(start..at).unwrap_or_default());
                start = at;
            }
            prev_end = tree.end(spec);
        }
        self.sort_specs(d.rparen, specs.get(start..).unwrap_or_default());
        // Removing a duplicate can leave a blank line before the closing
        // parenthesis.
        if let Some(last) = self.slots.get(from..).and_then(<[Slot]>::last) {
            let pos = last
                .place
                .map_or_else(|| tree.pos(last.spec), |place| place.start);
            let last_line = self.line_at(pos);
            let mut rparen_line = self.line_at(d.rparen);
            while rparen_line > last_line + 1 {
                rparen_line -= 1;
                self.merge_line(rparen_line);
            }
        }
        let to = self.slots.len();
        self.blocks.push(Block {
            lparen: d.lparen,
            from,
            to,
        });
    }

    /// Go's `sortSpecs` for one run of specs on consecutive lines.
    fn sort_specs(&mut self, rparen: Pos, run: &[SpecId]) {
        let tree = self.tree;
        if let [only] = run {
            self.slots.push(Slot {
                spec: *only,
                place: None,
            });
        }
        if run.len() <= 1 {
            return;
        }
        let places: Vec<Place> = run
            .iter()
            .map(|&spec| Place {
                start: tree.pos(spec),
                end: tree.end(spec),
            })
            .collect();
        let range = self.comments_on(&places);
        let owned = self.owners(&places, range.clone());
        let mut entries: Vec<Entry<'src>> = run
            .iter()
            .enumerate()
            .map(|(index, &spec)| entry(self.src, tree, index, spec))
            .collect();
        sort_by(&mut entries, |a, b| a.key < b.key);
        self.remove_duplicates(rparen, &places, &mut entries);
        for (entry, &place) in entries.iter().zip(&places) {
            if let Some(&spec) = run.get(entry.index) {
                self.slots.push(Slot {
                    spec,
                    place: Some(place),
                });
            }
            for mine in owned.iter().filter(|mine| mine.spec == entry.index) {
                self.move_group(*mine, place);
            }
        }
        self.sort_groups(range);
    }

    /// The comment groups of the file that are on the lines of a run
    /// whose specs are at `places`, as a range of indexes.
    fn comments_on(&self, places: &[Place]) -> std::ops::Range<usize> {
        let (Some(first), Some(last)) = (places.first(), places.last()) else {
            return 0..0;
        };
        let begin = self.line_start(self.line_at(first.start));
        let end_line = self.line_at(last.end);
        let end = if end_line == self.lines.len() {
            last.end
        } else {
            self.line_start(end_line + 1)
        };
        let mut range: Option<(usize, usize)> = None;
        for (index, &group) in self.groups.iter().enumerate() {
            if self.group_end(group) >= end {
                break;
            }
            if begin <= self.group_pos(group) {
                range = Some((range.map_or(index, |(from, _)| from), index + 1));
            }
        }
        range.map_or(0..0, |(from, to)| from..to)
    }

    /// Gives each comment group of `range` to the spec on its line.
    fn owners(&self, places: &[Place], range: std::ops::Range<usize>) -> Vec<Owned> {
        let start_of = |spec: usize| places.get(spec).map_or(Pos::NONE, |place| place.start);
        let mut owned = Vec::with_capacity(range.len());
        let mut spec = 0;
        for index in range {
            let Some(&group) = self.groups.get(index) else {
                continue;
            };
            let pos = self.group_pos(group);
            while spec + 1 < places.len() && start_of(spec + 1) <= pos {
                spec += 1;
            }
            let mut left = false;
            if spec == 0 && start_of(spec) > pos {
                // A comment before the first spec.
                left = true;
            } else if spec + 1 < places.len()
                && self.line_at(start_of(spec)) + 1 == self.line_at(pos)
            {
                // A comment on the next line, before the spec there.
                spec += 1;
                left = true;
            }
            owned.push(Owned {
                group: index,
                spec,
                left,
            });
        }
        owned
    }

    /// Drops each entry that the next one repeats, and merges the line
    /// it was on into the next.
    fn remove_duplicates(&mut self, rparen: Pos, places: &[Place], entries: &mut Vec<Entry<'_>>) {
        let mut repeats = vec![false; entries.len()];
        for (at, pair) in entries.windows(2).enumerate() {
            let [prev, next] = pair else {
                continue;
            };
            let repeated = collapse(prev, next);
            if let Some(repeat) = repeats.get_mut(at) {
                *repeat = repeated;
            }
            let Some(place) = places.get(prev.index).filter(|_| repeated) else {
                continue;
            };
            let line = self.line_at(place.start);
            if line != self.line_at(rparen) {
                self.merge_line(line);
            }
        }
        let kept = std::mem::take(entries).into_iter().zip(repeats);
        entries.extend(kept.filter_map(|(entry, repeated)| (!repeated).then_some(entry)));
    }

    /// Moves the comments of a group to the new place of its spec.
    fn move_group(&mut self, owned: Owned, place: Place) {
        let Some(&group) = self.groups.get(owned.group) else {
            return;
        };
        // A `/* */` comment and a `//` comment after one spec both end
        // up at its end. The printer puts them in order.
        let slash = if owned.left {
            place.start.minus(1)
        } else {
            place.end
        };
        let comments = self.tree.list(group.list);
        self.moved
            .extend(comments.iter().map(|comment| (comment.slash, slash)));
    }

    /// Sorts the comment groups of `range` by their new places.
    fn sort_groups(&mut self, range: std::ops::Range<usize>) {
        let mut groups: Vec<(Pos, CommentGroup)> = self
            .groups
            .get(range.clone())
            .unwrap_or_default()
            .iter()
            .map(|&group| (self.group_pos(group), group))
            .collect();
        if groups.is_sorted_by(|a, b| a.0 <= b.0) {
            // Nothing moved: the groups of the file stay borrowed.
            return;
        }
        sort_by(&mut groups, |a, b| a.0 < b.0);
        if let Some(target) = self.groups.to_mut().get_mut(range) {
            for (slot, (_, group)) in target.iter_mut().zip(groups) {
                *slot = group;
            }
        }
    }
}

/// The import declaration that `decl` is. `None` for another kind: Go
/// stops there, because imports come first.
fn import_decl(tree: &Tree, decl: Decl) -> Option<GenDecl> {
    if let Decl::Gen(id) = decl {
        Some(tree.get(id)).filter(|d| d.tok == Token::Import)
    } else {
        None
    }
}

/// What Go's `importPath`, `importName` and `importComment` say of the
/// spec at `index` of a run.
fn entry<'src>(src: &'src [u8], tree: &'src Tree, index: usize, spec: SpecId) -> Entry<'src> {
    let Spec::Import(id) = spec.kind() else {
        // The parser puts nothing else into an import declaration.
        return Entry {
            index,
            ..Entry::default()
        };
    };
    let spec = tree.get(id);
    let path = tree.get(spec.path).value(src);
    let path = match path {
        Cow::Borrowed(literal) => unquote_bytes(literal).unwrap_or_default(),
        Cow::Owned(literal) => Cow::Owned(unquote_bytes(&literal).map_or_default(Cow::into_owned)),
    };
    Entry {
        index,
        key: Key {
            path,
            name: spec.name.map_or(&[][..], |name| tree.get(name).name(src)),
            comment: spec
                .comment
                .map_or_else(Vec::new, |comment| tree.get(comment).text(tree, src)),
        },
        has_comment: spec.comment.is_some(),
    }
}

/// Go's `collapse`: whether `prev` can go and leave only `next`.
fn collapse(prev: &Entry<'_>, next: &Entry<'_>) -> bool {
    prev.key.path == next.key.path && prev.key.name == next.key.name && !prev.has_comment
}
