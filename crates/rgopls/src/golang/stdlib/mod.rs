//! The Go release that brought each symbol of the standard library:
//! x/tools' `internal/stdlib` manifest, and its `TooNewStdSymbols`.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use gotypes::{Lookup, ObjId, PkgId, Store, lookup_field_or_method};

/// The symbols of the standard library: a line each of the import path,
/// the symbol, its kind, the minor version of Go 1 that brought it and,
/// for a function, its type.
/// `record.sh stdlib` writes it from the manifest of x/tools.
static TABLE: &str = include_str!("symbols.tsv");

/// What a symbol of the standard library is: x/tools' `stdlib.Kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A constant.
    Const,
    /// A variable.
    Var,
    /// A type.
    Type,
    /// A function.
    Func,
    /// A field, as `Type.Field`.
    Field,
    /// A method, as `(T).M` or `(*T).M`.
    Method,
}

impl Kind {
    /// Whether a symbol of this kind is a member of its package.
    const fn is_member(self) -> bool {
        !matches!(self, Self::Field | Self::Method)
    }
}

/// A symbol of the standard library: x/tools' `stdlib.Symbol`.
#[derive(Clone, Copy, Debug)]
pub struct Symbol {
    /// Its name as the manifest writes it.
    pub name: &'static str,
    /// What it is.
    pub kind: Kind,
    /// The minor version of Go 1 that brought it.
    pub minor: u32,
    /// The type of a function, as `func(s string) int`; empty for any
    /// other kind.
    pub signature: &'static str,
}

/// The symbols of each package by its import path.
type Symbols = HashMap<&'static str, Vec<Symbol>>;

/// The symbols of each package, read once.
fn symbols() -> &'static Symbols {
    static SYMBOLS: OnceLock<Symbols> = OnceLock::new();
    SYMBOLS.get_or_init(|| {
        let mut map = Symbols::new();
        for line in TABLE.lines() {
            let mut parts = line.split('\t');
            let Some(path) = parts.next() else {
                continue;
            };
            let entry = map.entry(path).or_default();
            let (Some(name), Some(kind), Some(minor)) = (parts.next(), parts.next(), parts.next())
            else {
                continue;
            };
            let kind = match kind {
                "C" => Kind::Const,
                "V" => Kind::Var,
                "T" => Kind::Type,
                "f" => Kind::Func,
                "F" => Kind::Field,
                _ => Kind::Method,
            };
            let minor = minor.parse().unwrap_or(0);
            let signature = parts.next().unwrap_or_default();
            entry.push(Symbol {
                name,
                kind,
                minor,
                signature,
            });
        }
        map
    })
}

/// The import paths of the packages of the standard library, sorted:
/// the keys of x/tools' `stdlib.PackageSymbols`.
#[must_use]
pub fn packages() -> &'static [&'static str] {
    static PATHS: OnceLock<Vec<&'static str>> = OnceLock::new();
    PATHS.get_or_init(|| {
        let mut paths: Vec<&'static str> = symbols().keys().copied().collect();
        paths.sort_unstable();
        paths
    })
}

/// Whether `path` is a package of the standard library: x/tools'
/// `stdlib.HasPackage`.
#[must_use]
pub fn has_package(path: &str) -> bool {
    symbols().contains_key(path)
}

/// The symbols of the package of the standard library at `path`, in
/// the manifest's order: x/tools' `stdlib.PackageSymbols[path]`.
#[must_use]
pub fn symbols_of(path: &str) -> &'static [Symbol] {
    symbols().get(path).map_or(&[], Vec::as_slice)
}

/// Whether a file of the Go version `version` may use what Go
/// 1.`minor` brought: x/tools' `versions.AtLeast`.
#[must_use]
pub fn at_least(version: &str, minor: u32) -> bool {
    !before(version, minor)
}

/// Whether the Go version `version` of a file comes before Go 1.`minor`:
/// x/tools' `versions.Before`, where no version is the newest.
fn before(version: &str, minor: u32) -> bool {
    if version.is_empty() {
        return false;
    }
    let release = format!("go1.{minor}");
    gover::version::compare(&gover::version::lang(version), &release).is_lt()
}

/// The objects of the standard-library package `pkg` that are too new
/// for a file of the Go version `version`: x/tools'
/// `TooNewStdSymbols`. A field or method of a type that is too new
/// itself is not among them.
#[must_use]
pub fn too_new(store: &Store, pkg: PkgId, version: &str) -> HashSet<ObjId> {
    let mut disallowed = HashSet::new();
    let Some(package) = store.packages.get(pkg) else {
        return disallowed;
    };
    let path = store.names.get(package.path);
    let at_least = |minor| !version.is_empty() && !before(version, minor);
    let tagged = (path == "testing/synctest" && at_least(24))
        || ((path == "encoding/json/v2" || path == "encoding/json/jsontext") && at_least(25));
    let Some(symbols) = symbols().get(path).filter(|_| !tagged) else {
        return disallowed;
    };
    let lookup = |name: &str| {
        let name = store.names.find(name)?;
        store.scopes.lookup(package.scope, name)
    };
    let mut types = HashSet::new();
    for symbol in symbols {
        if symbol.kind.is_member()
            && before(version, symbol.minor)
            && let Some(obj) = lookup(symbol.name)
        {
            disallowed.insert(obj);
            types.insert(obj);
        }
    }
    for symbol in symbols {
        if symbol.kind.is_member() || !before(version, symbol.minor) {
            continue;
        }
        let (pointer, recv, name) = split(symbol);
        let Some(recv) = lookup(recv).filter(|recv| !types.contains(recv)) else {
            continue;
        };
        let Some(typ) = store.objects.get(recv).and_then(|object| object.typ) else {
            continue;
        };
        if let Lookup::Found { obj, .. } =
            lookup_field_or_method(store, typ, pointer, (Some(pkg), name))
        {
            disallowed.insert(obj);
        }
    }
    disallowed
}

/// Whether the receiver of a method is a pointer, the type and the name
/// of the field or method `symbol`: x/tools' `SplitField` and
/// `SplitMethod`.
fn split(symbol: &Symbol) -> (bool, &'static str, &'static str) {
    let name = symbol.name;
    if symbol.kind == Kind::Field {
        let (recv, field) = name.split_once('.').unwrap_or((name, ""));
        return (false, recv, field);
    }
    let (recv, method) = name.split_once(").").unwrap_or((name, ""));
    let recv = recv.trim_start_matches('(');
    recv.strip_prefix('*')
        .map_or((false, recv, method), |recv| (true, recv, method))
}

#[cfg(test)]
mod tests {
    use super::{Kind, before, split, symbols};

    #[test]
    fn reads_the_table() {
        let tar = symbols().get("archive/tar").map_or_default(Vec::len);
        assert!(tar > 10);
        let sym = symbols()
            .get("archive/tar")
            .and_then(|list| list.iter().find(|s| s.name == "(*Writer).AddFS"))
            .copied();
        assert!(sym.is_some_and(|s| s.kind == Kind::Method && s.minor == 22));
        assert_eq!(sym.map(|s| split(&s)), Some((true, "Writer", "AddFS")));
    }

    #[test]
    fn compares_versions() {
        assert!(before("go1.21", 22));
        assert!(!before("go1.22", 22));
        assert!(!before("", 30));
        assert!(before("go1.21.3", 22));
    }
}
