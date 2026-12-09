//! The graphs that the recorder had gopls build, built here: each
//! from the loads of its record, against the shell scripts that
//! stand in for the `go` command.

use std::collections::BTreeSet;
use std::sync::Arc;

use gosyntax::literal::quote;
use protocol::uri_from_path;

use super::{Bounds, Graph, Id, Package, Scope, Uri, build, workspace_packages};
use crate::filters::Folder;
use crate::load::{Stage, module, problems, quotes, words, wrong};
use crate::views::Memory;

/// A list of names as the recorder writes it.
fn list<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    format!("[{}]", quotes(names))
}

/// The IDs of `packages` as the recorder writes them.
fn ids<'a>(packages: impl Iterator<Item = &'a Arc<Package>>) -> String {
    list(packages.map(|package| package.id.as_str()))
}

/// A package of a graph on a line, as the recorder writes it.
fn line(package: &Package) -> String {
    let names = [
        package.id.as_str(),
        package.pkg_path.as_str(),
        &package.name,
        package.for_test.as_str(),
        &package.load_dir,
    ];
    let files = [
        &package.go_files,
        &package.compiled_go_files,
        &package.ignored_files,
        &package.other_files,
        &package.asm_files,
    ]
    .map(|uris| format!(" {}", list(uris.iter().map(Uri::as_str))));
    let by_import = package.deps_by_imp_path.iter().map(|import| {
        let id = import.to.as_ref().map_or("", Id::as_str);
        format!("{};", quotes([import.path.as_str(), id]))
    });
    let by_import: Vec<String> = by_import.collect();
    let by_path = package.deps_by_pkg_path.iter();
    let by_path: Vec<String> = by_path
        .map(|(path, id)| format!("{};", quotes([path.as_str(), id.as_str()])))
        .collect();
    format!(
        "P {} standalone={} sizes=true{} {} {} imp[{}] pkg[{}]",
        quotes(names),
        package.standalone,
        files.concat(),
        wrong(&package.errors, &package.deps_errors),
        module(package.module.as_deref()),
        by_import.concat(),
        by_path.concat(),
    )
}

/// The URI of the directory the tests run in, which a file without
/// a directory is in.
fn here() -> String {
    let here = std::env::current_dir().unwrap_or_default();
    format!("file://{}", here.display())
}

/// A graph as the recorder writes it: a line `P` for each package, a
/// line `I` for each ID that packages import, with those packages, a
/// line `W` for each package path and a line `F` for each file, with
/// their packages. The recorder runs in `home`, the directory above
/// that of the loads, and has the files in the order of their names
/// there.
fn text(graph: &Graph, home: &str) -> String {
    let mut lines = vec!["G".to_owned()];
    lines.extend(
        graph
            .packages()
            .iter()
            .map(|package| line(package.as_ref())),
    );
    let (mut imported, mut paths, mut files) = (Vec::new(), Vec::new(), Vec::new());
    for package in graph.packages() {
        imported.extend(package.deps_by_pkg_path.iter().map(|(_, id)| id.as_str()));
        paths.push(package.pkg_path.as_str());
        let uris = [
            &package.go_files,
            &package.compiled_go_files,
            &package.asm_files,
        ];
        files.extend(uris.into_iter().flatten().map(Uri::as_str));
    }
    let here = here();
    files.sort_by_cached_key(|uri| {
        let below = uri.strip_prefix(&here);
        below.map_or_else(|| (*uri).to_owned(), |rest| format!("file://{home}{rest}"))
    });
    for names in [&mut imported, &mut paths] {
        names.sort_unstable();
    }
    for names in [&mut imported, &mut paths, &mut files] {
        names.dedup();
    }
    for id in imported {
        lines.push(format!("I {} {}", quote(id), ids(graph.imported_by(id))));
    }
    for path in paths {
        lines.push(format!(
            "W {} {}",
            quote(path),
            ids(graph.for_package_path(path))
        ));
    }
    for uri in files {
        lines.push(format!("F {} {}", quote(uri), ids(graph.for_file(uri))));
    }
    lines.join("\n")
}

/// What the choice of the workspace packages reads of the view of a
/// record, besides its folder.
struct Reach {
    /// Whether the view finds its packages by modules, and whether
    /// its workspace grows to the whole module.
    by_modules: bool,
    expand: bool,
    /// The URIs of the `go.mod` files of its modules.
    mod_files: BTreeSet<String>,
    /// The files that exist, and those an editor has open.
    files: Memory,
}

/// The parts of `text`, which a group separator stands between,
/// without the empty ones.
fn split(text: &str) -> Vec<String> {
    let parts = text.split('\x1d').filter(|part| !part.is_empty());
    parts.map(str::to_owned).collect()
}

impl Reach {
    /// The reach in the next five of `fields`, for loads in the
    /// directory of `stage`.
    fn read<'a>(fields: &mut impl Iterator<Item = &'a str>, stage: &Stage) -> Self {
        let mut field = || fields.next().unwrap_or_default();
        let (kind, narrow) = (field(), field() == "1");
        // A file without a directory is in the one the tests run in.
        let here = std::env::current_dir().unwrap_or_default();
        let here = here.to_string_lossy();
        let paths = |text: &str| -> Vec<String> {
            let placed = split(text).into_iter();
            placed
                .map(|path| stage.here(&path).replace("$CWD", &here))
                .collect()
        };
        // The list of the modules can hold a file without a name.
        let listed = field();
        let unnamed = listed.split('\x1d').skip(1).any(str::is_empty);
        let modules = paths(listed).into_iter();
        let modules = modules.chain(unnamed.then(String::new));
        let on_disk = paths(field()).into_iter();
        let open = paths(field()).into_iter();
        let files = Memory {
            files: on_disk.map(|path| (path, Vec::new())).collect(),
            open: open
                .map(|path| (uri_from_path(&path), (None, Vec::new())))
                .collect(),
        };
        Self {
            by_modules: matches!(kind, "GoMod" | "GoWork"),
            expand: !narrow,
            mod_files: modules.map(|path| uri_from_path(&path)).collect(),
            files,
        }
    }
}

/// What the view of a graph in a record is like: the first line of
/// the record.
struct Head {
    standalone: bool,
    filter: Folder,
    modules: Vec<(String, String)>,
    /// Which packages go after the first load: those at every place
    /// that leaves the second number when divided by the first.
    drop: (usize, usize),
    /// Whether the packages of the second load take the places of
    /// those the graph has.
    replace: bool,
    reach: Reach,
}

impl Head {
    /// The head on `line`, for loads in the directory of `stage`.
    fn read(line: &str, stage: &Stage) -> Self {
        let mut fields = line.split('\x1f');
        let mut field = || fields.next().unwrap_or_default();
        let (standalone, dir, cache) = (field() == "1", stage.here(field()), stage.here(field()));
        let (rules, modules) = (split(field()), split(field()));
        let modules = modules.iter().filter_map(|pair| pair.rsplit_once('='));
        let modules = modules.map(|(query, module)| (stage.here(query), module.to_owned()));
        let number = |text: &str| text.parse().unwrap_or(0);
        let queries = modules.collect();
        let (drop, replace) = ((number(field()), number(field())), field() == "1");
        Self {
            standalone,
            filter: Folder::new(&gopath::clean(&dir), &cache, &rules),
            modules: queries,
            drop,
            replace,
            reach: Reach::read(&mut fields, stage),
        }
    }

    /// The workspace packages of `graph` in the view, on a line as
    /// the recorder writes them.
    fn chosen(&self, graph: &Graph) -> String {
        let open: Vec<&str> = self.reach.files.open.keys().map(String::as_str).collect();
        let bounds = Bounds {
            source: &self.reach.files,
            open: &open,
            filter: &self.filter,
            by_modules: self.reach.by_modules,
            expand: self.reach.expand,
            modules: &self.reach.mod_files,
        };
        let chosen = workspace_packages(graph, &bounds).into_iter();
        let chosen: Vec<String> = chosen
            .map(|(id, path)| format!(" {};", quotes([id.as_str(), path.as_str()])))
            .collect();
        format!("\nS{}", chosen.concat())
    }

    /// Loads `input` as gopls does and adds to `graph` what it does
    /// not have, or all of it for a load that is `second` and
    /// replaces. Says what the load came to, as the recorder does.
    fn step(&self, stage: &Stage, input: &str, second: bool, graph: &mut Graph) -> String {
        let loaded = match stage.load(input) {
            Ok(loaded) => loaded,
            Err(error) => return format!("L {error}"),
        };
        let scope = Scope {
            dir: stage.dir(),
            standalone: self.standalone && !second,
            modules: &self.modules,
            filter: &self.filter,
        };
        let built = build(&loaded, &scope);
        let said = format!(
            "B {}\n",
            quote(built.builtin.as_deref().unwrap_or_default())
        );
        let found = match built.outcome {
            Ok(found) => found,
            Err(error) => return format!("{said}E {error}"),
        };
        let mut new = found.packages;
        assert!(new.is_sorted_by(|a, b| a.id < b.id), "the order of the IDs");
        if !(second && self.replace) {
            new.retain(|package| graph.package(package.id.as_str()).is_none());
        }
        if !new.is_empty() {
            *graph = graph.with(new);
        }
        let Some(errors) = found.module_errors else {
            return format!("{said}ok");
        };
        let modules = errors.by_module.iter();
        let modules: Vec<String> = modules
            .map(|module| format!(" {}[{}]", quote(&module.path), problems(&module.errors)))
            .collect();
        format!("{said}M {}{}", quote(&errors.text()), modules.concat())
    }
}

/// The graph of the record `input` after each of its steps: a line
/// of what the view is like, the first load, and after a line of a
/// record separator the second load, which is none without a query.
fn answer(input: &[u8]) -> String {
    let input = String::from_utf8_lossy(input);
    let (head, loads) = input.split_once('\n').unwrap_or_default();
    let (first, second) = loads.split_once("\n\x1e\n").unwrap_or_default();
    let stage = Stage::new();
    let home = stage.home();
    let head = Head::read(head, &stage);
    let text = |graph: &Graph| [text(graph, &home), head.chosen(graph)].concat();
    let mut graph = Graph::default();
    let said = head.step(&stage, first, false, &mut graph);
    let mut out = format!("{said}\n{}", text(&graph));
    if head.drop.0 > 0 {
        let ids: Vec<_> = graph
            .packages()
            .iter()
            .map(|package| package.id.clone())
            .collect();
        let gone: Vec<_> = ids
            .iter()
            .enumerate()
            .filter(|(at, _)| at % head.drop.0 == head.drop.1)
            .collect();
        graph = graph.without(|id| gone.iter().any(|(_, gone)| *gone == id));
        out = format!("{out}\nD\n{}", text(&graph));
    }
    if !words(second.lines().next().unwrap_or_default()).is_empty() {
        let said = head.step(&stage, second, true, &mut graph);
        out = format!("{out}\n{said}\n{}", text(&graph));
    }
    // A file without a directory is one of the directory the tests
    // run in.
    let out = out.replace(stage.dir(), "$WS");
    out.replace(&here(), "file://$CWD")
}

#[test]
fn the_seed_graphs_come_out_as_from_gopls() {
    let recorded = include_bytes!("graphs.tsv");
    assert_eq!(recorded::compare_among(recorded, answer), Ok(130));
}

/// The graphs of a file that `record.sh graphs` wrote, named by the
/// variable `RGOPLS_GRAPHS`.
#[test]
fn graphs_agree() {
    let compared = recorded::compare_file_among("RGOPLS_GRAPHS", answer);
    if let Some(count) = compared.unwrap() {
        assert!(count > 1_000, "{count} records");
    }
}
