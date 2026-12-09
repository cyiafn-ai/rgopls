//! The packages of a load, gathered from every run of `go list` it
//! makes, and the packages of files: go/packages' `responseDeduper`,
//! `runContainsQueries` and `adhocPackage`.

use std::collections::{HashMap, HashSet};

use super::package::{ARGUMENTS, Package};
use super::response::{Node, Response};
use super::roots::Absolute;

/// How a load lists packages: `createDriverResponse` for the words
/// of one `go list`.
pub type Lister<'a> = &'a dyn Fn(&[&str]) -> Result<Response, String>;

/// The packages of a load, each ID once, and the IDs of those that
/// were asked for, each once, in the order they were first told of.
#[derive(Debug, Default)]
pub struct Found {
    pub packages: Vec<Node>,
    pub roots: Vec<String>,
}

/// The packages of a load while its runs of `go list` come in.
#[derive(Debug, Default)]
pub struct Gathered {
    found: Found,
    /// Where the package of an ID stands.
    places: HashMap<String, usize>,
    /// The IDs among the roots.
    asked: HashSet<String>,
}

/// Adds to `kept` what `more` has and `kept` had not: Go's
/// `appendUniqueStrings`, which takes a string that `more` has twice
/// twice.
fn merge(kept: &mut Vec<String>, more: Vec<String>) {
    if more.is_empty() {
        return;
    }
    let had: HashSet<&str> = kept.iter().map(String::as_str).collect();
    let new: Vec<String> = more
        .into_iter()
        .filter(|file| !had.contains(file.as_str()))
        .collect();
    kept.extend(new);
}

impl Gathered {
    /// Adds a package. One whose ID is there already only brings its
    /// files to the package that is there.
    fn add(&mut self, node: Node) {
        let packages = &mut self.found.packages;
        let Some(old) = self.places.get(&node.package.id) else {
            self.places.insert(node.package.id.clone(), packages.len());
            packages.push(node);
            return;
        };
        let Some(Node { package: old, .. }) = packages.get_mut(*old) else {
            return;
        };
        let new = node.package;
        merge(&mut old.go_files, new.go_files);
        merge(&mut old.compiled_go_files, new.compiled_go_files);
        merge(&mut old.other_files, new.other_files);
        merge(&mut old.ignored_files, new.ignored_files);
        merge(&mut old.embed_files, new.embed_files);
    }

    /// Adds the ID of a package that was asked for.
    fn ask(&mut self, id: String) {
        if !self.asked.contains(&id) {
            self.asked.insert(id.clone());
            self.found.roots.push(id);
        }
    }

    /// Adds all that one run of `go list` gave.
    pub fn add_all(&mut self, response: Response) {
        for node in response.packages {
            self.add(node);
        }
        for root in response.roots {
            self.ask(root);
        }
    }

    /// All that came in.
    pub fn found(self) -> Found {
        self.found
    }
}

/// The package that go/packages makes up of the file at `path` alone
/// when `go list` knows nothing of it.
fn alone(path: &str) -> Node {
    let package = Package {
        id: ARGUMENTS.to_owned(),
        pkg_path: path.to_owned(),
        go_files: vec![path.to_owned()],
        compiled_go_files: vec![path.to_owned()],
        ..Package::default()
    };
    Node {
        package,
        imports: Vec::new(),
    }
}

/// What a file query needs to know of the load.
#[derive(Clone, Copy)]
pub struct Files<'a> {
    /// How packages are listed.
    pub list: Lister<'a>,
    /// The paths of the files with a text that is not saved.
    pub unsaved: &'a [&'a str],
}

impl Files<'_> {
    /// The package of the file at `path`, listed by the file itself,
    /// after `go list` had nothing of use for its directory `dir`:
    /// `adhocPackage`.
    fn adhoc(&self, dir: &str, path: &str) -> Result<Response, String> {
        let mut response = (self.list)(&[path])?;
        // Only a Go file is a package by itself.
        if gopath::ext(path) != ".go" {
            return Ok(response);
        }
        match response.packages.as_mut_slice() {
            [] => {
                response.packages.push(alone(path));
                response.roots.push(ARGUMENTS.to_owned());
            }
            [Node { package, .. }] => {
                // A file that only has an unsaved text, outside every
                // module, comes back as a package with an error and
                // no files.
                let named = package.id == ARGUMENTS || package.pkg_path == path;
                let file = gopath::join(dir, protocol::base(path));
                if named && package.go_files.is_empty() && self.unsaved.contains(&&*file) {
                    package.errors.clear();
                    package.go_files = vec![file.clone()];
                    package.compiled_go_files = vec![file];
                }
            }
            [_, _, ..] => {}
        }
        Ok(response)
    }

    /// The packages of the file at `path`: `runContainsQueries` for
    /// one file. Its directory `dir` is listed, and the file itself
    /// when that fails, lists nothing, or lists one package that has
    /// no Go files and one error. Nothing when the file cannot be
    /// listed either and the directory gave no error.
    fn of_file(&self, dir: &str, path: &str) -> Result<Option<Response>, String> {
        let of_dir = (self.list)(&[dir]);
        let useless = of_dir
            .as_ref()
            .map_or(true, |response| match response.packages.as_slice() {
                [] => true,
                [Node { package, .. }] => package.go_files.is_empty() && package.errors.len() == 1,
                [_, _, ..] => false,
            });
        if !useless {
            return of_dir.map(Some);
        }
        // The first error counts, and none is none.
        self.adhoc(dir, path)
            .map_or_else(|_| of_dir.map(|_| None), |response| Ok(Some(response)))
    }

    /// Adds the packages of the files at `paths` to `found`. `absolute`
    /// makes the directory of a file absolute.
    ///
    /// A package is asked for when `go list` named it for the file
    /// and it has a Go file with the name of the file.
    ///
    /// # Errors
    ///
    /// The error of listing the directory of a file whose package was
    /// not found, and of `absolute`.
    pub fn add_to(
        &self,
        found: &mut Gathered,
        paths: &[&str],
        absolute: Absolute<'_>,
    ) -> Result<(), String> {
        for path in paths {
            let dir = absolute(&gopath::dir(path)).map_err(|error| {
                let path = gosyntax::literal::quote(path);
                format!("could not determine absolute path of file= query path {path}: {error}")
            })?;
            let Some(response) = self.of_file(&dir, path)? else {
                // go/packages gives up on the files that follow too.
                return Ok(());
            };
            let asked: HashSet<&str> = response.roots.iter().map(String::as_str).collect();
            let name = protocol::base(path);
            let holds = |node: &Node| {
                let mut files = node.package.go_files.iter();
                asked.contains(&*node.package.id) && files.any(|file| protocol::base(file) == name)
            };
            let held = response.packages.iter().filter(|node| holds(node));
            let roots: Vec<String> = held.map(|node| node.package.id.clone()).collect();
            for node in response.packages {
                found.add(node);
            }
            for root in roots {
                found.ask(root);
            }
        }
        Ok(())
    }
}
