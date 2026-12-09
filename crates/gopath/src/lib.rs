//! File paths as Go's `path` and `path/filepath` clean and join them, for
//! paths with `/` between their elements.

use std::borrow::Cow;

/// The shortest path that names what `path` names without looking at the
/// file system: Go's `Clean`.
///
/// Empty and `.` elements go, a `..` takes the element before it away, a
/// `..` at the start of a rooted path goes, and the empty path is `.`.
#[must_use]
pub fn clean(path: &str) -> String {
    cleaned(path).into_owned()
}

/// [`clean`] without a copy of a path that is clean as it stands, as
/// most paths are.
#[must_use]
pub fn cleaned(path: &str) -> Cow<'_, str> {
    if is_clean(path) {
        return Cow::Borrowed(path);
    }
    let rooted = is_abs(path);
    let mut kept: Vec<&str> = Vec::new();
    // How many of the kept elements are `..`, which nothing can take away.
    let mut climbs = 0;
    for element in path.split('/') {
        match element {
            "" | "." => {}
            ".." if kept.len() > climbs => {
                kept.pop();
            }
            ".." if rooted => {}
            ".." => {
                kept.push(element);
                climbs += 1;
            }
            _ => kept.push(element),
        }
    }
    let cleaned = kept.join("/");
    Cow::Owned(if rooted {
        format!("/{cleaned}")
    } else if cleaned.is_empty() {
        ".".to_owned()
    } else {
        cleaned
    })
}

/// `dir` and `name` as one clean path: Go's `Join` of the two. An empty
/// part is left out, and two empty parts give the empty path.
#[must_use]
pub fn join(dir: &str, name: &str) -> String {
    match (dir.is_empty(), name.is_empty()) {
        (true, true) => String::new(),
        (true, false) => clean(name),
        (false, true) => clean(dir),
        (false, false) => {
            let mut joined = String::with_capacity(dir.len() + 1 + name.len());
            joined.push_str(dir);
            joined.push('/');
            joined.push_str(name);
            if is_clean(&joined) {
                joined
            } else {
                clean(&joined)
            }
        }
    }
}

/// Whether `path` is surely its own clean form: it has no empty, `.` or
/// `..` element. Most paths that are cleaned are, and need no second
/// look. A clean path that climbs, such as `../a`, is not told apart
/// from one that is not clean.
fn is_clean(path: &str) -> bool {
    let elements = path.strip_prefix('/').unwrap_or(path);
    // How long the element is so far, and whether it is dots alone.
    let (mut len, mut dots) = (0_usize, true);
    for byte in elements.bytes() {
        if byte != b'/' {
            dots &= byte == b'.';
            len += 1;
        } else if len == 0 || (dots && len <= 2) {
            return false;
        } else {
            (len, dots) = (0, true);
        }
    }
    len > 2 || (len > 0 && !dots)
}

/// `path` without its last element, cleaned: Go's `filepath.Dir`. A
/// path without a slash is in `.`.
#[must_use]
pub fn dir(path: &str) -> String {
    let slash = path.rfind('/');
    clean(
        slash
            .and_then(|slash| path.get(..=slash))
            .unwrap_or_default(),
    )
}

/// The extension of `path`: Go's `filepath.Ext`, what the last element
/// has from its last dot on, and nothing when it has no dot.
#[must_use]
pub fn ext(path: &str) -> &str {
    let name = path.rsplit('/').next().unwrap_or_default();
    name.rfind('.')
        .and_then(|dot| name.get(dot..))
        .unwrap_or_default()
}

/// Whether `path` starts at the root: Go's `IsAbs`.
#[must_use]
pub fn is_abs(path: &str) -> bool {
    path.starts_with('/')
}

/// A directory that many names are joined to, as `join` joins each.
/// The directory is cleaned once, and a plain name, the usual case of
/// a file in the directory, is put behind it as it is.
#[derive(Clone, Debug)]
pub struct Base<'a> {
    /// The directory as it was given.
    dir: &'a str,
    /// The clean directory with a slash behind it, if the directory
    /// starts at the root: behind another, a name is not always what
    /// follows the slash.
    prefix: Option<String>,
}

impl<'a> Base<'a> {
    /// The directory `dir`.
    #[must_use]
    pub fn new(dir: &'a str) -> Self {
        let prefix = is_abs(dir).then(|| {
            let mut prefix = clean(dir);
            if prefix != "/" {
                prefix.push('/');
            }
            prefix
        });
        Self { dir, prefix }
    }

    /// The directory and `name` joined: what `join` makes of the two.
    #[must_use]
    pub fn join(&self, name: &str) -> String {
        let plain = !name.is_empty() && !name.contains('/') && name != "." && name != "..";
        match &self.prefix {
            Some(prefix) if plain => {
                let mut joined = String::with_capacity(prefix.len() + name.len());
                joined.push_str(prefix);
                joined.push_str(name);
                joined
            }
            Some(_) | None => join(self.dir, name),
        }
    }
}

/// The path that leads from the directory `base` to `target`, found
/// from the two paths alone: Go's `filepath.Rel`.
///
/// Nothing when there is none, as from a path that starts above where
/// it is to one that does not, or when only one of the two is from
/// the root.
#[must_use]
pub fn rel(base: &str, target: &str) -> Option<String> {
    let (base, target) = (clean(base), clean(target));
    if base == target {
        return Some(".".to_owned());
    }
    let base = if base == "." { "" } else { base.as_str() };
    if base.starts_with('/') != target.starts_with('/') {
        return None;
    }
    // Where the next element of a path ends.
    let end_of = |path: &str, from: usize| {
        let rest = path.get(from..).unwrap_or_default();
        rest.find('/').map_or(path.len(), |at| from + at)
    };
    // The elements the two start with alike are passed over.
    let (mut left, mut ahead) = (0, 0);
    let (mut left_end, mut ahead_end) = (0, 0);
    // The two differ, so an element of one is not that of the other
    // before both end.
    while left_end < base.len() || ahead_end < target.len() || left == 0 {
        left_end = end_of(base, left_end);
        ahead_end = end_of(&target, ahead_end);
        if base.get(left..left_end) != target.get(ahead..ahead_end) {
            break;
        }
        left_end = (left_end + 1).min(base.len());
        ahead_end = (ahead_end + 1).min(target.len());
        (left, ahead) = (left_end, ahead_end);
    }
    if base.get(left..left_end) == Some("..") {
        return None;
    }
    let up = base.get(left..).unwrap_or_default();
    let down = target.get(ahead..).unwrap_or_default();
    if up.is_empty() {
        return Some(down.to_owned());
    }
    // One step up for each element of the base that is left.
    let mut path = "..".to_owned();
    for _ in up.matches('/') {
        path.push_str("/..");
    }
    if !down.is_empty() {
        path.push('/');
        path.push_str(down);
    }
    Some(clean(&path))
}

#[cfg(test)]
mod tests {
    use super::{Base, clean, ext, is_abs, join, rel};

    #[test]
    fn a_name_joined_to_a_base_is_the_two_joined() {
        let dirs = [
            "", ".", "/", "//", "/a", "/a/", "/a/../b", "a", "a/b/", "..", "/a/./b//",
        ];
        let names = [
            "", ".", "..", "x.go", "..x", "x/y", "/x", "x/", "../x", "...", "a b",
        ];
        for dir in dirs {
            let base = Base::new(dir);
            for name in names {
                assert_eq!(base.join(name), join(dir, name), "{dir:?} {name:?}");
            }
        }
    }

    /// `exttests` of Go's `path_test.go`, and a name of dots alone.
    const EXTENSIONS: [[&str; 2]; 7] = [
        ["path.go", ".go"],
        ["path.pb.go", ".go"],
        ["a.dir/b", ""],
        ["a.dir/b.go", ".go"],
        ["a.dir/", ""],
        ["", ""],
        ["a/..", "."],
    ];

    #[test]
    fn the_extension_is_what_follows_the_last_dot_of_the_last_element() {
        for [path, wanted] in EXTENSIONS {
            assert_eq!(ext(path), wanted, "{path}");
        }
    }

    /// `cleantests` of Go's `path_test.go`: a path and its clean form.
    const CLEANED: [[&str; 2]; 37] = [
        ["", "."],
        ["abc", "abc"],
        ["abc/def", "abc/def"],
        ["a/b/c", "a/b/c"],
        [".", "."],
        ["..", ".."],
        ["../..", "../.."],
        ["../../abc", "../../abc"],
        ["/abc", "/abc"],
        ["/", "/"],
        ["abc/", "abc"],
        ["abc/def/", "abc/def"],
        ["a/b/c/", "a/b/c"],
        ["./", "."],
        ["../", ".."],
        ["../../", "../.."],
        ["/abc/", "/abc"],
        ["abc//def//ghi", "abc/def/ghi"],
        ["//abc", "/abc"],
        ["///abc", "/abc"],
        ["//abc//", "/abc"],
        ["abc//", "abc"],
        ["abc/./def", "abc/def"],
        ["/./abc/def", "/abc/def"],
        ["abc/.", "abc"],
        ["abc/def/ghi/../jkl", "abc/def/jkl"],
        ["abc/def/../ghi/../jkl", "abc/jkl"],
        ["abc/def/..", "abc"],
        ["abc/def/../..", "."],
        ["/abc/def/../..", "/"],
        ["abc/def/../../..", ".."],
        ["/abc/def/../../..", "/"],
        ["abc/def/../../../ghi/jkl/../../../mno", "../../mno"],
        ["abc/./../def", "def"],
        ["abc//./../def", "def"],
        ["abc/../../././../def", "../../def"],
        // Not in Go's table: a name that only starts with dots is kept.
        ["a/.../..b/.c/..", "a/.../..b"],
    ];

    #[test]
    fn a_path_cleans_to_what_go_makes_of_it() {
        for [path, cleaned] in CLEANED {
            assert_eq!(clean(path), cleaned, "{path}");
            assert_eq!(clean(cleaned), cleaned, "{cleaned} is clean");
        }
    }

    /// The rows of `jointests` of Go's `path_test.go` with two parts.
    const JOINED: [[&str; 3]; 10] = [
        ["a", "b", "a/b"],
        ["a", "", "a"],
        ["", "b", "b"],
        ["/", "a", "/a"],
        ["/", "", "/"],
        ["a/", "b", "a/b"],
        ["a/", "", "a"],
        ["", "", ""],
        // Not in Go's table: the name can climb out of the directory.
        ["/a/b", "../c", "/a/c"],
        ["", "a//b/", "a/b"],
    ];

    #[test]
    fn two_parts_join_to_one_clean_path() {
        for [dir, name, joined] in JOINED {
            assert_eq!(join(dir, name), joined, "{dir} + {name}");
        }
    }

    /// The cases of Go's `TestDir`.
    #[test]
    fn a_path_is_in_the_directory_go_names() {
        let cases = [
            ["", "."],
            [".", "."],
            ["/.", "/"],
            ["/", "/"],
            ["/foo", "/"],
            ["x/", "x"],
            ["abc", "."],
            ["abc/def", "abc"],
            ["a/b/.x", "a/b"],
            ["a/b/c.", "a/b"],
            ["a/b/c.x", "a/b"],
        ];
        for [path, dir] in cases {
            assert_eq!(super::dir(path), dir, "{path}");
        }
    }

    /// Go's `reltests`: a directory, a path, and the way from the one
    /// to the other, or `err` where there is none.
    const RELATIVE: [[&str; 3]; 43] = [
        ["a/b", "a/b", "."],
        ["a/b/.", "a/b", "."],
        ["a/b", "a/b/.", "."],
        ["./a/b", "a/b", "."],
        ["a/b", "./a/b", "."],
        ["ab/cd", "ab/cde", "../cde"],
        ["ab/cd", "ab/c", "../c"],
        ["a/b", "a/b/c/d", "c/d"],
        ["a/b", "a/b/../c", "../c"],
        ["a/b/../c", "a/b", "../b"],
        ["a/b/c", "a/c/d", "../../c/d"],
        ["a/b", "c/d", "../../c/d"],
        ["a/b/c/d", "a/b", "../.."],
        ["a/b/c/d", "a/b/", "../.."],
        ["a/b/c/d/", "a/b", "../.."],
        ["a/b/c/d/", "a/b/", "../.."],
        ["../../a/b", "../../a/b/c/d", "c/d"],
        ["/a/b", "/a/b", "."],
        ["/a/b/.", "/a/b", "."],
        ["/a/b", "/a/b/.", "."],
        ["/ab/cd", "/ab/cde", "../cde"],
        ["/ab/cd", "/ab/c", "../c"],
        ["/a/b", "/a/b/c/d", "c/d"],
        ["/a/b", "/a/b/../c", "../c"],
        ["/a/b/../c", "/a/b", "../b"],
        ["/a/b/c", "/a/c/d", "../../c/d"],
        ["/a/b", "/c/d", "../../c/d"],
        ["/a/b/c/d", "/a/b", "../.."],
        ["/a/b/c/d", "/a/b/", "../.."],
        ["/a/b/c/d/", "/a/b", "../.."],
        ["/a/b/c/d/", "/a/b/", "../.."],
        ["/../../a/b", "/../../a/b/c/d", "c/d"],
        [".", "a/b", "a/b"],
        [".", "..", ".."],
        ["", "../../.", "../.."],
        ["..", ".", "err"],
        ["..", "a", "err"],
        ["../..", "..", "err"],
        ["a", "/a", "err"],
        ["/a", "a", "err"],
        // Not in Go's table: the root, and what Go makes of a way
        // down to where it started.
        ["/", "/a", "a"],
        ["a", ".", ".."],
        ["a/b", "", "../.."],
    ];

    #[test]
    fn the_way_from_a_directory_to_a_path_is_go_s() {
        for [base, target, wanted] in RELATIVE {
            let found = rel(base, target);
            let found = found.as_deref().unwrap_or("err");
            assert_eq!(found, wanted, "{base} to {target}");
        }
    }

    #[test]
    fn a_path_from_the_root_is_absolute() {
        assert!(is_abs("/"));
        assert!(is_abs("/a"));
        assert!(!is_abs("a/"));
        assert!(!is_abs(""));
    }
}
