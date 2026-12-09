//! Where the module cache keeps a module: the directory of its files
//! and the files the `go` command downloads beside them.

use gopath::join;
use json::Value;

use super::modpath::is_module_path;

/// A module at one version: Go's `module.Version`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Release {
    /// The module path.
    pub path: Box<str>,
    /// The version.
    pub version: Box<str>,
}

impl Release {
    /// The module `path` at `version`.
    pub(crate) fn new(path: &str, version: &str) -> Self {
        Self {
            path: path.into(),
            version: version.into(),
        }
    }
}

/// What the module cache says of a version of a module: its `.info`
/// file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Info {
    /// The version.
    pub version: Box<str>,
    /// When it was made, as Go prints a time.
    pub time: Box<str>,
}

/// Go's `module.EscapePath` and `EscapeVersion` for a text they take: an
/// exclamation mark and the small letter in place of each capital, for
/// file systems that take the two for one.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for letter in text.chars() {
        if letter.is_ascii_uppercase() {
            out.push('!');
        }
        out.push(letter.to_ascii_lowercase());
    }
    out
}

/// Whether the module cache has a place for `release`: its path is one
/// that Go's `module.CheckPath` takes and its version is a semantic
/// version in full.
pub fn has_place(release: &Release) -> bool {
    is_full(&release.version) && is_module_path(&release.path)
}

/// Whether `version` is a semantic version in full, which the `go`
/// command takes as it is written: Go's `module.CanonicalVersion`
/// gives it back.
pub fn is_full(version: &str) -> bool {
    // Go keeps the one build text that the `go` command gives a
    // meaning.
    let build = gosemver::build(version);
    let full = gosemver::canonical(version);
    gosemver::is_valid(version)
        && matches!(build, "" | "+incompatible")
        && version.strip_suffix(build) == Some(&*full)
}

/// The directory of the files of `release` in the module cache `cache`:
/// Go's `DownloadDir`.
pub fn dir(cache: &str, release: &Release) -> String {
    let name = format!("{}@{}", escape(&release.path), escape(&release.version));
    join(cache, &name)
}

/// The file that the `go` command keeps for `release` under the
/// extension `kind`, such as `mod` for its `go.mod` file: Go's
/// `CachePath`.
pub fn file(cache: &str, release: &Release, kind: &str) -> String {
    join(&join(cache, "cache/download"), &proxied(release, kind))
}

/// The path of that file as a module proxy serves it, and as the `go`
/// command keeps it below `cache/download`.
pub fn proxied(release: &Release, kind: &str) -> String {
    format!(
        "{}/@v/{}.{kind}",
        escape(&release.path),
        escape(&release.version)
    )
}

/// A number of exactly `digits` digits at the start of `text`, and the
/// rest.
fn number(text: &str, digits: usize) -> Option<(u32, &str)> {
    let (head, rest) = text.split_at_checked(digits)?;
    let is_number = head.bytes().all(|byte| byte.is_ascii_digit());
    Some((is_number.then(|| head.parse().ok()).flatten()?, rest))
}

/// How many days the month `month` of `year` has.
const fn days_in(year: u32, month: u32) -> u32 {
    let is_leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    match month {
        4 | 6 | 9 | 11 => 30,
        2 if is_leap => 29,
        2 => 28,
        _ => 31,
    }
}

/// Whether `text` is a time as Go writes one in an `.info` file: UTC to
/// the second, such as `2020-01-02T03:04:05Z`. Go prints such a time as
/// it is written.
fn is_plain_time(text: &str) -> bool {
    let parts = || {
        let (year, rest) = number(text, 4)?;
        let (month, rest) = number(rest.strip_prefix('-')?, 2)?;
        let (day, rest) = number(rest.strip_prefix('-')?, 2)?;
        let (hour, rest) = number(rest.strip_prefix('T')?, 2)?;
        let (minute, rest) = number(rest.strip_prefix(':')?, 2)?;
        let (second, rest) = number(rest.strip_prefix(':')?, 2)?;
        let is_date = (1..=12).contains(&month) && (1..=days_in(year, month)).contains(&day);
        Some(rest == "Z" && is_date && hour < 24 && minute < 60 && second < 60)
    };
    parts().unwrap_or_default()
}

/// Reads an `.info` file that is written as the `go` command writes
/// one: an object with `Version`, `Time` and at most `Origin`. For
/// anything else there is `None`, because the `go` command reads the
/// file with rules of its own and may write it again.
pub fn read_info(data: &[u8]) -> Option<Info> {
    let Ok(Value::Object(object)) = json::parse(data) else {
        return None;
    };
    let text = |key| match object.get(key) {
        Some(Value::String(text)) => Some(&**text),
        Some(_) | None => None,
    };
    let (version, time) = (text("Version")?, text("Time")?);
    let others = object.len().checked_sub(2)?;
    let is_plain = others == usize::from(object.get("Origin").is_some()) && is_plain_time(time);
    is_plain.then(|| Info {
        version: version.into(),
        time: time.into(),
    })
}

#[cfg(test)]
mod tests {
    use super::{Release, dir, file, has_place, read_info};

    #[test]
    fn a_capital_is_escaped_in_the_cache() {
        let release = Release::new("github.com/Azure/x", "v1.0.0-RC1");
        assert_eq!(dir("/mc", &release), "/mc/github.com/!azure/x@v1.0.0-!r!c1");
        assert_eq!(
            file("/mc", &release, "mod"),
            "/mc/cache/download/github.com/!azure/x/@v/v1.0.0-!r!c1.mod"
        );
    }

    #[test]
    fn only_a_full_version_of_a_module_path_has_a_place() {
        for (path, version, wanted) in [
            ("example.com/x", "v1.0.0", true),
            ("example.com/x", "v2.0.0+incompatible", true),
            ("example.com/x", "v1.0.0+meta", false),
            ("example.com/x", "v1.0", false),
            ("example.com/x", "latest", false),
            ("x", "v1.0.0", false),
            ("example.com/x/v1", "v1.0.0", false),
            ("Example.com/x", "v1.0.0", false),
            ("example.com/X", "v1.0.0", true),
        ] {
            let release = Release::new(path, version);
            assert_eq!(has_place(&release), wanted, "{path} {version}");
        }
    }

    #[test]
    fn an_info_file_is_read_only_as_go_writes_it() {
        let read = |text: &str| read_info(text.as_bytes()).map(|info| (info.version, info.time));
        let plain = Some(("v1.0.0".into(), "2020-02-29T23:59:59Z".into()));
        assert_eq!(
            read(r#"{"Version":"v1.0.0","Time":"2020-02-29T23:59:59Z"}"#),
            plain
        );
        assert_eq!(
            read(
                "{\"Time\":\"2020-02-29T23:59:59Z\",\"Origin\":{\"VCS\":\"git\"},\"Version\":\"v1.0.0\"}\n"
            ),
            plain
        );
        for odd in [
            r#"{"Version":"v1.0.0","Time":"2021-02-29T23:59:59Z"}"#,
            r#"{"Version":"v1.0.0","Time":"2020-02-29T23:59:60Z"}"#,
            r#"{"Version":"v1.0.0","Time":"2020-02-29T23:59:59.5Z"}"#,
            r#"{"Version":"v1.0.0","Time":"2020-02-29T23:59:59+00:00"}"#,
            r#"{"Version":"v1.0.0","Time":"2020-13-01T00:00:00Z"}"#,
            r#"{"Version":"v1.0.0","Time":"2020-+1-01T00:00:00Z"}"#,
            r#"{"Version":"v1.0.0","Time":"2020-04-31T00:00:00Z"}"#,
            r#"{"Version":"v1.0.0","Time":"2020-01-01T24:00:00Z"}"#,
            r#"{"Version":"v1.0.0","Time":"2020-01-01T00:60:00Z"}"#,
            r#"{"Version":"v1.0.0","Time":"2020-01-01T00:00:00Z","Short":"x"}"#,
            r#"{"version":"v1.0.0","Time":"2020-01-01T00:00:00Z"}"#,
            r#"{"Version":1,"Time":"2020-01-01T00:00:00Z"}"#,
            r#"{"Version":"v1.0.0"}"#,
            r#"["v1.0.0"]"#,
            "",
        ] {
            assert_eq!(read(odd), None, "{odd}");
        }
    }
}
