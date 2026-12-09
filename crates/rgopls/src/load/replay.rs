//! The loads that the recorder gave to go/packages, given to `list`:
//! each against the shell script of its record in place of the `go`
//! command.

use std::fs;
use std::time::SystemTime;

use gosyntax::literal::quote;

use super::{Loaded, Module, Request, Unsaved, list};
use crate::gocommand::Surroundings;

/// `words` as Go strings with spaces between.
fn quotes<'a>(words: impl IntoIterator<Item = &'a str>) -> String {
    let quoted: Vec<String> = words.into_iter().map(quote).collect();
    quoted.join(" ")
}

/// A module as the recorder writes one.
fn module(module: Option<&Module>) -> String {
    let Some(m) = module else {
        return "-".to_owned();
    };
    let fields = [&m.path, &m.version, &m.dir, &m.go_mod, &m.go_version];
    let inner = self::module(m.replace.as_deref());
    format!("{{{} {inner}}}", quotes(fields.map(String::as_str)))
}

/// What a load gave, as the recorder writes it: the packages that
/// were asked for, and each package that can be reached from them, in
/// the order they are met.
fn text(loaded: &Loaded) -> String {
    let id = |at: usize| loaded.packages[at].id.as_str();
    let mut lines = vec![format!(
        "R {}",
        quotes(loaded.roots.iter().map(|&at| id(at)))
    )];
    let mut seen = vec![false; loaded.packages.len()];
    let mut queue: Vec<usize> = loaded.roots.clone();
    let mut next = 0;
    while let Some(&at) = queue.get(next) {
        next += 1;
        if std::mem::replace(&mut seen[at], true) {
            continue;
        }
        let p = &loaded.packages[at];
        let names = [&p.id, &p.name, &p.pkg_path, &p.dir, &p.for_test];
        let lists = [
            &p.go_files,
            &p.compiled_go_files,
            &p.other_files,
            &p.embed_files,
            &p.ignored_files,
        ]
        .map(|files| format!(" [{}]", quotes(files.iter().map(String::as_str))));
        let errors: Vec<String> = p
            .errors
            .iter()
            .map(|error| format!("1 {};", quotes([&*error.pos, &*error.msg])))
            .collect();
        let deps = p.deps_errors.iter().map(|error| {
            let stack = quotes(error.import_stack.iter().map(String::as_str));
            format!("{} [{stack}];", quotes([&*error.pos, &*error.err]))
        });
        let deps: Vec<String> = deps.collect();
        let imports: Vec<String> = loaded.imports[at]
            .iter()
            .map(|import| format!("{};", quotes([import.path.as_str(), id(import.to)])))
            .collect();
        queue.extend(loaded.imports[at].iter().map(|import| import.to));
        lines.push(format!(
            "P {} sizes=true{} errors[{}] deps[{}] {} imports[{}]",
            quotes(names.map(String::as_str)),
            lists.concat(),
            errors.concat(),
            deps.concat(),
            module(p.module.as_ref()),
            imports.concat(),
        ));
    }
    lines.join("\n")
}

/// The words of a line of a record, which have unit separators
/// between them.
fn words(line: &str) -> Vec<&str> {
    if line.is_empty() {
        Vec::new()
    } else {
        line.split('\x1f').collect()
    }
}

/// What `list` makes of the load in `input`: the query, the files
/// that exist, the files with an unsaved text and the build flags,
/// each on a line, and then the script that is the `go` command. The answer is the
/// packages or `E` and the error, and then what the script noted of
/// each start.
fn answer(input: &[u8]) -> String {
    let input = String::from_utf8_lossy(input);
    let mut parts = input.splitn(5, '\n');
    let mut part = || parts.next().unwrap_or_default();
    let (query, files, unsaved) = (part(), part(), part());
    let (flags, script) = (part(), part());
    let flags: Vec<String> = words(flags).into_iter().map(str::to_owned).collect();
    let home = recorded::scratch("listed").unwrap();
    let (bin, ws) = (home.join("bin"), home.join("ws"));
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&ws).unwrap();
    for file in words(files) {
        let path = ws.join(file);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "").unwrap();
    }
    recorded::program(&bin.join("go"), script).unwrap();
    let dir = ws.to_string_lossy().into_owned();
    let here = |text: &str| text.replace("$WS", &dir);
    let host = Surroundings::new([
        ("PATH".into(), bin.into_os_string()),
        ("HOME".into(), home.clone().into_os_string()),
    ]);
    let query: Vec<String> = words(query).into_iter().map(here).collect();
    let unsaved: Vec<String> = words(unsaved).into_iter().map(here).collect();
    let unsaved: Vec<Unsaved<'_>> = unsaved
        .iter()
        .map(|path| (path.as_str(), b"package unsaved\n".as_slice()))
        .collect();
    let request = Request {
        host: &host,
        dir: &dir,
        env: &[],
        build_flags: &flags,
        query: &query,
        unsaved: &unsaved,
        tell: None,
        now: SystemTime::now,
    };
    let out = match list(&request) {
        Ok(loaded) => text(&loaded),
        Err(error) => format!("E {error}"),
    };
    let log = fs::read_to_string(home.join("golog")).unwrap_or_default();
    // A directory that stays behind fails no test.
    let _removed = fs::remove_dir_all(home);
    format!("{out}\nL\n{log}").replace(&dir, "$WS")
}

#[test]
fn the_seed_loads_come_out_as_from_go_packages() {
    let recorded = include_bytes!("listed.tsv");
    assert_eq!(recorded::compare_among(recorded, answer), Ok(206));
}

/// The loads of a file that `record.sh listed` wrote, named by the
/// variable `RGOPLS_LISTED`.
#[test]
fn listed_agree() {
    let compared = recorded::compare_file_among("RGOPLS_LISTED", answer);
    if let Some(count) = compared.unwrap() {
        assert!(count > 1_000, "{count} records");
    }
}
