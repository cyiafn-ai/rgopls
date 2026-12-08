//! The modules a view works on: gopls's `goWorkModules` and
//! `goModModules`.

use std::collections::BTreeSet;

use gomodfile::{File, WorkFile, is_directory_path};

use super::{Source, path};

/// The URIs of the `go.mod` files in the directories `named`, each a
/// path as a `use` or a `replace` directive has it, from the directory
/// `dir` if it does not start at the root: gopls's `localModFiles`.
fn local<'a, I>(dir: &str, named: I) -> BTreeSet<String>
where
    I: Iterator<Item = &'a [u8]>,
{
    named
        .map(|name| {
            let name = String::from_utf8_lossy(name);
            let module = if gopath::is_abs(&name) {
                name.into_owned()
            } else {
                gopath::join(dir, &name)
            };
            protocol::uri_from_path(&gopath::join(&module, "go.mod"))
        })
        .collect()
}

/// The `go.mod` files of the modules that the `go.work` file `gowork`
/// uses.
///
/// # Errors
///
/// Go's error for a file that cannot be read, or what is wrong with it
/// after `parsing go.work: `.
pub(super) fn of_work<S: Source>(source: &S, gowork: &str) -> Result<BTreeSet<String>, String> {
    let content = source.read(gowork)?;
    let name = path(gowork);
    let work =
        WorkFile::parse(&name, &content).map_err(|wrong| format!("parsing go.work: {wrong}"))?;
    let dir = protocol::dir_path(gowork).unwrap_or_default();
    let used = work.uses.iter().map(|used| work.syntax.text(used.value));
    Ok(local(&dir, used))
}

/// The `go.mod` file `gomod` and those of the modules it replaces with
/// a directory, or nothing when it cannot be read or parsed.
pub(super) fn of_mod<S: Source>(source: &S, gomod: &str) -> Option<BTreeSet<String>> {
    let content = source.read(gomod).ok()?;
    let file = File::parse(&path(gomod), &content).ok()?;
    let dir = protocol::dir_path(gomod).unwrap_or_default();
    let replaced = file
        .replaces
        .iter()
        .map(|replace| file.syntax.text(replace.new.path));
    let mut modules = local(&dir, replaced.filter(|new| is_directory_path(new)));
    modules.insert(gomod.to_owned());
    Some(modules)
}
