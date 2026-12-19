//! What gopls asks the `go` command about a folder before it makes a
//! view of it: its `FetchGoEnv`.

use gosyntax::literal::quote;
use lsptypes::TypeId;

use super::{Found, Invocation, Surroundings, look};
use crate::settings::Settings;
use crate::views::GoEnv;

/// The variables gopls asks `go env` for. gopls names them in the
/// order of a Go map, which differs from run to run.
const NAMES: [&str; 10] = [
    "GO111MODULE",
    "GOARCH",
    "GOCACHE",
    "GOFLAGS",
    "GOMODCACHE",
    "GOOS",
    "GOPATH",
    "GOPRIVATE",
    "GOROOT",
    "GOTOOLCHAIN",
];

/// What prints the release tags of the `go` command.
pub const RELEASE_TAGS: [&str; 5] = ["-e", "-f", "{{context.ReleaseTags}}", "--", "unsafe"];

/// What `go env -json` printed, `printed`, as the values of the
/// variables `names`, in that order.
///
/// It reads as Go's `json.Unmarshal` into a map of strings does: a
/// variable that is not there is empty and the last of two with one
/// name counts, which is the one entry the decoder keeps.
///
/// # Errors
///
/// Where `printed` is not a JSON object of strings, in gopls's words.
pub fn values<const N: usize>(printed: &[u8], names: [&str; N]) -> Result<[String; N], String> {
    let wrong = |why: &dyn ToString| {
        let why = why.to_string();
        format!("internal error unmarshaling JSON from 'go env': {why}")
    };
    let text = printed.trim_ascii();
    if text.is_empty() {
        return Err(wrong(&"unexpected end of JSON input"));
    }
    let kind = TypeId::named("Go.Env").ok_or_else(|| wrong(&"no type for it"))?;
    let tree = lsptypes::decode(kind, text).map_err(|failure| wrong(&failure))?;
    let value = |name: &str| {
        let mut entries = tree.root().entries();
        let found = entries.find(|(key, _)| *key == name);
        found.map_or("", |(_, value)| value.text()).to_owned()
    };
    Ok(names.map(value))
}

/// The arguments of `go env` that print the variables `names` as
/// JSON.
#[must_use]
pub fn env_args<'a>(names: &[&'a str]) -> Vec<&'a str> {
    std::iter::once("-json")
        .chain(names.iter().copied())
        .collect()
}

/// The number after `go1.` at the start of the release tag `tag`, as
/// Go's `Sscanf` reads it with `go1.%d`: a sign if there is one, and
/// the digits that follow.
fn release(tag: &[u8]) -> Option<i64> {
    let number = tag.strip_prefix(b"go1.")?;
    let signed = usize::from(matches!(number.first(), Some(b'+' | b'-')));
    let digits = number.iter().skip(signed);
    let len = signed + digits.take_while(|byte| byte.is_ascii_digit()).count();
    let number = str::from_utf8(number.get(..len)?).ok()?;
    number.parse().ok()
}

/// The version of Go whose release tags `printed` lists, as
/// `go list -f {{context.ReleaseTags}}` prints them: the number of the
/// last tag that has one. gopls's `gocommand.GoVersion`.
///
/// # Errors
///
/// When `printed` is no list of release tags, or one without a tag
/// that has a number, in the words of gopls.
pub fn version(printed: &[u8]) -> Result<i64, String> {
    // The list stands in brackets with a line end behind them.
    let inside = printed.len().checked_sub(2).filter(|&end| end >= 1);
    let Some(tags) = inside.and_then(|end| printed.get(1..end)) else {
        let printed = quote(&gounicode::lossy(printed));
        return Err(format!("bad ReleaseTags output: {printed}"));
    };
    let numbers = gounicode::fields(tags).filter_map(release);
    numbers.last().ok_or_else(|| {
        let tags: Vec<_> = gounicode::fields(tags).map(gounicode::lossy).collect();
        format!("no parseable ReleaseTags in [{}]", tags.join(" "))
    })
}

/// The driver that lists packages in place of the `go` command for a
/// folder with the settings `settings`, or nothing: the variable
/// `GOPACKAGESDRIVER` of the setting `env` or else of the server, and
/// with neither a program `gopackagesdriver` in `PATH`. `off` is none.
fn driver(host: &Surroundings, settings: &Settings) -> String {
    if let Some(set) = settings.env().get("GOPACKAGESDRIVER") {
        return if set == "off" {
            String::new()
        } else {
            set.clone()
        };
    }
    let named = host.text("GOPACKAGESDRIVER");
    if named == "off" {
        return String::new();
    }
    if !named.is_empty() {
        return named;
    }
    match look(host.variable("PATH"), "gopackagesdriver") {
        Found::There(program) => program.to_string_lossy().into_owned(),
        Found::Nowhere | Found::Relative => String::new(),
    }
}

/// The version of the `go` command that `host` finds, asked in the
/// directory `dir` with the variables `env` on top of the server's:
/// gopls's `gocommand.GoVersion`. Modules are off for the question,
/// so that a broken `go.mod` file does not stand in the way.
fn go_version(
    host: &Surroundings,
    dir: &str,
    env: &[(&str, &str)],
    cancelled: &dyn Fn() -> bool,
) -> Result<i64, String> {
    let mut env = env.to_vec();
    env.push(("GO111MODULE", "off"));
    let invocation = Invocation {
        verb: "list",
        args: &RELEASE_TAGS,
        env: &env,
        dir,
    };
    version(&host.go(&invocation, cancelled)?)
}

/// Asks the `go` command that `host` finds about the folder at the
/// path `dir`, whose settings are `settings`: gopls's `FetchGoEnv`.
///
/// It runs `go env`, `go list` for the release tags and `go version`,
/// one after the other, each with the variables of the setting `env`.
///
/// # Errors
///
/// When a command fails or prints what gopls cannot read, in the words
/// of gopls.
pub fn fetch(
    host: &Surroundings,
    dir: &str,
    settings: &Settings,
    cancelled: &dyn Fn() -> bool,
) -> Result<GoEnv, String> {
    let set = settings.env();
    let added: Vec<(&str, &str)> = set
        .iter()
        .map(|(name, value)| (&**name, &**value))
        .collect();
    let ask = |verb, args: &[&str]| {
        let invocation = Invocation {
            verb,
            args,
            env: &added,
            dir,
        };
        host.go(&invocation, cancelled)
    };
    let [
        go111module,
        goarch,
        gocache,
        goflags,
        gomodcache,
        goos,
        gopath,
        goprivate,
        goroot,
        gotoolchain,
    ] = values(&ask("env", &env_args(&NAMES))?, NAMES)?;
    let go_version = go_version(host, dir, &added, cancelled)?;
    let go_version_output = ask("version", &[])?;
    let gowork = set.get("GOWORK").cloned();
    Ok(GoEnv {
        goos,
        goarch,
        gocache,
        gomodcache,
        gopath,
        goprivate,
        goflags,
        go111module,
        gotoolchain,
        goroot,
        go_version,
        go_version_output: gounicode::lossy(&go_version_output).into_owned(),
        gowork: gowork.unwrap_or_else(|| host.text("GOWORK")),
        driver: driver(host, settings),
    })
}

#[cfg(test)]
mod tests {
    use super::{NAMES, release, values, version};

    /// A release tag and the number it gives, if it gives one.
    type Case = (&'static str, Option<i64>);

    #[test]
    fn a_release_tag_gives_its_number_as_sscanf_reads_it() {
        let cases: [Case; 12] = [
            ("go1.27", Some(27)),
            ("go1.27rc1", Some(27)),
            ("go1.+5", Some(5)),
            ("go1.-3", Some(-3)),
            ("go1.007", Some(7)),
            ("go1.", None),
            ("go1.x", None),
            ("go1.+", None),
            ("go2.1", None),
            ("xgo1.1", None),
            ("go1.99999999999999999999", None),
            ("go1.9223372036854775807", Some(i64::MAX)),
        ];
        for (tag, number) in cases {
            assert_eq!(release(tag.as_bytes()), number, "{tag}");
        }
    }

    #[test]
    fn the_last_release_tag_with_a_number_is_the_version() {
        assert_eq!(version(b"[go1.1 go1.2 go1.27]\n"), Ok(27));
        assert_eq!(version(b"[go1.1 go1.27 devel]\n"), Ok(27));
        assert_eq!(version(b"[go1.9 go1.3]\n"), Ok(3));
        // The first byte and the last two go, whatever they are.
        assert_eq!(version(b"xgo1.4yz"), Ok(4));
        assert_eq!(
            version(b"[]\n"),
            Err("no parseable ReleaseTags in []".to_owned())
        );
        assert_eq!(
            version(b"[a  b\tc]\n"),
            Err("no parseable ReleaseTags in [a b c]".to_owned())
        );
        assert_eq!(
            version(b"[]"),
            Err(r#"bad ReleaseTags output: "[]""#.to_owned())
        );
        assert_eq!(
            version(b""),
            Err(r#"bad ReleaseTags output: """#.to_owned())
        );
    }

    #[test]
    fn the_variables_of_go_env_are_read_as_go_reads_a_map() {
        let read = values(
            b"{\n\t\"GOOS\": \"plan9\",\n\t\"GOOS\": \"linux\",\n\t\"GOROOT\": null\n}\n",
            NAMES,
        );
        let read = read.unwrap();
        // The order is that of the names asked for.
        assert_eq!(read[5], "linux");
        assert_eq!(read.iter().filter(|value| value.is_empty()).count(), 9);
        assert!(
            values(b"null\n", NAMES)
                .unwrap()
                .iter()
                .all(String::is_empty)
        );
        let wrong = |printed: &[u8]| values(printed, NAMES).unwrap_err();
        let prefix = "internal error unmarshaling JSON from 'go env': ";
        assert_eq!(
            wrong(b" \n"),
            format!("{prefix}unexpected end of JSON input")
        );
        assert_eq!(
            wrong(b"not json\n"),
            format!("{prefix}invalid character 'o' in literal null (expecting 'u')")
        );
        assert_eq!(
            wrong(b"{\"GOOS\":5}"),
            format!(
                "{prefix}json: cannot unmarshal number into Go struct field .GOOS of type string"
            )
        );
    }
}
