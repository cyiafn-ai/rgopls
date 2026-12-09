//! What the second walk over the imports has read so far: the packages,
//! their errors and the imports that led to the one being loaded.

use std::collections::HashMap;

use gobuild::{Declared, Part, Position};

use super::checks::no_go_text;
use super::fault::DataFault;
use super::files::Files;
use super::needs::{NeedsGo, Step};
use super::package::{ErrorId, Loading, PackageError, PackageId};
use super::resolve::Graph;
use super::session::Session;

/// Where an import or an embed pattern is. The position is made of it
/// only when an error names it, which is rare.
#[derive(Clone, Copy)]
pub struct Place<'p> {
    /// The package as `gobuild` read it.
    pub built: &'p gobuild::Package,
    /// What the declaration is.
    pub declared: Declared,
    /// The part of the package that has it.
    pub part: Part,
    /// The path or the pattern.
    pub text: &'p str,
}

/// One import to follow.
#[derive(Clone, Copy)]
pub struct Import<'p> {
    /// The import path as written.
    pub path: &'p str,
    /// The package that imports it, or `None` for a package of the
    /// command line.
    pub parent: Option<PackageId>,
    /// Where the import is.
    pub pos: Option<Place<'p>>,
    /// Whether the importer may import the bridge of `simd` whatever
    /// its own imports are: Go's `allowSimdInternalBridge`.
    pub allows_bridge: bool,
}

impl<'p> Import<'p> {
    /// The import of a package that no package imports: one of the
    /// command line, or one that the `go` command adds.
    pub(crate) const fn root(path: &'p str) -> Self {
        Self {
            path,
            parent: None,
            pos: None,
            allows_bridge: false,
        }
    }
}

/// The package that an import led to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reached {
    /// The package.
    pub id: PackageId,
    /// Go's error for the import, where the importer may not import the
    /// package.
    pub refusal: Option<ErrorId>,
}

/// What a loader has when it is done.
#[derive(Debug)]
pub struct Loaded {
    /// The packages.
    pub packages: Vec<Loading>,
    /// The errors.
    pub errors: Vec<PackageError>,
}

/// The packages read so far and their errors.
#[derive(Debug)]
pub struct Loader<'s, 'a, F> {
    /// The listing this is part of.
    pub session: &'s mut Session<'a, F>,
    /// What the first walk found, or `None` for a listing without
    /// modules, which has no first walk.
    pub graph: Option<&'s Graph>,
    /// The packages.
    pub packages: Vec<Loading>,
    /// The errors.
    pub errors: Vec<PackageError>,
    /// The packages by import path: Go's `packageCache`.
    pub by_path: HashMap<Box<str>, PackageId>,
    /// The import path seen for each folded path: Go's `foldPath`.
    pub folds: HashMap<String, Box<str>>,
    /// The imports that led to the package being loaded.
    pub stack: Vec<Box<str>>,
}

impl<'s, 'a, F: Files> Loader<'s, 'a, F> {
    /// A loader with nothing loaded.
    pub(crate) fn new(session: &'s mut Session<'a, F>, graph: Option<&'s Graph>) -> Self {
        Self {
            session,
            graph,
            packages: Vec::new(),
            errors: Vec::new(),
            by_path: HashMap::new(),
            folds: HashMap::new(),
            stack: Vec::new(),
        }
    }

    /// The packages loaded so far.
    pub(crate) fn packages(&self) -> &[Loading] {
        &self.packages
    }

    /// The packages and the errors, once everything is loaded.
    pub(crate) fn done(self) -> Loaded {
        Loaded {
            packages: self.packages,
            errors: self.errors,
        }
    }

    /// The package `id`.
    pub(crate) fn package(&mut self, id: PackageId) -> Step<&mut Loading> {
        self.packages.get_mut(id.0).ok_or(NeedsGo::Internal)
    }

    /// What the directory `dir` of the package `id` holds as a
    /// package, or `None` where it is gone: Go's `ImportDir`. Of the
    /// package of the Go files of the command line it is those files.
    pub(crate) fn import(&mut self, id: PackageId, dir: &str) -> Step<Option<gobuild::Package>> {
        if self.package(id)?.named_at.is_some() {
            self.session.import_named()
        } else {
            self.session.import(dir, None)
        }
    }

    /// Adds a package with the import path `path` in the directory
    /// `dir`.
    pub(crate) fn add(&mut self, path: &str, dir: Box<str>) -> PackageId {
        let mut package = Loading::default();
        package.public.import_path = path.into();
        package.public.dir = dir;
        self.keep(package)
    }

    /// Keeps `package` and says where.
    pub(crate) fn keep(&mut self, package: Loading) -> PackageId {
        self.packages.push(package);
        PackageId(self.packages.len().saturating_sub(1))
    }

    /// Adds an error with the imports that led here.
    pub(crate) fn add_error(&mut self, err: String) -> ErrorId {
        self.keep_error(PackageError {
            import_stack: self.stack.clone(),
            err: err.into(),
            ..PackageError::default()
        })
    }

    /// Keeps `error` and says where.
    pub(crate) fn keep_error(&mut self, error: PackageError) -> ErrorId {
        self.errors.push(error);
        ErrorId(self.errors.len().saturating_sub(1))
    }

    /// Adds the package that `go list` makes up for a pattern with an
    /// error.
    pub(crate) fn add_fault(&mut self, pattern: &str, dir: Box<str>, text: String) -> PackageId {
        let error = self.add_error(text);
        let id = self.add(pattern, dir);
        if let Some(package) = self.packages.get_mut(id.0) {
            package.public.error = Some(error);
        }
        id
    }

    /// Go's `setPos`: says where the error `id` is.
    pub(crate) fn set_pos(&mut self, id: ErrorId, place: Option<Place<'_>>) -> Step<()> {
        let Some(place) = place else {
            return Ok(());
        };
        let mut declarations = place.built.declared(place.declared, place.part);
        let Some(declaration) = declarations.find(|declaration| *declaration.text == *place.text)
        else {
            return Ok(());
        };
        let pos = place.built.position(declaration);
        let short = Position {
            file: self.session.short_path(&pos.file)?.into(),
            ..pos
        };
        if let Some(error) = self.errors.get_mut(id.0) {
            error.pos = short.to_string().into();
        }
        Ok(())
    }

    /// Go's `setError` of `load`: gives the package its first error.
    pub(crate) fn set_error(
        &mut self,
        id: PackageId,
        import: &Import<'_>,
        err: String,
    ) -> Step<()> {
        if self.package(id)?.public.error.is_some() {
            return Ok(());
        }
        let error = self.add_error(err);
        self.package(id)?.public.error = Some(error);
        if self.stack.last().is_some_and(|top| **top != *import.path) {
            self.set_pos(error, import.pos)?;
        }
        Ok(())
    }

    /// Go's `setLoadPackageDataError`: the error of a package whose
    /// directory could not be read as one.
    pub(crate) fn set_data_error(
        &mut self,
        id: PackageId,
        import: &Import<'_>,
        fault: DataFault,
    ) -> Step<()> {
        let (pos, err, is_pushed) = match fault {
            DataFault::NoGo(dir) => {
                let package = self.package(id)?;
                if package.public.dir.is_empty() {
                    package.public.dir = dir;
                }
                (String::new(), no_go_text(&package.public), true)
            }
            DataFault::Syntax(at, message) => {
                let short = Position {
                    file: self.session.short_path(&at.file)?.into(),
                    ..at
                };
                (short.to_string(), message.into(), true)
            }
            DataFault::Other(text) => (String::new(), text.into(), false),
        };
        if is_pushed {
            self.stack.push(import.path.into());
        }
        let error = self.add_error(err);
        if let Some(added) = self.errors.get_mut(error.0) {
            added.pos = pos.into();
        }
        self.package(id)?.public.error = Some(error);
        if self.stack.last().is_some_and(|top| **top != *import.path) {
            self.set_pos(error, import.pos)?;
        }
        if is_pushed {
            self.stack.pop();
        }
        Ok(())
    }

    /// Go's `reusePackage`: a package that is asked for again.
    pub(crate) fn reuse(&mut self, id: PackageId) -> Step<()> {
        let package = self.package(id)?;
        let is_loading = package.deps.is_none();
        let error = match (package.public.error, is_loading) {
            (None, true) => {
                let error = self.add_error("import cycle not allowed".into());
                self.package(id)?.public.error = Some(error);
                Some(error)
            }
            (known, _) => known,
        };
        let Some(error) = error.and_then(|error| self.errors.get_mut(error.0)) else {
            return Ok(());
        };
        if is_loading {
            error.is_cycle = true;
        }
        // Go keeps the shortest way to a package with an error.
        let is_shorter =
            (self.stack.len(), &self.stack) < (error.import_stack.len(), &error.import_stack);
        if !error.is_cycle && is_shorter {
            error.import_stack.clone_from(&self.stack);
        }
        Ok(())
    }
}
