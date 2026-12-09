//! File paths and import paths, cut and compared as the `go` command
//! does it. A file path is absolute and uses `/`.

/// Whether the slash-separated path `path` starts with the elements of
/// `prefix`: Go's `str.HasPathPrefix`.
pub fn has_path_prefix(path: &str, prefix: &str) -> bool {
    let Some(rest) = path.strip_prefix(prefix) else {
        return false;
    };
    rest.is_empty() || prefix.is_empty() || prefix.ends_with('/') || rest.starts_with('/')
}

/// What is left of the file path `path` under the directory `dir`, or
/// `path` itself where it is not under it: Go's `str.TrimFilePathPrefix`.
pub fn trim_path_prefix<'a>(path: &'a str, dir: &str) -> &'a str {
    if dir.is_empty() || !has_path_prefix(path, dir) {
        return path;
    }
    let rest = path.strip_prefix(dir).unwrap_or(path);
    rest.strip_prefix('/').unwrap_or(rest)
}

/// Where `path` is under the directory `dir`: `.` for the directory
/// itself, and `None` for a path outside it. It is Go's `search.InDir`
/// without the links, which the loader does not follow.
pub fn in_dir<'a>(path: &'a str, dir: &str) -> Option<&'a str> {
    let rest = trim_path_prefix(path, dir);
    if rest.len() == path.len() {
        return None;
    }
    Some(if rest.is_empty() { "." } else { rest })
}

/// The directory of the file path `path`: Go's `filepath.Dir` for a
/// clean path.
pub fn parent(path: &str) -> &str {
    match path.rsplit_once('/') {
        Some(("", _)) => "/",
        Some((dir, _)) => dir,
        None => ".",
    }
}

/// The last element of `path`, whatever slashes follow it: Go's
/// `path.Base`.
pub fn base(path: &str) -> &str {
    let named = path.trim_end_matches('/');
    match named.rsplit_once('/') {
        _ if path.is_empty() => ".",
        _ if named.is_empty() => "/",
        Some((_, name)) => name,
        None => named,
    }
}

/// Whether an import path names a directory: Go's `build.IsLocalImport`.
pub fn is_local_import(path: &str) -> bool {
    path == "." || path == ".." || path.starts_with("./") || path.starts_with("../")
}

/// Whether the first element of an import path has no dot, which is what
/// the paths of the standard library look like: Go's
/// `search.IsStandardImportPath`.
pub fn is_standard_import_path(path: &str) -> bool {
    let first = path.split_once('/').map_or(path, |(first, _)| first);
    !first.contains('.')
}

/// The path of `target` as seen from the directory `from`: Go's
/// `filepath.Rel` for two clean absolute paths.
pub fn relative(from: &str, target: &str) -> String {
    let mut from_rest = from
        .split('/')
        .filter(|element| !element.is_empty())
        .peekable();
    let mut target_rest = target
        .split('/')
        .filter(|element| !element.is_empty())
        .peekable();
    while let (Some(one), Some(other)) = (from_rest.peek(), target_rest.peek()) {
        if one != other {
            break;
        }
        from_rest.next();
        target_rest.next();
    }
    let elements: Vec<&str> = from_rest.map(|_| "..").chain(target_rest).collect();
    if elements.is_empty() {
        ".".into()
    } else {
        elements.join("/")
    }
}

#[cfg(test)]
mod tests {
    use super::{base, has_path_prefix, in_dir, parent, relative, trim_path_prefix};

    #[test]
    fn a_prefix_ends_where_an_element_ends() {
        for (path, prefix, wanted) in [
            ("a/b", "a", true),
            ("a/b", "a/", true),
            ("a/b", "a/b", true),
            ("ab", "a", false),
            ("a", "a/b", false),
            ("a", "", true),
            ("", "", true),
        ] {
            assert_eq!(
                has_path_prefix(path, prefix),
                wanted,
                "{path} under {prefix}"
            );
        }
    }

    #[test]
    fn a_path_is_cut_under_its_directory() {
        assert_eq!(trim_path_prefix("/a/b/c", "/a"), "b/c", "under");
        assert_eq!(trim_path_prefix("/a", "/a"), "", "the same");
        assert_eq!(trim_path_prefix("/ab", "/a"), "/ab", "not under");
        assert_eq!(in_dir("/a/b", "/a"), Some("b"), "under");
        assert_eq!(in_dir("/a", "/a"), Some("."), "the same");
        assert_eq!(in_dir("/ab", "/a"), None, "not under");
        assert_eq!(parent("/a/b"), "/a", "a directory");
        assert_eq!(parent("/a"), "/", "the root");
        // Answers of Go's `path.Base`.
        for (path, wanted) in [
            ("a/b", "b"),
            ("a/b//", "b"),
            ("b", "b"),
            ("", "."),
            ("//", "/"),
        ] {
            assert_eq!(base(path), wanted, "{path}");
        }
    }

    #[test]
    fn a_relative_path_climbs_and_descends() {
        // Answers of Go's `filepath.Rel`.
        for (from, target, wanted) in [
            ("/a/b", "/a/b", "."),
            ("/a/b", "/a/b/c/d", "c/d"),
            ("/a/b", "/a", ".."),
            ("/a/b", "/a/c", "../c"),
            ("/a/b", "/x/y", "../../x/y"),
            ("/", "/a", "a"),
            ("/a", "/", ".."),
        ] {
            assert_eq!(relative(from, target), wanted, "{target} from {from}");
        }
    }
}
