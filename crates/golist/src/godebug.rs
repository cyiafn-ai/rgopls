//! The GODEBUG settings that the `go` command knows, and its checks of
//! a `godebug` line of `go.mod` or `go.work` and of the `//go:debug`
//! lines of a package: Go's `internal/godebugs`, `CheckGodebug`,
//! `ParseGoDebug` and `checkDirectives`.
//!
//! The settings are a table of the toolchain, and this one is Go
//! 1.27's. A caller asks [`is_known_to`] first and leaves the lines of
//! another toolchain to the `go` command.

use std::cmp::Ordering;
use std::fmt::Write as _;

use gobuild::DebugLine;
use gosyntax::literal::quote;
use gover::{compare, is_valid, lang};

use super::files::Files;
use super::needs::{NeedsGo, Step};
use super::package::{Build, Loading};
use super::paths::parent;
use super::session::Session;

/// The language version of the toolchain whose settings these are.
const TABLE_GO: &str = "1.27";

/// Go's `godebugs.All`: the names of the settings, sorted.
pub const KNOWN: [&str; 50] = [
    "allowmultiplevcs",
    "containermaxprocs",
    "cryptocustomrand",
    "dataindependenttiming",
    "decoratemappings",
    "embedfollowsymlinks",
    "execerrdot",
    "fips140",
    "fips140ems",
    "gocachehash",
    "gocachetest",
    "gocacheverify",
    "gotestjsonbuildtext",
    "htmlmetacontenturlescape",
    "http2client",
    "http2debug",
    "http2server",
    "httpcookiemaxnum",
    "httplaxcontentlength",
    "httpmuxgo121",
    "httpservecontentkeepheaders",
    "installgoroot",
    "jstmpllitinterp",
    "multipartmaxheaders",
    "multipartmaxparts",
    "multipathtcp",
    "netdns",
    "netedns0",
    "panicnil",
    "randautoseed",
    "randseednop",
    "rsa1024min",
    "tarinsecurepath",
    "tlsmaxrsasize",
    "tlsmlkem",
    "tlssecpmlkem",
    "tlssha1",
    "tracebacklabels",
    "updatemaxprocs",
    "urlmaxqueryparams",
    "urlstrictcolons",
    "winreadlinkvolume",
    "winsymlink",
    "x509negativeserial",
    "x509rsacrt",
    "x509sha256skid",
    "x509sslcertoverrideplatform",
    "x509usefallbackroots",
    "x509usepolicies",
    "zipinsecurepath",
];

/// A setting that Go has removed: one of Go's `godebugs.Removed`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Removed {
    /// The name.
    pub name: &'static str,
    /// The minor version of the Go that removed it.
    pub minor: u32,
    /// The values that ask for the behaviour that is gone. The `go`
    /// command refuses these and takes any other.
    pub old: &'static [&'static str],
}

/// Go's `godebugs.Removed`, in Go's order.
pub const REMOVED: [Removed; 9] = [
    removed("x509sha1", 24, &["1"]),
    removed("tlskyber", 24, &["0"]),
    removed("gotypesalias", 27, &["0"]),
    removed("tlsunsafeekm", 27, &["1"]),
    removed("tlsrsakex", 27, &["1"]),
    removed("tls3des", 27, &["1"]),
    removed("tls10server", 27, &["1"]),
    removed("x509keypairleaf", 27, &["0"]),
    removed("asynctimerchan", 27, &["1", "2"]),
];

/// One row of [`REMOVED`].
const fn removed(name: &'static str, minor: u32, old: &'static [&'static str]) -> Removed {
    Removed { name, minor, old }
}

/// Whether the toolchain of the version `local`, such as `1.27.0`, has
/// the settings of this table.
#[must_use]
pub fn is_known_to(local: &str) -> bool {
    lang(local) == TABLE_GO
}

/// Go's `CheckGodebug`: what is wrong with the setting `key=value`, in
/// Go's words. `verb` is what the setting is called in them, and
/// `local` the version of the toolchain.
///
/// # Errors
///
/// The words of the `go` command.
pub fn check(verb: &str, key: &str, value: &str, local: &str) -> Result<(), String> {
    let has_space = |text: &str| text.contains([' ', '\t']);
    let shape = [
        (has_space(key), "key contains space"),
        (has_space(value), "value contains space"),
        (key.contains(','), "key contains comma"),
        (value.contains(','), "value contains comma"),
    ];
    if let Some((_, words)) = shape.into_iter().find(|(is_wrong, _)| *is_wrong) {
        return Err(words.into());
    }
    if key == "default" {
        let version = value.strip_prefix("go").filter(|version| is_valid(version));
        let Some(version) = version else {
            return Err("value for default= must be goVERSION".into());
        };
        if compare(version, local) == Ordering::Greater {
            return Err(format!("default={value} too new (toolchain is go{local})"));
        }
        return Ok(());
    }
    if KNOWN.binary_search(&key).is_ok() {
        return Ok(());
    }
    let Some(gone) = REMOVED.iter().find(|gone| gone.name == key) else {
        return Err(format!("unknown {verb} {}", quote(key)));
    };
    if gone.old.contains(&value) {
        return Err(format!(
            "removed GODEBUG {} set to old value {} (https://go.dev/doc/godebug#go-1{})",
            quote(key),
            quote(value),
            gone.minor
        ));
    }
    Ok(())
}

/// Whether the `go` command stops over one of the `godebug` lines of
/// a `go.mod` or `go.work` file, given as the key and the value of
/// each.
pub fn stops_over<'a, I>(mut settings: I, local: &str) -> bool
where
    I: Iterator<Item = (&'a [u8], &'a [u8])>,
{
    settings.any(|(key, value)| {
        let (key, value) = (String::from_utf8_lossy(key), String::from_utf8_lossy(value));
        check("godebug", &key, &value, local).is_err()
    })
}

/// What Go's `ParseGoDebug` makes of a comment that starts with
/// `//go:debug`.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Line<'a> {
    /// The comment goes on after `//go:debug` without a space, so it
    /// is another directive.
    Other,
    /// A setting, by its key.
    Setting(&'a str),
    /// What is wrong, in Go's words.
    Wrong(String),
}

/// Go's `ParseGoDebug` for the comment `text`.
fn parse<'a>(text: &'a str, local: &str) -> Line<'a> {
    let Some(space) = text.find([' ', '\t']) else {
        return if text.trim() == "//go:debug" {
            Line::Wrong("missing key=value".into())
        } else {
            Line::Other
        };
    };
    let setting = text.get(space..).unwrap_or_default().trim();
    let Some((key, value)) = setting.split_once('=') else {
        return Line::Wrong("missing key=value".into());
    };
    match check("//go:debug setting", key, value, local) {
        Ok(()) => Line::Setting(key),
        Err(words) => Line::Wrong(words),
    }
}

/// Go's `checkDirectives`: what the build says of the `//go:debug`
/// lines `lines` of a package before it compiles anything, or `None`
/// where they are fine. A line that is wrong is named, and so is one
/// that sets what an earlier line set.
#[must_use]
pub fn check_lines(lines: &[DebugLine], local: &str) -> Option<String> {
    let mut said = String::new();
    let mut seen: Vec<(&str, &DebugLine)> = Vec::new();
    for line in lines {
        let at = &line.position;
        // Go takes another directive for a setting without a key.
        let key = match parse(&line.text, local) {
            Line::Wrong(words) => {
                writeln!(said, "{at}: invalid //go:debug: {words}").ok()?;
                continue;
            }
            Line::Setting(key) => key,
            Line::Other => "",
        };
        if let Some((_, first)) = seen.iter().find(|(set, _)| *set == key) {
            let before = &first.position;
            writeln!(said, "{at}: repeated //go:debug for {key}").ok()?;
            writeln!(said, "\t{before}: previous //go:debug").ok()?;
            continue;
        }
        seen.push((key, line));
    }
    (!said.is_empty()).then_some(said)
}

/// Go's `replacePrefix`: `text` with `new` for every `old` that starts
/// a line or follows a space or a tab at the start of a line.
#[must_use]
pub fn replace_prefix(text: &str, old: &str, new: &str) -> String {
    if !text.contains(old) {
        return text.into();
    }
    let mut out = text.to_owned();
    for before in [" ", "\n", "\n\t"] {
        out = out.replace(&format!("{before}{old}"), &format!("{before}{new}"));
    }
    if let Some(rest) = out.strip_prefix(old) {
        return format!("{new}{rest}");
    }
    out
}

/// What the build says of `package` before it compiles anything, as
/// the error of the package, or `None` where it has nothing to say:
/// Go's `checkDirectives` and the words of its `reportCmd`. The build
/// does not get that far for a package that says it is binary-only.
pub fn build_error<F: Files>(
    session: &mut Session<'_, F>,
    package: &Loading,
) -> Step<Option<String>> {
    if package.build == Build::BinaryOnly || package.debug_lines.is_empty() {
        return Ok(None);
    }
    let local = session.request.toolchain.version;
    if !is_known_to(local) {
        return Err(NeedsGo::GoDebug(package.public.import_path.clone()));
    }
    let Some(mut said) = check_lines(&package.debug_lines, local) else {
        return Ok(None);
    };
    // Go names the directory of the package, and every directory above
    // it, as seen from where it runs, where that is shorter.
    let mut dir = &*package.public.dir;
    loop {
        let short = session.short_path(dir)?;
        if short != dir {
            said = replace_prefix(&said, dir, &short);
        }
        let up = parent(dir);
        if up == dir {
            break;
        }
        dir = up;
    }
    let public = &package.public;
    let described = public.described();
    let name = described.as_deref().unwrap_or(&public.import_path);
    Ok(Some(format!("# {name}\n{said}")))
}
