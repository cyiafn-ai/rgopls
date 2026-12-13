//! The packages of a record: the one that is checked and the ones it
//! can import, checked into one store, and the answer for the first.

use gosyntax::parser::{Mode, Parsed, parse_file};
use gotypes::{PkgId, Store};

use super::made::{instances, unders, written};
use super::render::{Writer, letter};
use super::ring::names_ring;
use super::sets::type_sets;
use crate::source::Files;
use crate::{Checked, Config, Importer, Source, Unchecked, check};

/// The files of one package of a record, and the path that imports
/// it.
pub(super) struct Group {
    /// The import path.
    pub path: String,
    /// The texts of the files.
    pub texts: Vec<Vec<u8>>,
}

/// The packages that the words of a record are: the word of each
/// file of the package that is checked, at the path `p`, and after a
/// word of a colon and a path the files of a package at that path,
/// which the packages before it can import.
pub(super) fn groups<'a>(words: impl Iterator<Item = &'a str>) -> Option<Vec<Group>> {
    let mut groups = vec![Group {
        path: "p".to_owned(),
        texts: Vec::new(),
    }];
    for word in words {
        if let Some(path) = word.strip_prefix(':') {
            let path = String::from_utf8(recorded::unescape(path)?).ok()?;
            let texts = Vec::new();
            groups.push(Group { path, texts });
        } else {
            groups.last_mut()?.texts.push(recorded::unescape(word)?);
        }
    }
    Some(groups)
}

/// The files of a package after the parser, named as the recorder
/// names them.
struct Parsing {
    /// The names: `a.go`, `b.go` and so on, after the number of a
    /// package that is imported.
    names: Vec<String>,
    /// What the parser made of each text.
    parsed: Vec<Parsed>,
}

impl Parsing {
    /// Parses the texts of the package `at` of a record as gopls
    /// parses a file.
    fn of(at: usize, group: &Group) -> Self {
        let mode = Mode::ALL_ERRORS | Mode::PARSE_COMMENTS;
        let number = if at == 0 {
            String::new()
        } else {
            at.to_string()
        };
        let names = 0..group.texts.len();
        Self {
            names: names
                .map(|file| format!("{number}{}.go", letter(file)))
                .collect(),
            parsed: group
                .texts
                .iter()
                .map(|text| parse_file(text, mode))
                .collect(),
        }
    }

    /// The files of `group`, which were parsed, as the checker takes
    /// them.
    fn sources<'a>(&'a self, group: &'a Group) -> Vec<Source<'a>> {
        let files = group.texts.iter().zip(&self.parsed).zip(&self.names);
        files
            .map(|((src, parsed), name)| Source { name, src, parsed })
            .collect()
    }
}

/// The packages of a record that are checked, by their paths: the
/// importer of the recorder.
#[derive(Debug, Default)]
struct Loaded {
    /// The paths and their packages.
    packages: Vec<(String, PkgId)>,
}

impl Importer for Loaded {
    fn import(&self, store: &mut Store, path: &str, dir: &str) -> Result<PkgId, String> {
        if path == "unsafe" {
            return Ok(store.universe.unsafe_pkg);
        }
        let found = self.packages.iter().find(|(at, _)| at == path);
        found.map_or_else(
            || Err(format!("no package {path} in {dir}")),
            |&(_, pkg)| Ok(pkg),
        )
    }
}

/// What a check of one package of a record gave: whether Go does not
/// answer it, and what was found.
type Outcome = Result<(bool, Checked), Unchecked>;

/// What was found in the package of a record that was checked last,
/// after the outcomes `outcomes` of all its packages in the order they
/// were checked, or the word of the record: `unbuilt`, which the
/// recorder looks for in every package before it asks Go about any,
/// or else the word of the first package that has one.
fn settled(outcomes: Vec<Outcome>) -> Result<Checked, String> {
    let unbuilt = |outcome: &Outcome| matches!(outcome, Err(Unchecked::Syntax | Unchecked::Full));
    if outcomes.iter().any(unbuilt) {
        return Err("unbuilt".to_owned());
    }
    let mut last = None;
    for outcome in outcomes {
        let Ok((stuck, checked)) = outcome else {
            return Err("overflow".to_owned());
        };
        if stuck {
            return Err("panic".to_owned());
        }
        last = Some(checked);
    }
    last.ok_or_else(|| "no package".to_owned())
}

/// The parts of the answer for the first package of `groups` at the
/// Go version `version`, with function bodies left out if `bodiless`,
/// which can import the packages after it, or
/// `unbuilt`, or `endless` for a package that the recorder does not
/// show Go, or `overflow` for one that is declined for its depth,
/// where Go's stack overflows, or `panic` where Go panics: what the
/// recorder calls a record `check`. The packages are checked from
/// the last to the first, and the word is the one of the first that
/// has one, but `unbuilt`, which any package gives the record.
pub(super) fn answer(
    (version, bodiless): (&str, bool),
    groups: &[Group],
) -> Result<[String; 9], String> {
    let parsed = groups.iter().enumerate();
    let parsed: Vec<Parsing> = parsed.map(|(at, group)| Parsing::of(at, group)).collect();
    let sources = parsed.iter().zip(groups);
    let sources: Vec<Vec<Source<'_>>> = sources
        .map(|(parsed, group)| parsed.sources(group))
        .collect();
    let mut store = Store::new();
    let mut loaded = Loaded::default();
    let mut rows = Vec::new();
    let mut outcomes = Vec::new();
    for (group, sources) in groups.iter().zip(&sources).rev() {
        let conf = Config {
            go_version: version,
            importer: Some(&loaded),
            ignore_func_bodies: bodiless,
            ..Config::default()
        };
        rows.push(Files::new(sources, store.next_pos));
        let checked = check(&mut store, &conf, &group.path, sources);
        if let Ok(checked) = &checked {
            loaded.packages.push((group.path.clone(), checked.pkg));
        }
        outcomes.push(checked.map(|checked| (store.types.stuck(), checked)));
    }
    if sources.iter().any(|sources| names_ring(sources)) {
        return Err("endless".to_owned());
    }
    let checked = settled(outcomes)?;
    rows.reverse();
    let sources = sources.first().ok_or_else(|| "no package".to_owned())?;
    let made = written(&Writer {
        store: &store,
        sources,
        rows: &rows,
        checked: &checked,
    });
    // The type under an instance is found when it is asked for.
    let unders = unders(&mut store, &made);
    let writer = Writer {
        store: &store,
        sources,
        rows: &rows,
        checked: &checked,
    };
    let scopes = writer.scopes().unwrap_or_default();
    Ok([
        writer.errors(),
        writer.types(),
        writer.idents(false),
        writer.idents(true),
        scopes,
        writer.implicits(),
        type_sets(&writer),
        writer.selections(),
        instances(&writer, &made, &unders),
    ])
}
