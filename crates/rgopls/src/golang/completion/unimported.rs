//! The packages the file does not import, offered by their names:
//! gopls's `unimportedPackages`, and the edits that import one.

use std::collections::HashSet;

use gosyntax::ast::Pos;
use protocol::Mapper;

use super::super::goimports::{Declined, Prefix, assumed_name};
use super::super::stdlib;
use super::candidate::{Candidate, Import, Made, MadeKind, make};
use super::deep::STD_SCORE;
use super::surround::surrounding;
use super::{Completer, ImportEdits, Known, Want};

/// What gopls offers where goimports' scan of the directories of
/// modules would decide which packages are offered.
pub(super) const BEYOND: &str = "rgopls: completion of packages outside the workspace and the standard library is not built yet";

/// What an item that adds an import to imports of another shape gets.
const SHAPE: &str =
    "rgopls: completion that adds an import to imports of this shape is not built yet";

/// How many packages the file does not import gopls offers at most.
const MAX_PACKAGES: usize = 5;

/// The relevance goimports gives a package of the standard library.
const MAX_RELEVANCE: f64 = 7.0;

/// The score of a package the file does not import, of goimports'
/// relevance `relevance`: gopls's `unimportedScore`.
fn score(relevance: f64) -> f64 {
    // Go rounds the product before the sum, with no fused step.
    let part = 0.1 * relevance;
    f64::midpoint(STD_SCORE, part)
}

/// Offers the packages whose names start with the prefix that the file
/// does not import, five at most and none whose name is in `seen`:
/// those of the view, the most relevant first, then those of the
/// standard library.
pub(super) fn packages(c: &mut Completer<'_>, seen: &HashSet<&str>) {
    let prefix = surrounding(c).prefix().to_owned();
    if prefix.is_empty() {
        return;
    }
    let Some(sources) = c.sources.unimported.as_ref() else {
        c.wants = Some(Want::Unimported);
        return;
    };
    let mut known: Vec<&Known> = sources
        .known
        .iter()
        .filter(|known| known.name.starts_with(&prefix))
        .collect();
    known.sort_by(|a, b| {
        let (left, right) = (a.relevance.unwrap_or(0.0), b.relevance.unwrap_or(0.0));
        right
            .partial_cmp(&left)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.path.cmp(&b.path))
    });
    let Some(count) = offer_known(c, &known, seen) else {
        return;
    };
    if let Some(beyond) = sources.beyond {
        c.refuse(beyond);
        return;
    }
    let matched: HashSet<&str> = known.iter().map(|known| known.path.as_str()).collect();
    let file_pkg = c
        .store
        .packages
        .get(c.pkg)
        .map_or("", |package| c.store.names.get(package.name));
    // gopls walks the packages of the standard library in the order of
    // a Go map and stops at the limit: where more match, its answer
    // changes from one request to the next. rgopls offers the first in
    // the order of their paths, one of the answers gopls may give.
    let std = stdlib::packages()
        .iter()
        .copied()
        .filter(|path| {
            let base = path.rsplit('/').next().unwrap_or(path);
            let dir = format!("{}/src/{path}", sources.goroot);
            let itself = base == file_pkg && parent(&sources.file) == dir;
            base.starts_with(&prefix)
                && !itself
                && can_use(&sources.file, &dir)
                && !seen.contains(base)
                && !matched.contains(path)
        })
        .take(MAX_PACKAGES.saturating_sub(count));
    for path in std {
        let base = path.rsplit('/').next().unwrap_or(path);
        offer(c, base, path, MAX_RELEVANCE);
    }
}

/// Offers the packages of the view in `known`, but those whose name is
/// in `seen`, and says how many. None where gopls stops there: at the
/// limit, or at a package whose relevance is not known here.
fn offer_known(c: &mut Completer<'_>, known: &[&Known], seen: &HashSet<&str>) -> Option<usize> {
    let mut count = 0;
    for known in known {
        if seen.contains(known.name.as_str()) {
            continue;
        }
        if count >= MAX_PACKAGES {
            return None;
        }
        let Some(relevance) = known.relevance else {
            c.refuse(BEYOND);
            return None;
        };
        offer(c, &known.name, &known.path, relevance);
        count += 1;
    }
    Some(count)
}

/// Offers the package of `path` by its name `ident`, with goimports'
/// relevance `relevance`. The import names it only where its path
/// does not suggest that name.
fn offer(c: &mut Completer<'_>, ident: &str, path: &str, relevance: f64) {
    let name = if *assumed_name(path.as_bytes()) == *ident.as_bytes() {
        String::new()
    } else {
        ident.to_owned()
    };
    let obj = make(
        c,
        Made {
            name: ident.to_owned(),
            typ: None,
            kind: MadeKind::PkgName,
            pkg: None,
            pos: Pos::NONE,
            stands_for: None,
            imported: Some(path.to_owned()),
        },
    );
    let mut cand = Candidate::new(obj, score(relevance), false);
    cand.imp = Some(Import {
        path: path.to_owned(),
        name,
    });
    c.deep.enqueue(cand);
}

/// The directory of the file at `path`.
fn parent(path: &str) -> &str {
    path.rsplit_once('/').map_or(".", |(dir, _)| dir)
}

/// Whether a file at `file` may import the package in `dir`, as far
/// as `internal` and `vendor` directories say: goimports' `CanUse`,
/// for paths that are clean and absolute.
pub(super) fn can_use(file: &str, dir: &str) -> bool {
    let tricky = |path: &str| {
        path.contains("/vendor/") || path.contains("/internal/") || path.ends_with("/internal")
    };
    if !tricky(dir) {
        return true;
    }
    let rel = relative(file, dir);
    let rel = rel
        .rfind("../")
        .and_then(|at| rel.get(at + 3..))
        .unwrap_or(&rel);
    !tricky(rel)
}

/// Go's `filepath.Rel` of two clean absolute paths.
fn relative(base: &str, target: &str) -> String {
    let parts = |path: &'_ str| -> Vec<String> {
        path.split('/')
            .filter(|part| !part.is_empty())
            .map(str::to_owned)
            .collect()
    };
    let (from, to) = (parts(base), parts(target));
    let common = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    let mut rel: Vec<String> = vec!["..".to_owned(); from.len() - common];
    rel.extend(to.into_iter().skip(common));
    if rel.is_empty() {
        ".".to_owned()
    } else {
        rel.join("/")
    }
}

/// The edits that import `imp` into the file, as ranges of the part of
/// it goimports formats and their text: gopls's `importEdits`. None
/// where goimports cannot parse that part, where gopls drops the item.
pub(super) fn import_edits(c: &mut Completer<'_>, imp: &Import) -> Option<ImportEdits> {
    let src = c.src();
    let prefix = c.import_prefix.get_or_insert_with(|| Prefix::read(src));
    let fixed = match prefix {
        Ok(prefix) => prefix.add(&imp.name, &imp.path),
        Err(declined) => Err(declined.clone()),
    };
    let fixed = match fixed {
        Ok(fixed) => fixed,
        Err(Declined::Unparsed(_)) => return None,
        Err(Declined::Unbuilt) => {
            c.refuse(SHAPE);
            return Some(Vec::new());
        }
    };
    let left = c.import_prefix.as_ref()?.as_ref().ok()?.left();
    let mapper = Mapper::new(left);
    fixed
        .edits
        .into_iter()
        .map(|edit| {
            let range = mapper.offset_range(edit.start, edit.end).ok()?;
            Some((range, edit.new))
        })
        .collect()
}
