//! The directories below which the import path of a package follows
//! from where it is: go/packages' `determineRootDirs` and `getPkgPath`.
//! A directory that `go list` names in place of a package gets its
//! import path from them.

use lsptypes::{Stream, TypeId, Value};

use super::read::text;

/// The fields of `gocommand.ModuleJSON` by their number.
mod field {
    pub const PATH: usize = 0;
    pub const REPLACE: usize = 3;
    pub const MAIN: usize = 6;
    pub const DIR: usize = 8;
}

/// How a directory is made absolute, or why it cannot be.
pub type Absolute<'a> = &'a dyn Fn(&str) -> Result<String, String>;

/// Each root directory with the import path of the package in it:
/// the path of a module, or nothing for the `src` of a `GOPATH`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Roots(Vec<(String, String)>);

/// The path of `dir` from the directory `root`, if `dir` is `root` or
/// below it: `.` or the elements that follow. Both are absolute.
fn below(root: &str, dir: &str) -> Option<String> {
    let (root, dir) = (gopath::clean(root), gopath::clean(dir));
    if root == dir {
        return Some(".".to_owned());
    }
    let rest = dir.strip_prefix(root.trim_end_matches('/'))?;
    rest.strip_prefix('/').map(str::to_owned)
}

impl Roots {
    /// Remembers that the packages of the directory `dir` start with
    /// the import path `path`. The last word on a directory counts.
    fn set(&mut self, dir: String, path: &str) {
        match self.0.iter_mut().find(|(known, _)| *known == dir) {
            Some((_, old)) => path.clone_into(old),
            None => self.0.push((dir, path.to_owned())),
        }
    }

    /// The roots that `out` tells of, what `go list -m -json` printed:
    /// the directory of every main module and of every module that
    /// another stands in for. `absolute` makes a directory absolute.
    ///
    /// # Errors
    ///
    /// Go's error for text that is no module, and that of `absolute`.
    pub fn of_modules(out: &[u8], absolute: Absolute<'_>) -> Result<Self, String> {
        let kind = TypeId::named("Go.ListM").ok_or("rgopls: no type for a listed module")?;
        let mut roots = Self::default();
        for module in Stream::new(kind, out) {
            let module = module.map_err(|failure| failure.to_string())?;
            let module = module.root();
            let (dir, path) = (text(module, field::DIR), text(module, field::PATH));
            if dir.is_empty() || path.is_empty() {
                continue;
            }
            let dir = absolute(dir)?;
            let replaced = module.nth(field::REPLACE).and_then(Value::pointee);
            let stands_in = replaced.is_some_and(|other| !text(other, field::PATH).is_empty());
            if module.nth(field::MAIN).is_some_and(Value::bool) || stands_in {
                roots.set(dir, path);
            }
        }
        Ok(roots)
    }

    /// The roots of `gopath`, the value of `GOPATH`: the `src` of
    /// each of its directories. `absolute` makes a directory absolute
    /// and clean.
    ///
    /// # Errors
    ///
    /// The error of `absolute`.
    pub fn of_gopath(gopath: &str, absolute: Absolute<'_>) -> Result<Self, String> {
        let mut roots = Self::default();
        // Go's `filepath.SplitList` makes no directory of nothing.
        for dir in gopath.split(':').filter(|_| !gopath.is_empty()) {
            roots.set(gopath::join(&absolute(dir)?, "src"), "");
        }
        Ok(roots)
    }

    /// The import path of the package in the absolute directory
    /// `dir`, if a root holds it: the path of the root that is
    /// nearest, with the way from there.
    pub fn path_of(&self, dir: &str) -> Option<String> {
        let holding = self.0.iter().filter_map(|(root, path)| {
            let rest = below(root, dir)?;
            Some((root, path, rest))
        });
        // The longest root is the nearest, and of two as long the one
        // that sorts first.
        let (_, path, rest) =
            holding.min_by(|(a, ..), (b, ..)| b.len().cmp(&a.len()).then_with(|| a.cmp(b)))?;
        Some(if path.is_empty() {
            rest
        } else {
            gopath::join(path, &rest)
        })
    }
}
