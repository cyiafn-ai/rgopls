//! What the `go` command makes of the `require` and `exclude` lines of
//! the main modules once it has read them all: the lines it checks
//! against `vendor/modules.txt`, the modules required directly, and the
//! requirements an `exclude` line takes away.

use std::collections::HashSet;

use super::gomod::{Module, Root};
use super::modcache::Release;

/// Every module and version that a `require` line of `modules` names,
/// excluded or not, as the `go` command checks them against
/// `vendor/modules.txt`.
pub fn written_requires(modules: &[Module]) -> Vec<Release> {
    let roots = modules.iter().flat_map(|module| &module.roots);
    roots.map(|root| root.release.clone()).collect()
}

/// The paths that a `require` line of `modules` names without
/// `// indirect`: Go's `directRequirements`, which reads the lines of a
/// workspace whether a version is excluded or not.
pub fn direct_paths(modules: &[Module]) -> HashSet<Box<str>> {
    let roots = modules.iter().flat_map(|module| &module.roots);
    let direct = roots.filter(|root| !root.indirect);
    direct.map(|root| root.release.path.clone()).collect()
}

/// What the `go` command warns of when it builds the graph of a
/// workspace from its vendor directory: Go's `rootsFromModFile` passes
/// over each requirement of a module on a version that the module's own
/// `exclude` lines name, in the order of its lines.
pub fn ignored_excluded(modules: &[Module]) -> String {
    let mut warnings = String::new();
    for module in modules {
        let mut ignored: Vec<&Root> = module
            .roots
            .iter()
            .filter(|root| module.excludes.contains(&root.release))
            .collect();
        ignored.sort_by_key(|root| root.place);
        for root in ignored {
            warnings.push_str("go: ignoring requirement on excluded version ");
            warnings.push_str(&root.release.path);
            warnings.push(' ');
            warnings.push_str(&root.release.version);
            warnings.push('\n');
        }
    }
    warnings
}

/// Takes away the requirements that an `exclude` line of any of
/// `modules` names, and says whether there was one. The `go` command
/// passes over such a requirement in every `go.mod` file that it reads,
/// and the files of the main modules are among them.
pub fn drop_excluded(modules: &mut [Module]) -> bool {
    let excluded = modules.iter().flat_map(|module| &module.excludes);
    let excluded: Vec<Release> = excluded.cloned().collect();
    let mut is_dropped = false;
    for module in modules {
        let before = module.roots.len();
        module
            .roots
            .retain(|root| !excluded.contains(&root.release));
        is_dropped |= module.roots.len() < before;
    }
    is_dropped
}
