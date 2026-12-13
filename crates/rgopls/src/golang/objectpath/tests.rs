//! The paths of objects against those of x/tools.

use gocheck::{Config, Importer, Source, check};
use gosyntax::ast::{Expr, Node};
use gotypes::{PkgId, Store};
use recorded::{compare_file_partial, compare_partial};

use super::super::File;
use super::super::find::inspect;
use super::super::objects::object_of;
use super::super::tests::question;
use super::of;

/// The paths Go gives the objects of every identifier of six seed
/// files, of the seeds of the highlights, folding ranges and
/// enclosing paths, and of 200 short files of gopls's source after
/// random edits.
const OBJECTPATH: &[u8] = include_bytes!("objectpath.tsv");

/// The importer of the recorder: the package `q` that a record
/// brings along, package `unsafe`, and no other.
#[derive(Debug)]
struct Brought(Option<PkgId>);

impl Importer for Brought {
    fn import(&self, store: &mut Store, path: &str, _: &str) -> Result<PkgId, String> {
        let known = [("unsafe", Some(store.universe.unsafe_pkg)), ("q", self.0)];
        let found = known.iter().find(|(name, _)| *name == path);
        found
            .and_then(|(_, pkg)| *pkg)
            .ok_or_else(|| "no such package".to_owned())
    }
}

/// The words of a record: for each identifier of the file its name
/// and the path of its object. `None` for a text the checker
/// declines and for a path that is not built.
fn paths(input: &[u8]) -> Option<String> {
    let (len, texts) = question(input);
    let (dep, src) = texts.split_at(len.parse().unwrap());
    let mut store = Store::new();
    let checked = |store: &mut Store, brought, path: &str, file: &File<'_>| {
        let brought = Brought(brought);
        let conf = Config {
            go_version: "go1.27",
            importer: Some(&brought),
            ..Config::default()
        };
        let source = Source {
            name: "h.go",
            src: file.src(),
            parsed: file.parsed(),
        };
        check(store, &conf, path, &[source]).ok()
    };
    let brought = if dep.is_empty() {
        None
    } else {
        Some(checked(&mut store, None, "q", &File::parse(dep))?.pkg)
    };
    let file = File::parse(src);
    let found = checked(&mut store, brought, "p", &file)?;
    let (tree, info) = (file.tree(), found.files.first()?);
    let mut words = Vec::new();
    let mut unbuilt = false;
    inspect(tree, Node::File, |node| {
        if let Node::Expr(x) = node
            && let Expr::Ident(id) = x.kind()
        {
            let name = String::from_utf8_lossy(tree.get(id).name(file.src()));
            let path = match object_of(info, id).map(|obj| of(&store, obj)) {
                None => "?".to_owned(),
                Some(Ok(None)) => "-".to_owned(),
                Some(Ok(Some(path))) => path,
                Some(Err(_)) => {
                    unbuilt = true;
                    String::new()
                }
            };
            words.push(format!("{name}={path}"));
        }
        true
    });
    (!unbuilt).then(|| words.join(" "))
}

/// The checker declines the seeds with type parameters: fewer as it
/// grows, never more.
#[test]
fn the_seeds_have_the_paths_of_go() {
    let compared = compare_partial(OBJECTPATH, paths).unwrap();
    assert_eq!(compared.records, 315);
    assert!(compared.unanswered <= 14, "{compared:?}");
}

#[test]
fn objectpath_agrees() {
    compare_file_partial("RGOPLS_OBJECTPATH", paths, 30_000, 10).unwrap();
}
