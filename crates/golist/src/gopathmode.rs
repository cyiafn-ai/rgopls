//! A listing without modules, which the `go` command calls GOPATH mode:
//! what an import path resolves to there.
//!
//! The `go` command works without modules where GO111MODULE is `off`,
//! or `auto` and no `go.mod` file is above the working directory. There
//! is no first walk then. A directory outside GOROOT and GOPATH is a
//! package of its own, named after its path, and every other import is
//! looked for in GOROOT and in the directories of GOPATH.

use std::rc::Rc;

use gopath::{clean, is_abs, join};
use gosyntax::literal::{quote, quote_bytes};
use gounicode::{is_print, is_space};

use super::fault::DataFault;
use super::files::Files;
use super::gopathfind::{Place, find, not_found, resolve_import_path, tried_vendor};
use super::loader::{Import, Loader};
use super::needs::{NeedsGo, Step};
use super::package::{Loading, PackageId};
use super::paths::{in_dir, is_local_import};
use super::request::Request;
use super::resolve::{Found, Lookup};
use super::session::Session;

/// Leaves the listing to the `go` command where an entry of GOPATH
/// stops it as it starts, or has it warn: one that is no whole path,
/// and GOROOT. It looks at them with modules and without.
pub fn check_entries(request: &Request<'_>) -> Step<()> {
    let goroot = clean(request.toolchain.goroot);
    let is_refused =
        |entry: &&&str| !entry.is_empty() && (!is_abs(entry) || clean(entry) == goroot);
    let refused = request.gopath.iter().find(is_refused);
    refused.map_or(Ok(()), |entry| Err(NeedsGo::GopathEntry((*entry).into())))
}

/// The `src` directories of GOROOT and then of GOPATH for `request`:
/// Go's `SrcDirs` of a build context, for entries that
/// [`check_entries`] let pass. An entry
/// whose `src` directory is inside another or has another inside it,
/// GOROOT's too, is left to the `go` command: a directory has two
/// import paths there.
pub fn sources(request: &Request<'_>) -> Step<Vec<String>> {
    let mut all = vec![request.goroot_src()];
    for entry in request.gopath.iter().filter(|entry| !entry.is_empty()) {
        let source = join(entry, "src");
        let is_nested =
            |known: &String| in_dir(&source, known).is_some() || in_dir(known, &source).is_some();
        if all.iter().any(is_nested) {
            return Err(NeedsGo::GopathEntry((*entry).into()));
        }
        all.push(source);
    }
    Ok(all)
}

/// Leaves a directory in GOROOT or in GOPATH that an import names by
/// its directory to the `go` command. The package keeps the name of the
/// directory there, and the `go` command stops over what it imports.
fn outside<F: Files>(session: &Session<'_, F>, dir: &str) -> Step<()> {
    let sources = Rc::clone(&session.sources);
    if sources.iter().any(|source| in_dir(dir, source).is_some()) {
        return Err(NeedsGo::InGopath);
    }
    Ok(())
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

/// Keeps the error `text` of the package `path`, which is nowhere, if
/// it is the first, and leaves the listing to the `go` command if it is
/// another than the first. Go keeps one error for a path, the one of
/// the importer it reads first, and it reads ahead of its listing.
fn miss<F: Files>(session: &mut Session<'_, F>, path: &str, text: &str) -> Step<()> {
    match session.missed.get(path) {
        Some(first) if **first != *text => Err(NeedsGo::Lost),
        Some(_) => Ok(()),
        None => {
            session.missed.insert(path.into(), text.into());
            Ok(())
        }
    }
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
    let tried = match find(session, &resolved)? {
        Place::Dir(dir) => return Ok(found(resolved, dir)),
        Place::Nowhere(tried) => tried,
    };
    // Where the `go` command found no `vendor` directory with the
    // package for an importer, `go/build` looks again, and names the
    // directories in its error.
    let vendor = match importer {
        Some(importer) if resolved == path => tried_vendor(session, &importer.public.dir, path)?,
        Some(_) | None => Vec::new(),
    };
    let text = not_found(&resolved, &vendor, &tried);
    miss(session, &resolved, &text)?;
    Ok(refused(text))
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
    use super::{clean_import, dir_to_import_path};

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
}
