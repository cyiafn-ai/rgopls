//! Where an import path leads without modules: the search of Go's
//! `build.Import` through GOROOT and GOPATH, and the two rewritings of
//! an import path that the `go` command does before it, for a `vendor`
//! directory above the importer and for a `go.mod` file that leaves a
//! version out of the path.

use std::borrow::Cow;
use std::rc::Rc;

use gopath::join;
use gosyntax::literal::{quote, unquote_bytes};
use gounicode::is_space;

use super::files::{Files, Kind};
use super::needs::{NeedsGo, Step};
use super::package::Loading;
use super::paths::{in_dir, parent};
use super::session::Session;

/// The `src` directory of GOROOT or of GOPATH that the directory `dir`
/// is below: where Go's `Root` of a package is, for a package that has
/// one. The package of a directory that keeps the name of a directory
/// has none, and such a directory below a `src` directory is left to
/// the `go` command.
fn source_of<F: Files>(session: &Session<'_, F>, dir: &str) -> Option<String> {
    let is_below = |source: &&String| in_dir(dir, source).is_some_and(|rest| rest != ".");
    session.sources.iter().find(is_below).cloned()
}

/// What the search for a package gives.
#[derive(Debug)]
pub enum Place {
    /// The directory of the package.
    Dir(String),
    /// Nothing, and these are the directories that were looked at: the
    /// one of GOROOT, then those of GOPATH.
    Nowhere(Vec<String>),
}

/// Go's `build.Import` for the path `path` without a look at `vendor`
/// directories: the first directory of that name in GOROOT and then in
/// GOPATH. For a path that starts with `vendor` the `go` command looks
/// in GOPATH first where the importer is outside GOROOT, and keeps one
/// answer for all importers, the one for the importer it reads first.
/// Where both have the directory the listing is left to it.
pub fn find<F: Files>(session: &mut Session<'_, F>, path: &str) -> Step<Place> {
    let sources = Rc::clone(&session.sources);
    let is_raced = path.starts_with("vendor/");
    let mut found = None;
    let mut tried = Vec::new();
    for (index, source) in sources.iter().enumerate() {
        let dir = join(source, path);
        if !session.tree.is_dir(&dir)? {
            tried.push(dir);
            continue;
        }
        if found.is_some() {
            return Err(NeedsGo::VendorTwice);
        }
        found = Some(dir);
        if !is_raced || index > 0 {
            break;
        }
    }
    Ok(found.map_or(Place::Nowhere(tried), Place::Dir))
}

/// A `vendor` directory above a package, and the directory a package
/// would have in it.
struct Vendored {
    /// How much of the directory of the importer leads to the directory
    /// that has `vendor`.
    above: usize,
    /// The directory of the package.
    dir: String,
}

/// Where the `vendor` directories at and above `dir`, a directory under
/// the `src` directory `source`, would have the package `path`, the
/// nearest first.
fn vendored<F: Files>(
    session: &mut Session<'_, F>,
    (dir, source): (&str, &str),
    path: &str,
) -> Step<Vec<Vendored>> {
    let floor = source.len();
    let mut places = Vec::new();
    let mut at = dir;
    while at.len() >= floor {
        if session.tree.is_dir(&join(at, "vendor"))? {
            let above = at.len();
            let dir = join(&join(at, "vendor"), path);
            places.push(Vendored { above, dir });
        }
        at = parent(at);
    }
    Ok(places)
}

/// Go's `hasGoFiles`: whether an entry of `dir` that is no directory is
/// named as a Go file.
fn has_go_files<F: Files>(session: &mut Session<'_, F>, dir: &str) -> Step<bool> {
    let Some(id) = session.tree.open(dir)? else {
        return Ok(false);
    };
    let entries = session.tree.dir(id).map_or(&[][..], |dir| &dir.entries);
    let is_go =
        |entry: &super::files::Entry| entry.kind != Kind::Dir && entry.name.ends_with(".go");
    Ok(entries.iter().any(is_go))
}

/// The `vendor` directories that Go's `build.Import` names in its error
/// for the package `path`, which the importer in `dir` asked for and
/// nothing has: where each `vendor` directory above the importer would
/// have the package. `go/build` looks there only for an importer below
/// a `src` directory and not below a `testdata` directory.
pub fn tried_vendor<F: Files>(
    session: &mut Session<'_, F>,
    dir: &str,
    path: &str,
) -> Step<Vec<String>> {
    let Some(source) = source_of(session, dir) else {
        return Ok(Vec::new());
    };
    let below = in_dir(dir, &source).unwrap_or_default();
    if below.starts_with("testdata/") || below.contains("/testdata/") {
        return Ok(Vec::new());
    }
    let places = vendored(session, (dir, &source), path)?;
    Ok(places.into_iter().map(|place| place.dir).collect())
}

/// Whether `element` is a major version such as `v2`: Go's
/// `isVersionElement`.
fn is_version_element(element: &str) -> bool {
    let digits = element.strip_prefix('v').unwrap_or_default();
    !digits.is_empty()
        && !digits.starts_with('0')
        && digits != "1"
        && digits.bytes().all(|digit| digit.is_ascii_digit())
}

/// Where the last element of `path` after the first that is a major
/// version starts, at its slash, and where it ends: Go's
/// `findVersionElement`.
fn find_version_element(path: &str) -> Option<(usize, usize)> {
    let mut end = path.len();
    for (at, _) in path.rmatch_indices('/') {
        let element = path.get(at.saturating_add(1)..end).unwrap_or_default();
        if is_version_element(element) {
            return Some((at, end));
        }
        end = at;
    }
    None
}

/// What the `go.mod` file of a directory says its module is, as the
/// `go` command reads it without modules.
#[derive(Debug, PartialEq, Eq)]
enum Declares {
    /// There is no file, or no `module` line that names a module.
    Nothing,
    /// The module path.
    Module(String),
    /// A module path that is no text, which no import path is.
    Unnamed,
}

/// Go's `goModPath` for the contents `data` of a `go.mod` file: the
/// first line that starts with `module` and a space, read without the
/// parser of `go.mod` files.
fn declared(data: &[u8]) -> Declares {
    let word = b"module ";
    let start = if data.starts_with(word) {
        Some(0)
    } else {
        let lines = data.windows(word.len().saturating_add(1));
        let is_line = |window: &[u8]| window.first() == Some(&b'\n') && window.ends_with(word);
        lines
            .enumerate()
            .find(|(_, window)| is_line(window))
            .map(|(at, _)| at.saturating_add(1))
    };
    let Some(rest) = start.and_then(|start| data.get(start.saturating_add(word.len())..)) else {
        return Declares::Nothing;
    };
    let line = rest.split(|byte| *byte == b'\n').next().unwrap_or_default();
    // A text that is no UTF-8 is no import path. Go reads it with the
    // mark for a broken character where it breaks, as is done here.
    let text = String::from_utf8_lossy(line);
    let is_text = matches!(text, Cow::Borrowed(_));
    let path = text.trim_matches(is_space);
    let unquoted = if path.starts_with('"') {
        let Ok(unquoted) = unquote_bytes(path.as_bytes()) else {
            return Declares::Nothing;
        };
        unquoted
    } else {
        Cow::Borrowed(path.as_bytes())
    };
    match str::from_utf8(&unquoted) {
        Ok("") => Declares::Nothing,
        Ok(path) if is_text => Declares::Module(path.into()),
        Ok(_) | Err(_) => Declares::Unnamed,
    }
}

/// Go's `goModPath`: what the `go.mod` file of the directory `dir`
/// declares.
fn go_mod_path<F: Files>(session: &mut Session<'_, F>, dir: &str) -> Step<Declares> {
    let file = join(dir, "go.mod");
    if !session.tree.is_file(&file)? {
        return Ok(Declares::Nothing);
    }
    Ok(declared(&session.tree.read(&file)?))
}

/// The directory that Go's `build.Import` finds for `path` where no
/// directory asks: none for a path that it refuses.
fn dir_of<F: Files>(session: &mut Session<'_, F>, path: &str) -> Step<Option<String>> {
    if path.is_empty() || path.starts_with('/') {
        return Ok(None);
    }
    Ok(match find(session, path)? {
        Place::Dir(dir) => Some(dir),
        Place::Nowhere(_) => None,
    })
}

/// Go's `moduleImportPath`: the path that the import `path` of a
/// package in `dir`, below the `src` directory `source`, stands for
/// where a `go.mod` file is above the package. A path such as
/// `x/y/v2/z` that names no directory is read as `x/y/z` where the
/// `go.mod` file of `x/y` declares the module `x/y/v2`.
fn module_import_path<F: Files>(
    session: &mut Session<'_, F>,
    (dir, source): (&str, &str),
    path: &str,
) -> Step<String> {
    if find_version_element(path).is_none() {
        return Ok(path.into());
    }
    let mut at = dir;
    while go_mod_path(session, at)? == Declares::Nothing {
        if at.len() <= source.len() {
            return Ok(path.into());
        }
        at = parent(at);
    }
    if dir_of(session, path)?.is_some() {
        return Ok(path.into());
    }
    let mut limit = path.len();
    while let Some((slash, end)) = find_version_element(path.get(..limit).unwrap_or_default()) {
        let (above, versioned) = (
            path.get(..slash).unwrap_or_default(),
            path.get(..end).unwrap_or_default(),
        );
        if let Some(dir) = dir_of(session, above)? {
            match go_mod_path(session, &dir)? {
                Declares::Module(module) if module == versioned => {
                    let below = path.get(end..).unwrap_or_default();
                    return Ok(format!("{above}{below}"));
                }
                Declares::Module(_) | Declares::Unnamed => break,
                Declares::Nothing => {}
            }
        }
        limit = slash;
    }
    Ok(path.into())
}

/// Go's `resolveImportPath` without modules: the path of the package
/// that the import `path` of `importer` names. A package below a `src`
/// directory takes a package from a `vendor` directory above it, and a
/// path with a version may lose the version there. Go does not ask
/// whether `path` names a directory: the second walk does that before
/// it comes here, and the test imports of a package that is not on the
/// command line do not.
pub fn resolve_import_path<F: Files>(
    session: &mut Session<'_, F>,
    importer: &Loading,
    path: &str,
) -> Step<String> {
    let (from, dir) = (&*importer.public.import_path, &*importer.public.dir);
    let Some(source) = source_of(session, dir) else {
        return Ok(path.into());
    };
    for place in vendored(session, (dir, &source), path)? {
        if !has_go_files(session, &place.dir)? {
            continue;
        }
        // Go cuts from the import path of the importer as many bytes
        // as it cut from its directory.
        let chopped = dir.len().saturating_sub(place.above);
        if chopped == from.len().saturating_add(1) {
            return Ok(format!("vendor/{path}"));
        }
        let kept = from.len().checked_sub(chopped);
        let kept = kept.and_then(|kept| from.get(..kept));
        return Ok(format!("{}/vendor/{path}", kept.ok_or(NeedsGo::Internal)?));
    }
    module_import_path(session, (dir, &source), path)
}

/// The error of Go's `build.Import` for the package `path` that
/// neither GOROOT nor GOPATH has. `vendor` and `tried` are the
/// directories it looked at: in `vendor` directories, then in GOROOT,
/// then in GOPATH.
pub fn not_found(path: &str, vendor: &[String], tried: &[String]) -> String {
    let mut text = format!("cannot find package {} in any of:", quote(path));
    let mut add = |dir: &str, origin: &str| {
        text.push_str("\n\t");
        text.push_str(dir);
        text.push_str(origin);
    };
    let first = |index: usize, origin: &'static str| if index == 0 { origin } else { "" };
    for (index, dir) in vendor.iter().enumerate() {
        add(dir, first(index, " (vendor tree)"));
    }
    let (goroot, gopath) = tried
        .split_first()
        .map_or((None, tried), |(goroot, gopath)| (Some(goroot), gopath));
    if let Some(goroot) = goroot {
        add(goroot, " (from $GOROOT)");
    }
    for (index, dir) in gopath.iter().enumerate() {
        add(dir, first(index, " (from $GOPATH)"));
    }
    if gopath.is_empty() {
        add(
            "($GOPATH not set. For more details see: 'go help gopath')",
            "",
        );
    }
    text
}

#[cfg(test)]
mod tests {
    use super::{Declares, declared, find_version_element, not_found};

    #[test]
    fn a_version_element_is_a_v_and_a_number_from_two() {
        // Answers of Go's `findVersionElement`.
        for (path, wanted) in [
            ("a/v2", Some((1, 4))),
            ("a/v2/b", Some((1, 4))),
            ("a/v10", Some((1, 5))),
            ("a/v2/b/v3/c", Some((6, 9))),
            ("v2/a", None),
            ("a/v1", None),
            ("a/v0", None),
            ("a/v02", None),
            ("a/v2x", None),
            ("a/v", None),
            ("a/b", None),
        ] {
            assert_eq!(find_version_element(path), wanted, "{path}");
        }
    }

    #[test]
    fn a_module_line_is_read_without_a_parser() {
        // Answers of Go's `goModPath`.
        let module = |path: &str| Declares::Module(path.into());
        for (data, wanted) in [
            (&b"module x/y\n"[..], module("x/y")),
            (b"module x/y", module("x/y")),
            (b"// c\nmodule  x/y \r\n", module("x/y")),
            (b"go 1.2\nmodule \"x/y\"\nmodule z\n", module("x/y")),
            (b"module \"x\\u002fy\"", module("x/y")),
            (b"module x y", module("x y")),
            (b" module x\n", Declares::Nothing),
            (b"module\tx\n", Declares::Nothing),
            (b"module \n", Declares::Nothing),
            (b"module \"\"\n", Declares::Nothing),
            (b"module \"x\n", Declares::Nothing),
            (b"module (\n\tx\n)\n", module("(")),
            (b"module \xff\n", Declares::Unnamed),
            (b"module \"\\xff\"\n", Declares::Unnamed),
            (b"", Declares::Nothing),
        ] {
            assert_eq!(declared(data), wanted, "{}", data.escape_ascii());
        }
    }

    #[test]
    fn a_package_that_is_nowhere_names_where_go_looked() {
        let tried = [
            "/go/src/x".to_owned(),
            "/p/src/x".to_owned(),
            "/q/src/x".to_owned(),
        ];
        assert_eq!(
            not_found("x", &[], &tried),
            "cannot find package \"x\" in any of:\n\
             \t/go/src/x (from $GOROOT)\n\
             \t/p/src/x (from $GOPATH)\n\
             \t/q/src/x"
        );
        let vendor = ["/p/src/a/vendor/x".to_owned(), "/p/src/vendor/x".to_owned()];
        assert_eq!(
            not_found("x", &vendor, &tried[..1]),
            "cannot find package \"x\" in any of:\n\
             \t/p/src/a/vendor/x (vendor tree)\n\
             \t/p/src/vendor/x\n\
             \t/go/src/x (from $GOROOT)\n\
             \t($GOPATH not set. For more details see: 'go help gopath')"
        );
    }
}
