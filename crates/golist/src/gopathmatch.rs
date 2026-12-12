//! What the patterns of a command line name without modules: Go's
//! `search.ImportPathsQuiet`, with its two walks, the one over the
//! directories of a pattern that names directories and the one over
//! GOROOT and GOPATH for a pattern that names packages.

use std::collections::HashSet;
use std::rc::Rc;

use gobuild::Fault;
use gopath::join;

use super::files::{Files, Kind};
use super::needs::{NeedsGo, Step};
use super::paths::{base, in_dir, is_standard_import_path};
use super::pattern::{Matcher, Pattern, TreeMatcher};
use super::roots::{Matched, matches_with, walk_dirs};
use super::session::Session;

/// Whether the path `below` of a directory under a `src` directory
/// has a `testdata` element: the `inTestdata` of Go's `build.Import`.
fn in_testdata(below: &str) -> bool {
    below.split('/').any(|element| element == "testdata")
}

/// The import path that the directory `abs` has in GOROOT or in GOPATH,
/// or `None` for a directory that has none, whose package is named
/// after the directory: Go's `ImportDir` that only finds. A directory
/// in GOROOT or in GOPATH has none where it is the `src` directory
/// itself, is below `testdata`, or comes after a directory of the same
/// import path in GOROOT or in an earlier entry of GOPATH. The second
/// walk leaves such a directory to the `go` command where the command
/// line names it from the working directory (`gopathmode::lookup`),
/// and refuses it as the `go` command does where it names a whole
/// path.
fn import_path_of<F: Files>(session: &mut Session<'_, F>, abs: &str) -> Step<Option<String>> {
    let sources = Rc::clone(&session.sources);
    for (index, source) in sources.iter().enumerate() {
        let Some(below) = in_dir(abs, source) else {
            continue;
        };
        if below == "." || in_testdata(below) {
            return Ok(None);
        }
        for earlier in sources.iter().take(index) {
            if session.tree.is_dir(&join(earlier, below))? {
                return Ok(None);
            }
        }
        return Ok(Some(below.into()));
    }
    Ok(None)
}

/// The walk of Go's `MatchPackages` for one pattern.
struct Search {
    /// The pattern.
    pattern: Box<str>,
    /// What a name has to match, and what a directory has to match for
    /// the walk to go below it. There is none for a pattern that names
    /// a set of packages, which every name matches.
    wanted: Option<(Matcher, TreeMatcher)>,
    /// The names that were looked at. A name of GOROOT hides the same
    /// name of GOPATH, and one entry of GOPATH hides the next.
    have: HashSet<Box<str>>,
}

impl Search {
    /// Whether the walk goes into the directory `name`, whose last
    /// element is `element`.
    fn wants(&self, name: &str, element: &str) -> bool {
        let is_hidden =
            element.starts_with('.') || element.starts_with('_') || element == "testdata";
        // `std` is the standard library alone, without its commands.
        let is_outside_std =
            *self.pattern == *"std" && (!is_standard_import_path(name) || name == "cmd");
        let can_match = |(_, tree): &(Matcher, TreeMatcher)| tree.can_match(name);
        !is_hidden && !is_outside_std && self.wanted.as_ref().is_none_or(can_match)
    }

    /// Walks the directories of the `src` directory `source` from the
    /// directory `top` in it, and adds the packages that match to
    /// `matched`.
    fn walk<F: Files>(
        &mut self,
        session: &mut Session<'_, F>,
        matched: &mut Matched,
        (source, top): (&str, &str),
    ) -> Step<()> {
        // The walk names the directory it starts in as it was asked
        // for, with the slash at its end.
        let mut pending = vec![(top.to_owned(), Kind::Dir)];
        while let Some((name, kind)) = pending.pop() {
            let abs = join(source, &name);
            let is_wanted = name.is_empty() || self.wants(&name, base(&name));
            // The `go` command warns about a link to a directory.
            let is_link = kind != Kind::Dir;
            if is_link && is_wanted && self.pattern.contains("...") {
                return Err(NeedsGo::Irregular(abs.into()));
            }
            if is_link || !is_wanted {
                continue;
            }
            let Some(id) = session.tree.open(&abs)? else {
                continue;
            };
            let below = session.tree.dir(id).map_or_else(Vec::new, |dir| {
                let entries = dir.entries.iter().rev();
                let followed = entries.filter(|entry| entry.kind != Kind::File);
                followed
                    .map(|entry| (join_name(&name, &entry.name), entry.kind))
                    .collect()
            });
            pending.extend(below);
            // The `src` directory itself holds no package.
            if name.is_empty() || !self.have.insert(name.as_str().into()) {
                continue;
            }
            if let Some((matcher, _)) = &self.wanted
                && !matcher.matches(&name)
            {
                continue;
            }
            let Some(package) = session.import_walked(&abs)? else {
                continue;
            };
            if matches!(package.fault, Some(Fault::NoGo(_))) {
                continue;
            }
            // A program that the commands of GOROOT keep a copy of is
            // none of them.
            let is_copy = name.starts_with("cmd/vendor") && *package.name == *"main";
            if *self.pattern == *"cmd" && is_copy {
                continue;
            }
            matched.packages.push(name.into());
        }
        Ok(())
    }
}

/// The name of the entry `entry` of the directory `name` of a walk.
fn join_name(name: &str, entry: &str) -> String {
    if name.is_empty() {
        entry.into()
    } else {
        join(name, entry)
    }
}

/// Go's `MatchPackages`: the packages of GOROOT and GOPATH that the
/// pattern of `matched` names, one that has a wildcard or names a set
/// of packages.
fn match_packages<F: Files>(session: &mut Session<'_, F>, matched: &mut Matched) -> Step<()> {
    let pattern = matched.pattern.text.clone();
    let wanted =
        (!matched.pattern.is_meta()).then(|| (Matcher::new(&pattern), TreeMatcher::new(&pattern)));
    // `builtin` is there for its documentation only, and without cgo
    // the package of cgo is passed over.
    let mut have: HashSet<Box<str>> = HashSet::from(["builtin".into()]);
    if !session.request.context.cgo_enabled {
        have.insert("runtime/cgo".into());
    }
    let mut search = Search {
        pattern,
        wanted,
        have,
    };
    let sources = Rc::clone(&session.sources);
    for (index, source) in sources.iter().enumerate() {
        let of_goroot = matches!(&*search.pattern, "std" | "cmd");
        if (of_goroot && index > 0) || !session.tree.is_dir(source)? {
            continue;
        }
        let top = if *search.pattern == *"cmd" {
            "cmd/"
        } else {
            ""
        };
        if !session.tree.is_dir(&join(source, top))? {
            // A GOROOT without its commands is no GOROOT of Go's.
            return Err(NeedsGo::Pattern(search.pattern));
        }
        search.walk(session, matched, (source, top))?;
    }
    Ok(())
}

/// The packages of one pattern.
fn match_pattern<F: Files>(session: &mut Session<'_, F>, pattern: Pattern) -> Step<Matched> {
    let mut matched = Matched::of(pattern);
    let is_literal = matched.pattern.is_literal();
    if !matched.pattern.is_local() {
        if is_literal {
            matched.packages.push(matched.pattern.text.clone());
        } else {
            match_packages(session, &mut matched)?;
        }
        return Ok(matched);
    }
    let dirs = if is_literal {
        vec![matched.pattern.text.to_string()]
    } else {
        walk_dirs(session, &mut matched)?
    };
    for dir in dirs {
        // A directory of GOROOT or GOPATH is the package of its import
        // path. Any other stays as it is written, and the second walk
        // makes its import path, or refuses a whole path.
        let abs = session.request.absolute(&dir);
        let package = import_path_of(session, &abs)?.unwrap_or(dir);
        matched.packages.push(package.into());
    }
    Ok(matched)
}

/// Go's `ImportPathsQuiet`: what the patterns of the request name
/// without modules.
pub fn matches<F: Files>(session: &mut Session<'_, F>) -> Step<Vec<Matched>> {
    matches_with(session, match_pattern)
}

#[cfg(test)]
mod tests {
    use super::in_testdata;

    #[test]
    fn a_testdata_element_is_found_anywhere_in_a_path() {
        // Answers of the `inTestdata` of Go's `build.Import`.
        for (below, wanted) in [
            ("testdata", true),
            ("testdata/a", true),
            ("a/testdata", true),
            ("a/testdata/b", true),
            ("a/testdatas", false),
            ("mytestdata/a", false),
        ] {
            assert_eq!(in_testdata(below), wanted, "{below}");
        }
    }
}
