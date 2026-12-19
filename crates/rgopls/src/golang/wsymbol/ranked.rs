//! The ranking of the symbols a query matches: gopls's symbolizers
//! (`dynamicSymbolMatch`, `fullyQualifiedSymbolMatch`,
//! `packageSymbolMatch`), `matchFile` and `symbolStore`.

use std::cmp::Ordering;

use gounicode::is_upper;
use protocol::Range;

use super::Symbol;
use super::matcher::Matcher;
use crate::golang::symbols::Kind;

/// The most symbols an answer has: gopls's `maxSymbols`.
const MOST: usize = 100;

/// The setting `symbolStyle`: how a symbol's name is qualified.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    /// `Dynamic`, the default: as much of the package as the match
    /// needs.
    Dynamic,
    /// `Full`: by the path of the package.
    Full,
    /// `Package`: by the name of the package.
    Package,
}

impl Style {
    /// The style that the setting's word names.
    #[must_use]
    pub fn of_setting(word: &str) -> Self {
        match word {
            "Full" => Self::Full,
            "Package" => Self::Package,
            _ => Self::Dynamic,
        }
    }
}

/// The package that declares the symbols of a file, as the ranking
/// reads it.
#[derive(Clone, Copy, Debug)]
pub struct Space<'a> {
    /// The path of the package.
    pub path: &'a str,
    /// The name of the package.
    pub name: &'a str,
    /// Whether the package is made of files named on a command line
    /// (`command-line-arguments`).
    pub arguments: bool,
    /// Whether the package is one the view works on.
    pub workspace: bool,
}

/// How a name is qualified in the answer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    /// The name alone.
    Bare,
    /// The package name, a dot and the name.
    Package,
    /// The package path, a dot and the name.
    Path,
}

impl Shape {
    /// The chunks of `name` in this shape in `space`.
    const fn chunks<'a>(self, space: Space<'a>, name: &'a str) -> [&'a str; 3] {
        match self {
            Self::Bare => ["", "", name],
            Self::Package => [space.name, ".", name],
            Self::Path => [space.path, ".", name],
        }
    }
}

/// A symbol that an answer may hold.
#[derive(Clone, Debug)]
pub struct Found {
    /// Its score.
    pub score: f64,
    /// Its name as the answer qualifies it.
    pub name: String,
    /// Its kind.
    pub kind: Kind,
    /// Its range in its file.
    pub range: Range,
    /// The number of its file among those matched.
    pub file: usize,
}

impl Found {
    /// Whether this comes before `other`: a higher score, then a
    /// shorter name, then a name that sorts first.
    fn before(&self, other: &Self) -> bool {
        other
            .score
            .total_cmp(&self.score)
            .then(self.name.len().cmp(&other.name.len()))
            .then_with(|| self.name.cmp(&other.name))
            == Ordering::Less
    }
}

/// The best symbols found so far, best first, at most `MOST`:
/// gopls's `symbolStore`, as one store fills when the files are
/// matched in order.
#[derive(Debug, Default)]
pub struct Ranked {
    found: Vec<Found>,
}

impl Ranked {
    /// Whether a symbol of the score `score` has no place.
    fn too_low(&self, score: f64) -> bool {
        self.found.len() == MOST && self.found.last().is_some_and(|last| score <= last.score)
    }

    /// Ranks the symbols `symbols` of the file numbered `file` in
    /// `space` by `matcher` in `style`: gopls's `matchFile`.
    pub fn file(
        &mut self,
        (style, matcher): (Style, &mut Matcher),
        space: Space<'_>,
        file: usize,
        symbols: &[Symbol],
    ) {
        for symbol in symbols {
            let (shape, score) = symbolize(style, space, &symbol.name, matcher);
            if score <= 0.0 || self.too_low(score) {
                continue;
            }
            let score = score * factor(space, &symbol.name);
            if self.too_low(score) {
                continue;
            }
            self.store(Found {
                score,
                name: shape.chunks(space, &symbol.name).concat(),
                kind: symbol.kind,
                range: symbol.range,
                file,
            });
        }
    }

    /// Puts `found` in its place.
    fn store(&mut self, found: Found) {
        let at = self.found.partition_point(|kept| !found.before(kept));
        self.found.insert(at, found);
        self.found.truncate(MOST);
    }

    /// The symbols, best first.
    #[must_use]
    pub fn into_found(self) -> Vec<Found> {
        self.found
    }
}

/// What the score of a symbol named `name` in `space` is multiplied
/// by: a half outside the workspace, a half more if unexported, and
/// a hundredth less for each dot, up to three.
fn factor(space: Space<'_>, name: &str) -> f64 {
    let mut start = true;
    let mut exported = true;
    let mut depth = 0_u8;
    for ch in name.chars() {
        if start && !is_upper(ch) {
            exported = false;
        }
        start = ch == '.';
        if start {
            depth = depth.saturating_add(1);
        }
    }
    let mut factor = 1.0;
    if !space.workspace {
        factor *= 0.5;
        if !exported {
            factor *= 0.5;
        }
    }
    let step = f64::from(depth.min(3)) * 0.01;
    factor * (1.0 - step)
}

/// The shape and score of `name` in `space` by `style`.
fn symbolize(style: Style, space: Space<'_>, name: &str, matcher: &mut Matcher) -> (Shape, f64) {
    match style {
        Style::Dynamic => dynamic(space, name, matcher),
        Style::Package => qualified(space, name, matcher),
        Style::Full => {
            let (_, score) = dynamic(space, name, matcher);
            (Shape::Path, score)
        }
    }
}

/// gopls's `packageSymbolMatch`.
fn qualified(space: Space<'_>, name: &str, matcher: &mut Matcher) -> (Shape, f64) {
    let (_, score) = matcher.score(&Shape::Package.chunks(space, name));
    (Shape::Package, score)
}

/// gopls's `dynamicSymbolMatch`: the name alone where the match is in
/// it, else qualified by the package name where the match starts
/// there, else by the package path, the score a little less.
fn dynamic(space: Space<'_>, name: &str, matcher: &mut Matcher) -> (Shape, f64) {
    if space.arguments {
        return qualified(space, name, matcher);
    }
    let ends_in_name = space.path.ends_with(space.name);
    if !ends_in_name {
        let (at, score) = matcher.score(&Shape::Package.chunks(space, name));
        if score > 0.0 {
            if at > length(space.name) {
                return (Shape::Bare, score);
            }
            return (Shape::Package, score * 0.8);
        }
    }
    let (at, score) = matcher.score(&Shape::Path.chunks(space, name));
    if at > length(space.path) {
        return (Shape::Bare, score);
    }
    if ends_in_name && at >= length(space.path) - length(space.name) {
        return (Shape::Package, score);
    }
    (Shape::Path, score * 0.6)
}

/// The length of `text` in bytes, as Go's `int`.
fn length(text: &str) -> i64 {
    i64::try_from(text.len()).unwrap_or(i64::MAX)
}
