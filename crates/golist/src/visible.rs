//! Who may import a package: Go's rules for `internal` and `vendor`
//! directories.

use gopath::clean;
use gosyntax::literal::quote;

use super::package::{Loading, Owner, Package};
use super::paths::has_path_prefix;

/// Where the element `internal` starts in an import path: Go's
/// `findInternal`.
fn find_internal(path: &str) -> Option<usize> {
    if path.ends_with("/internal") {
        Some(path.len().saturating_sub("internal".len()))
    } else if let Some(at) = path.rfind("/internal/") {
        Some(at.saturating_add(1))
    } else if has_path_prefix(path, "internal") {
        Some(0)
    } else {
        None
    }
}

/// Where the element `vendor` starts in an import path: Go's
/// `FindVendor`.
fn find_vendor(path: &str) -> Option<usize> {
    let inner = path.rfind("/vendor/").map(|at| at.saturating_add(1));
    inner.or_else(|| path.starts_with("vendor/").then_some(0))
}

/// The directory that holds the element at `at` of the import path of
/// `package`, or `None` where the directory is not the path's.
fn dir_above(package: &Package, at: usize) -> Option<&str> {
    let slash = at.saturating_sub(1);
    let end = (slash.saturating_add(package.dir.len())).checked_sub(package.import_path.len())?;
    package.dir.get(..end)
}

/// Go's `disallowInternal`: the error for `importer` importing
/// `package`, if `package` is internal to a tree that `importer` is not
/// in.
fn disallow_internal(parent: &Loading, loading: &Loading) -> Option<String> {
    let (importer, package) = (&parent.public, &loading.public);
    let from = &*importer.import_path;
    let path = &*package.import_path;
    if package.error.is_some() {
        return None;
    }
    if has_path_prefix(path, "testing/internal") && from == "testmain" {
        return None;
    }
    if loading.standard && from.starts_with("bootstrap/") {
        return None;
    }
    let at = find_internal(path)?;
    let fips = "crypto/internal/fips140";
    let allowed = if has_path_prefix(from, "crypto") && has_path_prefix(path, fips) {
        true
    } else if has_path_prefix(from, fips) {
        has_path_prefix(path, "crypto/internal")
    } else if package.module != Owner::None {
        // The Go files of a command line import as their directory.
        let from = parent.named_at.as_deref().unwrap_or(from);
        has_path_prefix(from, path.get(..at.saturating_sub(1)).unwrap_or_default())
    } else {
        dir_above(package, at)
            .is_none_or(|above| has_path_prefix(&clean(&importer.dir), &clean(above)))
    };
    (!allowed).then(|| format!("use of internal package {path} not allowed"))
}

/// Go's `disallowVendor`: the error for `importer` importing `package`
/// by the path `written`, if a `vendor` directory is in the way.
fn disallow_vendor(importer: &Package, package: &Package, written: &str) -> Option<String> {
    let above = find_vendor(&package.import_path).and_then(|at| dir_above(package, at));
    if above.is_some_and(|above| !has_path_prefix(&clean(&importer.dir), &clean(above))) {
        return Some("use of vendored package not allowed".into());
    }
    let at = find_vendor(written)?;
    let short = written.get(at.saturating_add("vendor/".len())..)?;
    Some(format!("{written} must be imported as {short}"))
}

/// The checks of Go's `loadImport` on who may import a package: the
/// error for `parent` importing `loading` by the path `written`. With
/// `allows_bridge` the package may be internal: it is the bridge of
/// `simd`, which the compiler makes an importer of `simd` import.
pub fn refuse_importer(
    parent: &Loading,
    loading: &Loading,
    written: &str,
    allows_bridge: bool,
) -> Option<String> {
    let package = &loading.public;
    let importer = &parent.public;
    let barred = (!allows_bridge)
        .then(|| disallow_internal(parent, loading))
        .flatten()
        .or_else(|| disallow_vendor(importer, package, written));
    if barred.is_some() {
        barred
    } else if *package.name == *"main" && importer.dir != package.dir {
        Some(format!(
            "import {} is a program, not an importable package",
            quote(written)
        ))
    } else if loading.local && !parent.local {
        Some(if written == "." {
            format!("{written}: cannot import current directory")
        } else {
            format!("local import {} in non-local package", quote(written))
        })
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::{find_internal, find_vendor};

    #[test]
    fn the_guarded_elements_are_found() {
        assert_eq!(find_internal("a/internal"), Some(2), "at the end");
        assert_eq!(
            find_internal("a/internal/b/internal/c"),
            Some(13),
            "the last one"
        );
        assert_eq!(find_internal("internal/a"), Some(0), "at the start");
        assert_eq!(find_internal("internal"), Some(0), "alone");
        assert_eq!(find_internal("a/internals"), None, "a longer name");
        assert_eq!(find_vendor("a/vendor/b"), Some(2), "in the middle");
        assert_eq!(find_vendor("vendor/b"), Some(0), "at the start");
        assert_eq!(find_vendor("a/vendor"), None, "at the end");
    }
}
