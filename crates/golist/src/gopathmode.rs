//! A listing without modules, which the `go` command calls GOPATH mode:
//! what the patterns name and what an import path resolves to there.
//!
//! The `go` command works without modules where GO111MODULE is `off`,
//! or `auto` and no `go.mod` file is above the working directory. There
//! is no first walk then. A directory is a package of its own, named
//! after its path, and every other import is looked for in GOROOT and
//! in the directories of GOPATH. What a directory of GOPATH holds is
//! left to the `go` command.

use gopath::{clean, is_abs, join};
use gosyntax::literal::{quote, quote_bytes};
use gounicode::{is_print, is_space};

use super::fault::DataFault;
use super::files::{Files, Kind};
use super::loader::{Import, Loader};
use super::needs::{NeedsGo, Step};
use super::package::{Loading, PackageId};
use super::paths::{in_dir, is_local_import, parent};
use super::pattern::Pattern;
use super::request::Request;
use super::resolve::{Found, Lookup};
use super::roots::Matched;
use super::session::Session;

/// The `src` directories of GOPATH for `request`: Go's `gopath` of a
/// build context. An entry that the `go` command stops at or warns
/// about is left to it.
pub fn sources(request: &Request<'_>) -> Step<Vec<String>> {
    let goroot = clean(request.toolchain.goroot);
    let entries = request.gopath.iter().filter(|entry| !entry.is_empty());
    let source = |entry: &&str| {
        if !is_abs(entry) || clean(entry) == goroot {
            return Err(NeedsGo::GopathEntry((*entry).into()));
        }
        Ok(join(entry, "src"))
    };
    entries.map(source).collect()
}

/// Leaves a directory in GOROOT or in GOPATH to the `go` command, which
/// gives it the import path it has there.
fn outside<F: Files>(session: &Session<'_, F>, dir: &str) -> Step<()> {
    let goroot = [&session.goroot_src];
    let mut sources = goroot.into_iter().chain(&session.gopath_src);
    if sources.any(|source| in_dir(dir, source).is_some()) {
        return Err(NeedsGo::InGopath);
    }
    Ok(())
}

/// Go's `ImportPathsQuiet`: what the patterns of the request name
/// without modules. A directory stays as it is written, and the second
/// walk makes its import path.
pub fn matches<F: Files>(session: &Session<'_, F>) -> Step<Vec<Matched>> {
    let written = session.request.patterns;
    let patterns: Vec<Pattern> = if written.is_empty() {
        vec![Pattern::clean(".")]
    } else {
        written.iter().map(|text| Pattern::clean(text)).collect()
    };
    let matched = |pattern: Pattern| {
        if !pattern.is_literal() {
            return Err(NeedsGo::Pattern(pattern.text));
        }
        if pattern.is_local() {
            outside(session, &session.request.absolute(&pattern.text))?;
        }
        Ok(Matched {
            packages: vec![pattern.text.clone()],
            pattern,
            fault: None,
        })
    };
    patterns.into_iter().map(matched).collect()
}

/// Go's `makeImportValid`: what a character of a directory is in the
/// import path made of it.
fn valid(ch: char) -> char {
    let is_illegal = "!\"#$%&'()*,:;<=>?[\\]^{|}`\u{fffd}".contains(ch);
    // Every space that Go calls graphic is a space for it too, so what
    // prints is all that counts.
    if !is_print(ch) || is_space(ch) || is_illegal {
        '_'
    } else {
        ch
    }
}

/// Go's `dirToImportPath`: the import path of a package that is named
/// by its directory.
fn dir_to_import_path(dir: &str) -> String {
    let mapped: String = dir.chars().map(valid).collect();
    join("_", &mapped)
}

/// A `vendor` directory above a package of GOROOT, and the directory a
/// package would have in it.
struct Vendored {
    /// How much of the directory of the importer leads to the directory
    /// that has `vendor`.
    above: usize,
    /// The directory of the package.
    dir: String,
}

/// Where the `vendor` directories at and above `dir`, a directory under
/// `GOROOT/src`, would have the package `path`, the nearest first.
fn vendored<F: Files>(session: &mut Session<'_, F>, dir: &str, path: &str) -> Step<Vec<Vendored>> {
    let floor = session.goroot_src.len();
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

/// Whether an element of `path` after the first is a major version such
/// as `v2`: Go's `findVersionElement`.
fn has_version_element(path: &str) -> bool {
    let is_version = |element: &str| {
        let digits = element.strip_prefix('v').unwrap_or_default();
        !digits.is_empty()
            && !digits.starts_with('0')
            && digits != "1"
            && digits.bytes().all(|digit| digit.is_ascii_digit())
    };
    path.split('/').skip(1).any(is_version)
}

/// Go's `resolveImportPath` without modules: the path of the package
/// that the import `path` of `importer` names. A package of GOROOT
/// takes a package from a `vendor` directory above it, and no other
/// package has one here. Go does not ask whether `path` names a
/// directory: the second walk does that before it comes here, and the
/// test imports of a package that is not on the command line do not.
pub fn resolve_import_path<F: Files>(
    session: &mut Session<'_, F>,
    importer: &Loading,
    path: &str,
) -> Step<String> {
    let (from, dir) = (&*importer.public.import_path, &*importer.public.dir);
    if in_dir(dir, &session.goroot_src).is_none() {
        return Ok(path.into());
    }
    for place in vendored(session, dir, path)? {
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
    // GOROOT has a `go.mod` file, so the `go` command looks for a
    // module that leaves a version out of the path, unless the path
    // names a directory as it is.
    if has_version_element(path) && !session.tree.is_dir(&join(&session.goroot_src, path))? {
        return Err(NeedsGo::Versioned(path.into()));
    }
    Ok(path.into())
}

/// The error of Go's `build.Import` for a package that neither GOROOT
/// nor GOPATH has. `goroot` and `gopath` are the directories it looked
/// in.
fn not_found(path: &str, goroot: &str, gopath: &[String]) -> String {
    let mut text = format!("cannot find package {} in any of:", quote(path));
    let mut add = |dir: &str, origin: &str| {
        text.push_str("\n\t");
        text.push_str(dir);
        text.push_str(origin);
    };
    add(goroot, " (from $GOROOT)");
    for (index, dir) in gopath.iter().enumerate() {
        add(dir, if index == 0 { " (from $GOPATH)" } else { "" });
    }
    if gopath.is_empty() {
        add(
            "($GOPATH not set. For more details see: 'go help gopath')",
            "",
        );
    }
    text
}

/// What the import `path` of `importer`, or of the command line,
/// resolves to without modules: the resolving half of Go's
/// `loadPackageData` with the search of `build.Import`.
pub fn lookup<F: Files>(
    session: &mut Session<'_, F>,
    importer: Option<&Loading>,
    path: &str,
) -> Step<Lookup> {
    let found = |path: String, dir: String| Lookup {
        path: path.into(),
        found: Found {
            dir: Some(dir.into()),
            ..Found::default()
        },
    };
    if is_local_import(path) {
        let from = importer.map_or(session.request.dir, |importer| &*importer.public.dir);
        let dir = join(from, path);
        outside(session, &dir)?;
        return Ok(found(dir_to_import_path(&dir), dir));
    }
    let resolved = match importer {
        Some(importer) => resolve_import_path(session, importer, path)?,
        None => path.into(),
    };
    let refused = |text: String| Lookup {
        path: resolved.as_str().into(),
        found: Found::refused(text),
    };
    if resolved.starts_with('/') {
        let quoted = quote(&resolved);
        return Ok(refused(format!(
            "import {quoted}: cannot import absolute path"
        )));
    }
    let in_goroot = join(&session.goroot_src, &resolved);
    if session.tree.is_dir(&in_goroot)? {
        return Ok(found(resolved, in_goroot));
    }
    let mut in_gopath = Vec::with_capacity(session.gopath_src.len());
    for source in &session.gopath_src {
        let dir = join(source, &resolved);
        if session.tree.is_dir(&dir)? {
            return Err(NeedsGo::InGopath);
        }
        in_gopath.push(dir);
    }
    // For an importer in GOROOT Go's error also names the `vendor`
    // directories above it. Go keeps one error for a path, the one of
    // the importer it reads first.
    let dir = importer.map(|importer| &*importer.public.dir);
    if dir.is_some_and(|dir| in_dir(dir, &session.goroot_src).is_some()) {
        return Err(NeedsGo::Lost);
    }
    Ok(refused(not_found(&resolved, &in_goroot, &in_gopath)))
}

/// What the import comment of a directory asks of the path it is
/// imported by: the check of Go's `loadPackageData`. Import comments
/// are read only without modules.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expected {
    /// The path that the comment names.
    comment: Box<[u8]>,
    /// Whether the path that the directory was first imported by is
    /// one the comment refuses.
    is_refused: bool,
}

impl Expected {
    /// Whether the comment refuses the import path `written`. A path
    /// through a `vendor` directory is never refused.
    fn refuses(comment: &[u8], written: &str) -> bool {
        let is_vendored = written.contains("/vendor/") || written.starts_with("vendor/");
        comment != written.as_bytes() && !is_vendored
    }

    /// What the comment of `built` asks, for a directory that is read
    /// without an error and first imported by the path `written`.
    pub(crate) fn of(built: &gobuild::Package, written: &str) -> Option<Box<Self>> {
        let comment = built.import_comment.as_deref()?;
        let is_refused = Self::refuses(comment, written);
        let comment = comment.into();
        built.fault.is_none().then(|| {
            Box::new(Self {
                comment,
                is_refused,
            })
        })
    }

    /// Go's error for the directory `dir`, where the comment refuses
    /// the path it was first imported by.
    pub(crate) fn fault(&self, dir: &str) -> Option<DataFault> {
        let expected = quote_bytes(&self.comment);
        let text = format!("code in directory {dir} expects import {expected}");
        self.is_refused.then(|| DataFault::Other(text.into()))
    }

    /// Leaves the listing to the `go` command where the comment does
    /// for the path `written` what it did not do for the first. The
    /// `go` command keeps one answer for a directory, the one for the
    /// path that it reads first, and it reads ahead of its listing.
    pub(crate) fn same_for(&self, written: &str) -> Step<()> {
        if Self::refuses(&self.comment, written) == self.is_refused {
            return Ok(());
        }
        Err(NeedsGo::ImportComment)
    }
}

/// Go's `cleanImport`: `path` cleaned, with the `./` it starts with.
fn clean_import(path: &str) -> String {
    let cleaned = clean(path);
    if path.starts_with("./") && cleaned != ".." && !cleaned.starts_with("../") {
        format!("./{cleaned}")
    } else {
        cleaned
    }
}

/// What Go's `loadImport` does without modules once the new package
/// `id` is loaded: an import path that is not clean is the error of
/// the package, in place of any it has.
pub fn check_canonical<F: Files>(
    loader: &mut Loader<'_, '_, F>,
    id: PackageId,
    import: &Import<'_>,
) -> Step<()> {
    let path = import.path;
    if loader.graph.is_some() || path == clean_import(path) {
        return Ok(());
    }
    let (written, wanted) = (quote(path), quote(&clean(path)));
    let text = format!("non-canonical import path {written}: should be {wanted}");
    let error = loader.add_error(text);
    loader.package(id)?.public.error = Some(error);
    loader.set_pos(error, import.pos)
}

#[cfg(test)]
mod tests {
    use super::{clean_import, dir_to_import_path, has_version_element, not_found};

    #[test]
    fn a_directory_makes_an_import_path() {
        // Answers of Go's `dirToImportPath`.
        for (dir, wanted) in [
            ("/a/b", "_/a/b"),
            ("/a b/c", "_/a_b/c"),
            ("/a:b/[c]", "_/a_b/_c_"),
            ("/a\u{a0}b/\u{1}", "_/a_b/_"),
            ("/\u{e9}t\u{e9}/\u{fffd}", "_/\u{e9}t\u{e9}/_"),
            ("/", "_"),
        ] {
            assert_eq!(dir_to_import_path(dir), wanted, "{dir}");
        }
    }

    #[test]
    fn a_version_element_is_a_v_and_a_number_from_two() {
        for (path, wanted) in [
            ("a/v2", true),
            ("a/v2/b", true),
            ("a/v10", true),
            ("v2/a", false),
            ("a/v1", false),
            ("a/v0", false),
            ("a/v02", false),
            ("a/v2x", false),
            ("a/v", false),
            ("a/b", false),
        ] {
            assert_eq!(has_version_element(path), wanted, "{path}");
        }
    }

    #[test]
    fn a_clean_import_keeps_its_dot() {
        // Answers of Go's `cleanImport`.
        for (path, wanted) in [
            ("./a", "./a"),
            ("./", "./."),
            ("./..", ".."),
            ("./../a", "../a"),
            ("a//b", "a/b"),
            ("a/", "a"),
            (".", "."),
        ] {
            assert_eq!(clean_import(path), wanted, "{path}");
        }
    }

    #[test]
    fn a_package_that_is_nowhere_names_where_go_looked() {
        let gopath = ["/p/src/x".to_owned(), "/q/src/x".to_owned()];
        assert_eq!(
            not_found("x", "/go/src/x", &gopath),
            "cannot find package \"x\" in any of:\n\
             \t/go/src/x (from $GOROOT)\n\
             \t/p/src/x (from $GOPATH)\n\
             \t/q/src/x"
        );
    }
}
