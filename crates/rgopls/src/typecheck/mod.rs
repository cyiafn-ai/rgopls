//! The types of the packages of a view: gopls's `typeCheckBatch`,
//! which checks a package after the packages it imports and keeps
//! what it found for as long as nothing the check read has changed.

mod findings;
pub(crate) mod import;
mod rows;
#[cfg(test)]
mod tests;
mod version;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gocheck::{Checked, Config, Source, check};
use gosyntax::ast::Pos;
use gotypes::{PkgId, Store};

use self::findings::Sources;
pub use self::findings::{Finder, Finding, Related};
use self::import::Imports;
use self::rows::Rows;
use self::version::go_version;
use crate::golang::File;
use crate::metadata::{Graph, Id, Import, Package, Uri};
use crate::views::ViewType;

/// What tells one text of a file from another.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stamp {
    /// The file is read from disk, where gopls takes it for
    /// unchanged until it is told otherwise: this is the number of
    /// the last time it was told so.
    Disk(u64),
    /// The editor has the file open, in the text with this number.
    Open(u64),
}

/// Where the files of the packages are read from.
pub trait Texts {
    /// The text of the file `uri`, or nothing where it cannot be read.
    fn read(&self, uri: &str) -> Option<Text<'_>>;

    /// Which text of the file `uri` that is.
    fn stamp(&self, uri: &str) -> Stamp;

    /// The Go file `uri` as gopls parses it, or nothing where it
    /// cannot be read. One that keeps what it parsed gives the same
    /// file for the same [`Self::stamp`].
    fn parsed(&self, uri: &str) -> Option<Arc<File>> {
        let text = self.read(uri)?;
        Some(Arc::new(File::mapped(text, None)))
    }
}

/// The text of a file.
pub type Text<'a> = Cow<'a, [u8]>;

/// What is wrong with a package, or nothing where it is not checked.
pub type Found = Option<Arc<[Finding]>>;

/// What the packages are checked for.
#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    /// The packages of the view.
    pub graph: &'a Graph,
    /// The kind of the view, which words a missing import.
    pub kind: ViewType,
    /// The number of the Go release of the view's `go` command, such
    /// as 27, for a package whose module names no version.
    pub release: i64,
    /// Whether the editor shows the other places of a finding.
    pub related: bool,
}

/// What a check of one package came to.
#[derive(Debug)]
enum Outcome {
    /// The checker does not check the package yet, or one that it
    /// imports, or a file of it cannot be read, or the first syntax
    /// error of a file is where a line directive names a file.
    Declined,
    /// Its turn came after a check got stuck in the store, so it
    /// was not looked at: the next store checks it.
    Passed,
    /// It is in the store.
    Checked {
        pkg: PkgId,
        /// What is wrong with it.
        findings: Arc<[Finding]>,
        /// Where its files lie in the store's row of positions.
        rows: Rows,
        /// What the checker found in each file, kept for a package
        /// with an open file and for one a request asked about.
        kept: Option<Arc<Checked>>,
    },
}

/// One package that was checked, and what the check read.
#[derive(Debug)]
struct Entry {
    /// What the `go` command listed of the package then.
    package: Arc<Package>,
    /// The texts of its files for the compiler.
    stamps: Vec<Stamp>,
    /// The number of the check of each package it imports, or nothing
    /// for one that is missing.
    imports: Vec<Option<u64>>,
    /// The number of this check.
    serial: u64,
    outcome: Outcome,
}

/// The checked packages of a view. One store holds them all, as one
/// `FileSet` and one set of types do in gopls, so that a type means
/// the same in every package that sees it.
#[derive(Debug)]
pub struct Typed {
    store: Store,
    /// The checks that stand, by the IDs of their packages.
    done: HashMap<Id, Entry>,
    /// How many checks so far.
    checks: u64,
    /// How many packages of the store no check that stands is of.
    dead: usize,
    /// Whether a check asked the store what Go's checker has no
    /// answer for, where gopls dies. Every later check with the store
    /// would say so too, so none is made until there is a new store.
    stuck: bool,
}

impl Default for Typed {
    fn default() -> Self {
        Self {
            store: Store::new(),
            done: HashMap::new(),
            checks: 0,
            dead: 0,
            stuck: false,
        }
    }
}

/// A position of the store in its file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed<'a> {
    /// The file.
    pub uri: &'a Uri,
    /// The offset in the text of the file as it was checked, which
    /// is the text gopls mended where the file has a syntax error.
    pub offset: usize,
    /// How many bytes that text has.
    pub size: usize,
}

/// One pass over the packages: what was looked at in it stands for
/// the rest of it.
struct Pass<'a, T> {
    typed: &'a mut Typed,
    request: Request<'a>,
    texts: &'a T,
    /// The packages looked at in this pass.
    settled: HashSet<Id>,
    /// The packages whose imports are being looked at.
    path: Vec<Id>,
    /// The package a request asks about: its check keeps what the
    /// checker found, and one that did not keep it does not stand.
    asked: Option<&'a Id>,
}

/// Which texts the files that a check of `package` reads are now:
/// its Go files, then its assembly files.
fn stamps<'p, T: Texts>(texts: &'p T, package: &'p Package) -> impl Iterator<Item = Stamp> + 'p {
    let files = package.compiled_go_files.iter().chain(&package.asm_files);
    files.map(|uri| texts.stamp(uri.as_str()))
}

impl<'a, T: Texts> Pass<'a, T> {
    /// A pass over the packages of `typed` for `request`, about the
    /// package `asked` if a request asks about one.
    fn new(
        typed: &'a mut Typed,
        request: Request<'a>,
        texts: &'a T,
        asked: Option<&'a Id>,
    ) -> Self {
        Self {
            typed,
            request,
            texts,
            settled: HashSet::new(),
            path: Vec::new(),
            asked,
        }
    }

    /// Whether the check `entry` of `package` still stands: it read
    /// what the package and its files and imports are now.
    fn stands(&self, entry: &Entry, package: &Arc<Package>, imports: &[Option<u64>]) -> bool {
        let mut stamps = stamps(self.texts, package);
        Arc::ptr_eq(&entry.package, package)
            && entry.imports == imports
            && entry
                .stamps
                .iter()
                .all(|stamp| stamps.next() == Some(*stamp))
            && stamps.next().is_none()
    }

    /// The package of the store that the check of the package `id`
    /// made, if that check stands and gave one.
    fn checked(&self, id: &Id) -> Option<(PkgId, &Package)> {
        let entry = self.typed.done.get(id)?;
        match entry.outcome {
            Outcome::Checked { pkg, .. } => Some((pkg, &*entry.package)),
            Outcome::Declined | Outcome::Passed => None,
        }
    }

    /// Checks the package `id` unless a check of it stands, after the
    /// packages it imports, and returns the number of its check:
    /// nothing for a package the graph lacks and for one that imports
    /// itself, which a load never leaves in a graph.
    fn settle(&mut self, id: &Id) -> Option<u64> {
        let package = Arc::clone(self.request.graph.package(id.as_str())?);
        if self.path.contains(id) {
            return None;
        }
        let known = |typed: &Typed| Some(typed.done.get(id)?.serial);
        if self.settled.contains(id) {
            return known(self.typed);
        }
        self.path.push(id.clone());
        let imports: Vec<Option<u64>> = package
            .deps_by_imp_path
            .iter()
            .map(|import| self.settle(import.to.as_ref()?))
            .collect();
        self.path.pop();
        self.settled.insert(id.clone());
        let lacks = |entry: &Entry| {
            let dropped = matches!(entry.outcome, Outcome::Checked { kept: None, .. });
            dropped && self.asked == Some(id)
        };
        let stands = |entry: &Entry| self.stands(entry, &package, &imports) && !lacks(entry);
        if self.typed.done.get(id).is_some_and(stands) {
            return known(self.typed);
        }
        let outcome = if self.typed.stuck {
            Outcome::Passed
        } else {
            self.check(&package, &imports)
        };
        let typed = &mut *self.typed;
        typed.checks += 1;
        let entry = Entry {
            stamps: stamps(self.texts, &package).collect(),
            package,
            imports,
            serial: typed.checks,
            outcome,
        };
        if let Some(old) = typed.done.insert(id.clone(), entry) {
            typed.dead += usize::from(matches!(old.outcome, Outcome::Checked { .. }));
        }
        Some(typed.checks)
    }

    /// [`Self::settle`], and once more in a store that no check is
    /// stuck in when one got stuck, so that one package does not take
    /// the others with it.
    fn settle_unstuck(&mut self, id: &Id) {
        self.settle(id);
        if self.typed.stuck {
            self.typed.renew();
            self.settled.clear();
            self.settle(id);
        }
    }

    /// Checks `package`, whose imports had the checks `imports`.
    fn check(&mut self, package: &Package, imports: &[Option<u64>]) -> Outcome {
        if package.pkg_path.as_str() == "unsafe" {
            // gopls does not check the package `unsafe` either.
            return Outcome::Checked {
                pkg: self.typed.store.universe.unsafe_pkg,
                findings: Arc::from([]),
                rows: Rows::default(),
                kept: None,
            };
        }
        let to = |place: usize| package.deps_by_imp_path.get(place)?.to.as_ref();
        if self.imports_declined(package) {
            return Outcome::Declined;
        }
        let uris = &package.compiled_go_files;
        let parsed = |uri: &Uri| self.texts.parsed(uri.as_str());
        let files: Option<Vec<Arc<File>>> = uris.iter().map(parsed).collect();
        let Some(files) = files.filter(|files| !files.is_empty()) else {
            return Outcome::Declined;
        };
        // gopls reads the assembly files of a package too, and fails
        // where it cannot.
        let read = |uri: &Uri| self.texts.read(uri.as_str()).is_some();
        if !package.asm_files.iter().all(read) {
            return Outcome::Declined;
        }
        // gopls places the syntax error of a file where a line
        // directive says, which may be in another file: that is not
        // built.
        if files.iter().any(|file| file.displaced()) {
            return Outcome::Declined;
        }
        let paths: Vec<Cow<'_, str>> = uris
            .iter()
            .map(|uri| protocol::path_of(uri.as_str()).unwrap_or_default())
            .collect();
        let sources: Vec<Source<'_>> = files
            .iter()
            .zip(&paths)
            .map(|(file, path)| Source {
                name: path,
                src: file.src(),
                parsed: file.parsed(),
            })
            .collect();
        let found = |place: usize| imports.get(place)?.and(self.checked(to(place)?));
        let importer = Imports::of(package, self.request.kind, found);
        let version = go_version(package, self.request.release);
        let conf = Config {
            go_version: &version,
            sizes: package.sizes,
            importer: Some(&importer),
            // gopls names the package as the `go` command does, so
            // that a file of another name is an error.
            name: &package.name,
            ignore_func_bodies: false,
        };
        let path = package.pkg_path.as_str();
        match check(&mut self.typed.store, &conf, path, &sources) {
            // Where Go's checker panics, gopls dies. The package is
            // left alone instead.
            Ok(checked) if checked.stuck => {
                self.typed.stuck = true;
                Outcome::Declined
            }
            Ok(checked) => self.outcome(package, &files, checked),
            Err(_) => Outcome::Declined,
        }
    }

    /// What is kept of `checked`, the check of `package` in `files`.
    fn outcome(&self, package: &Package, files: &[Arc<File>], checked: Checked) -> Outcome {
        let sources = Sources::new(&package.compiled_go_files, files, checked.base);
        let findings = findings::of(&sources, &checked, self.request.related).into();
        let pkg = checked.pkg;
        let kept = self.keeps(package).then(|| Arc::new(checked));
        Outcome::Checked {
            pkg,
            findings,
            rows: sources.into_rows(),
            kept,
        }
    }

    /// Whether a package that `package` imports was looked at and not
    /// checked.
    fn imports_declined(&self, package: &Package) -> bool {
        let declined = |import: &Import| {
            let entry = import.to.as_ref().and_then(|id| self.typed.done.get(id));
            entry.is_some_and(|entry| !matches!(entry.outcome, Outcome::Checked { .. }))
        };
        package.deps_by_imp_path.iter().any(declined)
    }

    /// Whether what the checker found in the files of `package` is
    /// kept after its findings are made: for the package a request
    /// asks for, and for one with an open file, which the next
    /// request is likely about.
    fn keeps(&self, package: &Package) -> bool {
        let open = |uri: &Uri| matches!(self.texts.stamp(uri.as_str()), Stamp::Open(_));
        self.asked == Some(&package.id) || package.compiled_go_files.iter().any(open)
    }
}

impl Typed {
    /// What is wrong with each of the packages `ids` of the graph of
    /// `request`, whose files are read from `texts`: gopls's
    /// `Snapshot.PackageDiagnostics` without what the `go` command
    /// said. Nothing for a package that is not checked.
    pub fn diagnose<T: Texts>(
        &mut self,
        request: Request<'_>,
        texts: &T,
        ids: &[&Id],
    ) -> Vec<Found> {
        // A store that mostly holds packages of checks that no longer
        // stand is given up, and what stands is checked again.
        if self.stuck || self.dead > self.done.len() + SPARE {
            self.renew();
        }
        let mut pass = Pass::new(self, request, texts, None);
        let mut found = Vec::with_capacity(ids.len());
        for id in ids {
            pass.settle_unstuck(id);
            let entry = pass.typed.done.get(*id);
            found.push(entry.and_then(|entry| match &entry.outcome {
                Outcome::Checked { findings, .. } => Some(Arc::clone(findings)),
                Outcome::Declined | Outcome::Passed => None,
            }));
        }
        found
    }

    /// What the checker found in the package `id` of the graph of
    /// `request`, for a request about one of its files: gopls's
    /// `Snapshot.TypeCheck` of one package. Nothing for a package
    /// that is not checked. The objects and types it names are those
    /// of [`Self::store`].
    pub fn inspect<T: Texts>(
        &mut self,
        request: Request<'_>,
        texts: &T,
        id: &Id,
    ) -> Option<Arc<Checked>> {
        if self.stuck {
            self.renew();
        }
        let mut pass = Pass::new(self, request, texts, Some(id));
        // A package the checker is stuck in, or one checked after it,
        // has no answer either way: the next walk starts a new store.
        pass.settle(id);
        match &self.done.get(id)?.outcome {
            Outcome::Checked { kept, .. } => kept.clone(),
            Outcome::Declined | Outcome::Passed => None,
        }
    }

    /// The package of the store that a check of the package `id` made,
    /// checked now if no check stands. Nothing for one not checked or
    /// a stuck check, whose store the next walk replaces.
    pub fn pkg_of<T: Texts>(&mut self, request: Request<'_>, texts: &T, id: &Id) -> Option<PkgId> {
        if self.stuck {
            return None;
        }
        let mut pass = Pass::new(self, request, texts, None);
        pass.settle(id);
        match &self.done.get(id).filter(|_| !self.stuck)?.outcome {
            Outcome::Checked { pkg, .. } => Some(*pkg),
            Outcome::Declined | Outcome::Passed => None,
        }
    }

    /// The types and objects of the checked packages.
    #[must_use]
    pub const fn store(&self) -> &Store {
        &self.store
    }

    /// [`Self::store`], to make methods of instances in, as Go does.
    pub const fn store_mut(&mut self) -> &mut Store {
        &mut self.store
    }

    /// Where the position `pos` of the store is: Go's `FileSet.File`
    /// and `File.Offset`. Nothing for no position and for one of a
    /// package whose check no longer stands.
    #[must_use]
    pub fn place(&self, pos: Pos) -> Option<Placed<'_>> {
        if !pos.is_valid() {
            return None;
        }
        self.done.values().find_map(|entry| {
            let Outcome::Checked { rows, .. } = &entry.outcome else {
                return None;
            };
            let (file, offset) = rows.locate(pos.offset())?;
            Some(Placed {
                uri: entry.package.compiled_go_files.get(file)?,
                offset,
                size: rows.size(file)?,
            })
        })
    }

    /// Starts a new store. Of the checks, those stand that declined
    /// a package, which left nothing in the old store.
    fn renew(&mut self) {
        self.store = Store::new();
        self.done
            .retain(|_, entry| matches!(entry.outcome, Outcome::Declined));
        self.dead = 0;
        self.stuck = false;
    }
}

/// How many packages of checks that no longer stand a store may hold
/// beyond as many as stand.
const SPARE: usize = 8;
