//! Where a renaming of a package takes it: gopls's
//! `checkPackageRename`, with the directories it reads on disk.

use std::fs;
use std::io;

use gosyntax::literal::quote;

use crate::golang::rename::is_valid_identifier;
use crate::metadata::Package;
use crate::oserror::path_error;

/// Where a package goes: its new directory, name and path.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Moving {
    /// The directory its files go to.
    pub dir: String,
    /// Its new name.
    pub name: String,
    /// Its new package path.
    pub path: String,
}

/// Whether the directory `dir` is there, and whether it holds no
/// file, only directories: gopls's `dirIsEmpty`. A directory that is
/// not there holds none.
///
/// # Errors
///
/// Go's words for a directory that cannot be read.
fn dir_is_empty(dir: &str) -> Result<(bool, bool), String> {
    let entries = match fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok((false, true)),
        Err(error) => return Err(path_error("open", dir, &error)),
    };
    for entry in entries {
        let entry = entry.map_err(|error| path_error("readdirent", dir, &error))?;
        let directory = entry.file_type().is_ok_and(|kind| kind.is_dir());
        if !directory {
            return Ok((true, false));
        }
    }
    Ok((true, true))
}

/// Whether `path` is a path that Go's `fs.ValidPath` takes: `.`, or
/// names joined by slashes, none of them empty, `.` or `..`.
fn valid_path(path: &str) -> bool {
    path == "." || path.split('/').all(|name| !matches!(name, "" | "." | ".."))
}

/// Whether `path` is relative: Go's `build.IsLocalImport`.
fn is_local_import(path: &str) -> bool {
    matches!(path, "." | "..") || path.starts_with("./") || path.starts_with("../")
}

/// The error for a directory `dir` that a package cannot go to, in
/// gopls's words for a new name (`identifier`) or a new path.
fn not_empty(identifier: bool, dir: &str) -> String {
    let what = if identifier {
        "invalid package identifier"
    } else {
        "invalid package path"
    };
    format!("{what}: {} is not empty", quote(dir))
}

/// Where renaming `package`, of a file in the directory `dir`, to
/// `new` takes it: to a directory beside `dir` for a name, to one
/// in its module for a path. `moves` is the setting
/// `renameMovesSubpackages`, under which the new directory must not
/// be there at all.
///
/// # Errors
///
/// gopls's words for where the package cannot go.
pub fn moving(package: &Package, dir: &str, new: &str, moves: bool) -> Result<Moving, String> {
    let (name, path) = (package.name.as_str(), package.pkg_path.as_str());
    if new == package.id.as_str() || new == name {
        return Ok(Moving {
            dir: dir.to_owned(),
            name: name.to_owned(),
            path: path.to_owned(),
        });
    }
    if package
        .ignored_files
        .iter()
        .any(|uri| uri.as_str().as_bytes().ends_with(b".go"))
    {
        return Err("moving a package with ignored files is not supported".to_owned());
    }
    if is_local_import(new) {
        return Err("specifying relative paths in package rename not yet supported".to_owned());
    }
    if is_valid_identifier(new) {
        let dir = gopath::join(&gopath::dir(dir), new);
        let (exists, empty) = dir_is_empty(&dir)?;
        if moves && exists || !empty {
            return Err(not_empty(true, &dir));
        }
        let parent = path.strip_suffix(name).unwrap_or(path);
        return Ok(Moving {
            dir,
            name: new.to_owned(),
            path: format!("{parent}{new}"),
        });
    }
    moved(package, dir, new, moves)
}

/// Where renaming `package` to the package path `new` takes it.
fn moved(package: &Package, dir: &str, new: &str, moves: bool) -> Result<Moving, String> {
    let Some(module) = &package.module else {
        return Err(format!(
            "cannot rename package: missing module information for package {}",
            quote(package.pkg_path.as_str())
        ));
    };
    if !format!("{new}/").starts_with(&format!("{}/", module.path)) {
        return Err(format!(
            "invalid package path {}; cannot move package across module boundary",
            quote(new)
        ));
    }
    let below = new.strip_prefix(module.path.as_str()).unwrap_or(new);
    let to = gopath::join(&module.dir, below);
    if !valid_path(to.strip_prefix('/').unwrap_or(&to)) {
        return Err(format!("invalid package path {}", quote(new)));
    }
    let name = protocol::base(&to).to_owned();
    let (exists, empty) = dir_is_empty(&to)?;
    if moves && exists || !empty {
        return Err(not_empty(false, &to));
    }
    if !is_valid_identifier(&name) {
        return Err(format!("invalid package name {}", quote(&name)));
    }
    let base = protocol::base(dir);
    if base != package.name {
        return Err(format!(
            "can't move package: package name {} does not match directory base name {}",
            quote(&package.name),
            quote(base)
        ));
    }
    Ok(Moving {
        dir: to,
        name,
        path: new.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    //! What no recorded session shows of the paths a package may go to.

    use super::{is_local_import, valid_path};

    #[test]
    fn a_valid_path_has_no_empty_or_dotted_name() {
        for (path, valid) in [
            (".", true),
            ("a/b", true),
            ("a/./b", false),
            ("a//b", false),
            ("", false),
            ("a/..", false),
            ("a/", false),
        ] {
            assert_eq!(valid_path(path), valid, "{path:?}");
        }
    }

    #[test]
    fn a_local_import_starts_with_a_dot_and_a_slash() {
        for (path, local) in [
            (".", true),
            ("..", true),
            ("./a", true),
            ("../a", true),
            (".a", false),
        ] {
            assert_eq!(is_local_import(path), local, "{path:?}");
        }
    }
}
