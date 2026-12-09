//! The `ignore` lines of a `go.mod` file: Go's `search.IgnorePatterns`.

/// The directories of a module that its `ignore` lines keep out of a
/// pattern with `...`. A package in such a directory is still found
/// when a pattern names its directory or another package imports it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ignores {
    /// The lines that start with `./`, without that start: directories
    /// counted from the root of the module.
    anchored: Vec<Box<[u8]>>,
    /// The other lines: directories of that name anywhere in the
    /// module.
    anywhere: Vec<Box<[u8]>>,
}

/// Go's `normalizePath`: `path` between two slashes, so that a line
/// matches whole names alone.
fn normalized(path: &[u8]) -> Box<[u8]> {
    let mut text = Vec::with_capacity(path.len().saturating_add(2));
    if !path.starts_with(b"/") {
        text.push(b'/');
    }
    text.extend_from_slice(path);
    if !text.ends_with(b"/") {
        text.push(b'/');
    }
    text.into()
}

impl Ignores {
    /// The lines `written`, each the unquoted path of an `ignore` line.
    pub(crate) fn new<'a, I: Iterator<Item = &'a [u8]>>(written: I) -> Self {
        let mut ignores = Self::default();
        for line in written {
            match line.strip_prefix(b"./") {
                Some(rest) => ignores.anchored.push(normalized(rest)),
                None => ignores.anywhere.push(normalized(line)),
            }
        }
        ignores
    }

    /// Whether no line is there.
    const fn is_empty(&self) -> bool {
        self.anchored.is_empty() && self.anywhere.is_empty()
    }

    /// Go's `ShouldIgnore`: whether a line keeps out the directory
    /// `dir`, a path from the root of the module, which is `.` for the
    /// root itself. Go compares texts, so `ignore .` and `ignore ./`
    /// keep the root out, and a walk that starts there finds nothing.
    pub(crate) fn hides(&self, dir: &str) -> bool {
        if dir.is_empty() || self.is_empty() {
            return false;
        }
        let dir = normalized(dir.as_bytes());
        let is_within = |line: &[u8]| dir.windows(line.len()).any(|part| part == line);
        self.anchored.iter().any(|line| dir.starts_with(line))
            || self.anywhere.iter().any(|line| is_within(line))
    }
}

#[cfg(test)]
mod tests {
    use super::Ignores;

    #[test]
    fn lines_hide_directories_as_go_hides_them() {
        let lines: [&[u8]; 5] = [b"./test", b"gen", b"a/b", b"./deep/x/", b"/abs"];
        let ignores = Ignores::new(lines.into_iter());
        for (dir, wanted) in [
            (".", false),
            ("test", true),
            ("test/x", true),
            ("sub/test", false),
            ("tests", false),
            ("gen", true),
            ("x/gen/y", true),
            ("generic", false),
            ("a/b", true),
            ("x/a/b/y", true),
            ("a/c/b", false),
            ("deep/x", true),
            ("deep", false),
            ("abs", true),
            ("x/abs", true),
            ("", false),
        ] {
            assert_eq!(ignores.hides(dir), wanted, "{dir}");
        }
    }

    #[test]
    fn a_line_for_the_root_hides_the_whole_module() {
        for (line, below) in [(&b"."[..], false), (b"./", true), (b"", true), (b"/", true)] {
            let ignores = Ignores::new([line].into_iter());
            let shown = String::from_utf8_lossy(line);
            assert!(ignores.hides("."), "{shown}");
            assert_eq!(ignores.hides("a"), below, "{shown}");
        }
        assert!(!Ignores::default().hides("."));
    }
}
