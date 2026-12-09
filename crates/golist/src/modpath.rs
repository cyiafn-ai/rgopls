//! The checks the `go` command makes on an import path and on a file
//! name: `CheckImportPath` and `CheckFilePath` of `golang.org/x/mod`,
//! and the fold and argument checks of `cmd/go`.

use gosyntax::literal::{quote, quote_rune};
use gounicode::{is_letter, simple_fold};

/// The names Windows keeps for itself.
const WINDOWS_NAMES: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// What kind of path is checked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum PathKind {
    /// An import path.
    Import,
    /// The path of a module.
    Module,
    /// The path of a file.
    File,
}

/// Whether a character may be in a module path.
const fn mod_path_ok(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '-' | '.' | '_' | '~')
}

/// Whether a character may be in a path of kind `kind`.
fn char_ok(ch: char, kind: PathKind) -> bool {
    match kind {
        PathKind::Import => mod_path_ok(ch) || ch == '+',
        PathKind::Module => mod_path_ok(ch),
        PathKind::File if ch.is_ascii() => {
            ch.is_ascii_alphanumeric() || "!#$%&()+,-.=@[]^_{}~ ".contains(ch)
        }
        PathKind::File => is_letter(ch),
    }
}

/// Go's `checkElem`: what is wrong with one element of a path.
fn check_element(element: &str, kind: PathKind) -> Result<(), String> {
    if element.is_empty() {
        return Err("empty path element".into());
    }
    if element.bytes().all(|byte| byte == b'.') {
        return Err(format!("invalid path element {}", quote(element)));
    }
    if element.starts_with('.') && kind == PathKind::Module {
        return Err("leading dot in path element".into());
    }
    if element.ends_with('.') {
        return Err("trailing dot in path element".into());
    }
    if let Some(bad) = element.chars().find(|&ch| !char_ok(ch, kind)) {
        return Err(format!("invalid char {}", quote_rune(bad)));
    }
    let short = element.split_once('.').map_or(element, |(short, _)| short);
    if WINDOWS_NAMES
        .iter()
        .any(|name| name.eq_ignore_ascii_case(short))
    {
        return Err(format!(
            "{} disallowed as path element component on Windows",
            quote(short)
        ));
    }
    if kind == PathKind::File {
        return Ok(());
    }
    let digits_after_tilde = short.rsplit_once('~').is_some_and(|(_, tail)| {
        !tail.is_empty() && tail.bytes().all(|byte| byte.is_ascii_digit())
    });
    if digits_after_tilde {
        return Err("trailing tilde and digits in path element".into());
    }
    Ok(())
}

/// Go's `checkPath`, for a path that is UTF-8.
fn check_path(path: &str, kind: PathKind) -> Result<(), String> {
    if path.is_empty() {
        return Err("empty string".into());
    }
    if path.starts_with('-') && kind != PathKind::File {
        return Err("leading dash".into());
    }
    if path.contains("//") {
        return Err("double slash".into());
    }
    if path.ends_with('/') {
        return Err("trailing slash".into());
    }
    path.split('/')
        .try_for_each(|element| check_element(element, kind))
}

/// Go's `module.CheckImportPath`: the error for an import path that the
/// `go` command refuses, in Go's words.
pub fn check_import_path(path: &str) -> Result<(), String> {
    check_path(path, PathKind::Import)
        .map_err(|fault| format!("malformed import path {}: {fault}", quote(path)))
}

/// Whether Go's `module.CheckPath` takes `path` as the path of a module
/// that can be downloaded: its first element looks like a host name, and
/// a major version at its end is written as Go wants it.
pub fn is_module_path(path: &str) -> bool {
    let host = path.split_once('/').map_or(path, |(host, _)| host);
    let is_host = host.contains('.')
        && host
            .chars()
            .all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || matches!(ch, '-' | '.'));
    is_host
        && check_path(path, PathKind::Module).is_ok()
        && gomodfile::path_major(path.as_bytes()).is_some()
}

/// Whether Go's `module.CheckFilePath` takes `path`.
pub fn is_file_path(path: &str) -> bool {
    check_path(path, PathKind::File).is_ok()
}

/// Go's `str.ToFold`: a text that is the same for two texts exactly when
/// they differ only in the case of their letters.
pub fn to_fold(text: &str) -> String {
    if text
        .bytes()
        .all(|byte| byte.is_ascii() && !byte.is_ascii_uppercase())
    {
        return text.into();
    }
    text.chars()
        .map(|ch| {
            let mut least = ch;
            loop {
                let next = simple_fold(least);
                if next <= least {
                    break next.to_ascii_lowercase();
                }
                least = next;
            }
        })
        .collect()
}

/// Go's `load.SafeArg`: whether a name can be given to a tool without
/// being taken for a flag.
pub fn is_safe_arg(name: &str) -> bool {
    name.chars().next().is_some_and(|first| {
        first.is_ascii_alphanumeric() || matches!(first, '.' | '_' | '/') || !first.is_ascii()
    })
}

#[cfg(test)]
mod tests {
    use super::{check_import_path, is_file_path, is_module_path, is_safe_arg, to_fold};
    use crate::tests::limited;

    #[test]
    fn an_import_path_is_refused_in_gos_words() {
        limited(|| {
            // Answers of Go's `module.CheckImportPath`.
            for (path, wanted) in [
                ("a/b", ""),
                ("a+b/c.d~x", ""),
                ("", "malformed import path \"\": empty string"),
                ("-a", "malformed import path \"-a\": leading dash"),
                ("a//b", "malformed import path \"a//b\": double slash"),
                ("a/", "malformed import path \"a/\": trailing slash"),
                (
                    "a/../b",
                    "malformed import path \"a/../b\": invalid path element \"..\"",
                ),
                (
                    "a/b.",
                    "malformed import path \"a/b.\": trailing dot in path element",
                ),
                ("a b", "malformed import path \"a b\": invalid char ' '"),
                (
                    "a/\u{e9}",
                    "malformed import path \"a/\u{e9}\": invalid char '\u{e9}'",
                ),
                (
                    "a/con.x",
                    "malformed import path \"a/con.x\": \"con\" disallowed as path element component on Windows",
                ),
                (
                    "a/b~12.x",
                    "malformed import path \"a/b~12.x\": trailing tilde and digits in path element",
                ),
                ("a/b~", ""),
                ("a/.b", ""),
                (
                    "a/b~x~1",
                    "malformed import path \"a/b~x~1\": trailing tilde and digits in path element",
                ),
                ("a/b~1~x", ""),
                ("a/b~1x", ""),
                ("a/x.con", ""),
                ("/a", "malformed import path \"/a\": empty path element"),
                (
                    "a/con.x.y",
                    "malformed import path \"a/con.x.y\": \"con\" disallowed as path element component on Windows",
                ),
                ("a b*", "malformed import path \"a b*\": invalid char ' '"),
            ] {
                let got = check_import_path(path).err().unwrap_or_default();
                assert_eq!(got, wanted, "{path}");
            }
        });
    }

    #[test]
    fn a_file_name_is_checked_as_go_checks_it() {
        limited(|| {
            for (name, wanted) in [
                ("a.txt", true),
                ("a b", true),
                ("-a", true),
                ("\u{e9}", true),
                ("a~1", true),
                ("a*", false),
                ("a.", false),
                ("nul", false),
                ("", false),
            ] {
                assert_eq!(is_file_path(name), wanted, "{name}");
            }
        });
    }

    #[test]
    fn the_device_names_of_windows_are_refused() {
        limited(|| {
            // The names of Go's `badWindowsNames`, which has no COM0 and
            // no LPT0.
            let numbered = (1..=9).flat_map(|port| [format!("com{port}"), format!("LPT{port}")]);
            let plain = ["con", "PRN", "aux", "NUL"].map(String::from);
            for name in plain.into_iter().chain(numbered) {
                assert!(!is_file_path(&name), "{name}");
                assert!(!is_file_path(&format!("{name}.txt")), "{name}.txt");
            }
            for name in ["com0", "lpt0", "com10", "conx", "aux1", "lpt"] {
                assert!(is_file_path(name), "{name}");
            }
        });
    }

    #[test]
    fn a_module_path_starts_with_a_host_name() {
        // Answers of Go's `module.CheckPath`.
        for (path, wanted) in [
            ("example.com/x", true),
            ("example.com", true),
            ("ex-ample.com/X/v2", true),
            ("gopkg.in/yaml.v3", true),
            ("example/x", false),
            ("-example.com/x", false),
            ("Example.com/x", false),
            ("example.com:80/x", false),
            ("example.com/x/v1", false),
            ("example.com/x/v02", false),
            ("gopkg.in/yaml", false),
            ("example.com/x.", false),
            ("example.com//x", false),
            ("example.com/.d/x", false),
            ("example.com/x/.d", false),
            ("example.com/d./x", false),
            ("", false),
        ] {
            assert_eq!(is_module_path(path), wanted, "{path}");
        }
    }

    #[test]
    fn folding_keeps_what_case_does_not_tell_apart() {
        limited(|| {
            assert_eq!(to_fold("abc/d"), "abc/d", "nothing to fold");
            assert_eq!(to_fold("ABC"), "abc", "upper case alone");
            assert_eq!(to_fold("aBc"), "abc", "upper case");
            assert_eq!(to_fold("\u{212a}"), "k", "the Kelvin sign");
            assert_eq!(
                to_fold("\u{3a3}\u{3c3}\u{3c2}"),
                "\u{3a3}\u{3a3}\u{3a3}",
                "sigmas"
            );
            assert!(
                is_safe_arg("a") && is_safe_arg("_a") && is_safe_arg("\u{e9}"),
                "safe"
            );
            assert!(
                !is_safe_arg("-a") && !is_safe_arg("") && !is_safe_arg("@a"),
                "unsafe"
            );
        });
    }
}
