//! The vendor directory beside `go.mod` or `go.work`: Go's
//! `setDefaultBuildMod`, `readVendorList` of `vendor/modules.txt`, and
//! `checkVendorConsistency` with the check of `initVendor`. Where the
//! go line of a main module that is alone says 1.14 or later, the `go`
//! command builds from the directory, takes no module from the module
//! cache and reads no `go.sum` file.

use std::cmp::Ordering;
use std::collections::HashMap;

use gopath::join;

use super::files::Files;
use super::gomod::{FIRST_PRUNED_GO, Module};
use super::modcache::Release;
use super::modpath::check_import_path;
use super::needs::{NeedsGo, Step};
use super::replace::{Line, Replacements, Target};
use super::tree::Tree;
use gover::{compare, mod_compare};

/// The first Go whose modules are built from their vendor directory.
const FIRST_VENDOR_GO: &str = "1.14";

/// What the vendor directory of the main modules is to the `go`
/// command.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Vendor {
    /// There is none.
    #[default]
    Absent,
    /// It does not build from it, for the reason in Go's words.
    Unused(Box<str>),
    /// It builds from it: `-mod=vendor`.
    Used(Box<Vendored>),
}

impl Vendor {
    /// Go's `BuildModReason` with the build mode it explains, for the
    /// error of an import that no module has.
    pub fn reason(&self) -> Option<(&'static str, &str)> {
        match self {
            Self::Absent => None,
            Self::Unused(reason) => Some(("readonly", reason)),
            Self::Used(vendored) if vendored.for_workspace => Some(("vendor", USED_IN_WORKSPACE)),
            Self::Used(_) => Some(("vendor", USED)),
        }
    }

    /// What `vendor/modules.txt` says, where the `go` command builds
    /// from the directory.
    pub const fn used(&self) -> Option<&Vendored> {
        match self {
            Self::Used(vendored) => Some(vendored),
            Self::Absent | Self::Unused(_) => None,
        }
    }

    /// The directory once Go's check of it against the main modules
    /// `mains` has passed, see [`Vendored::settle`].
    pub fn settled(
        mut self,
        mains: &[Module],
        requires: &[Release],
        replacements: &Replacements,
    ) -> Step<Self> {
        if let Self::Used(vendored) = &mut self {
            vendored.settle(mains, requires, replacements)?;
        }
        Ok(self)
    }
}

/// Go's reason for building from the vendor directory of a module.
const USED: &str = "Go version in go.mod is at least 1.14 and vendor directory exists.";

/// Go's reason for building from the vendor directory of a workspace.
const USED_IN_WORKSPACE: &str =
    "Go version in go.work is at least 1.14 and vendor directory exists.";

/// Whether the first line of `modules.txt`, whose bytes are `data`,
/// marks the file as one for a workspace: Go's
/// `modulesTextIsForWorkspace`, which reads 512 bytes.
fn is_for_workspace(data: &[u8]) -> bool {
    let start = data.get(..512).unwrap_or(data);
    let text = String::from_utf8_lossy(start);
    let line = text.split('\n').next().unwrap_or_default();
    line.strip_prefix("## ").is_some_and(|annotations| {
        annotations
            .split(';')
            .any(|entry| entry.trim() == "workspace")
    })
}

/// What the vendor directory in `root` is to the `go` command, where
/// `root` holds the `go.mod` file of a main module that is alone, or
/// without `alone` the `go.work` file, whose go line says `written`:
/// Go's `setDefaultBuildMod`. `local` is the version of the toolchain.
/// Building from the directory of a module older than Go 1.17 is left
/// to the `go` command.
pub fn find<F: Files>(
    tree: &mut Tree<'_, F>,
    root: &str,
    written: Option<&str>,
    alone: bool,
    local: &str,
) -> Step<Vendor> {
    let vendor = join(root, "vendor");
    if !tree.is_dir(&vendor)? {
        return Ok(Vendor::Absent);
    }
    let source = if alone { "go.mod" } else { "go.work" };
    let unused = |reason: String| Ok(Vendor::Unused(reason.into()));
    match written {
        None => {
            return unused(format!(
                "Go version in {source} is unspecified, so vendor directory was not used."
            ));
        }
        Some(version) if compare(version, FIRST_VENDOR_GO) == Ordering::Less => {
            return unused(format!(
                "Go version in {source} is {version}, so vendor directory was not used."
            ));
        }
        Some(_) => {}
    }
    let list = join(&vendor, "modules.txt");
    let data = if tree.is_file(&list)? {
        tree.read(&list)?
    } else {
        Vec::new()
    };
    let version = written.unwrap_or_default();
    match (alone, is_for_workspace(&data)) {
        (true, true) => {
            unused("Outside workspace mode, but vendor directory is for a workspace.".into())
        }
        (false, false) => {
            unused("In workspace mode, but vendor directory is not for a workspace".into())
        }
        (true, false) if compare(version, FIRST_PRUNED_GO) == Ordering::Less => {
            Err(NeedsGo::Vendor)
        }
        (true, false) => Ok(Vendor::Used(Box::new(Vendored::read(
            &data, version, local,
        )?))),
        // The `go` command stops over the file of a workspace in its
        // words for a workspace.
        (false, true) => {
            let mut vendored = Vendored::read(&data, version, local).or(Err(NeedsGo::WorkStops))?;
            vendored.for_workspace = true;
            Ok(Vendor::Used(Box::new(vendored)))
        }
    }
}

/// The first Go whose `go` command takes a package of the vendor
/// directory only where `vendor/modules.txt` lists it: Go's
/// `ExplicitModulesTxtImportVersion`.
const FIRST_LISTED_GO: &str = "1.23";

/// What `vendor/modules.txt` says of one module.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Meta {
    /// Whether a `## explicit` line marks it: the `go.mod` file of the
    /// main module requires it.
    explicit: bool,
    /// What a `=>` puts in its place, a directory with no version.
    replacement: Option<Release>,
    /// The Go version of a `## go` line.
    go_version: Option<Box<str>>,
}

/// What `vendor/modules.txt` says.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Vendored {
    /// The modules with a package listed, each at the first version
    /// that has one and again at each higher one: Go's `vendorList`.
    modules: Vec<Release>,
    /// The module of each package listed: Go's `vendorPkgModule`.
    packages: HashMap<Box<str>, Release>,
    /// What the file says of each module, one with no version for a
    /// line that replaces every version.
    meta: HashMap<Release, Meta>,
    /// The modules with a `=>`, in the order of the file.
    replaced: Vec<Release>,
    /// Whether the main module is for a Go that takes a package of the
    /// directory only where the file lists it.
    listed_only: bool,
    /// Whether the directory is that of a workspace.
    for_workspace: bool,
    /// The version of each module that the build selects, once
    /// [`Self::settle`] has checked the file: the highest that a main
    /// module requires or the file has a package of.
    selected: HashMap<Box<str>, Box<str>>,
}

/// Whether `version` is a semantic version, as Go's `semver.IsValid`.
fn is_version(version: &str) -> bool {
    gosemver::is_valid(version)
}

/// Notes `release` in `selected` where it is higher than the version
/// noted for its path, unless a main module of `mains` has the path:
/// the build always takes that one.
fn note_higher(selected: &mut HashMap<Box<str>, Box<str>>, release: &Release, mains: &[Module]) {
    if mains.iter().any(|module| module.path == release.path) {
        return;
    }
    let known = selected.get(&release.path);
    let is_higher = known
        .is_none_or(|known| mod_compare(&release.path, known, &release.version) == Ordering::Less);
    if is_higher {
        selected.insert(release.path.clone(), release.version.clone());
    }
}

/// What a module line of `modules.txt` does to the lines after it.
enum Heading {
    /// Nothing: it has too few words.
    Keeps,
    /// They are for no module.
    Clears,
    /// They are for this module.
    Starts(Release),
}

impl Vendored {
    /// Reads the bytes `data` of `vendor/modules.txt`, or none where the
    /// file is not there, for a main module whose go line says
    /// `go_version` and the toolchain of the version `local`. A `## go` line for a newer Go stops the
    /// `go` command.
    fn read(data: &[u8], go_version: &str, local: &str) -> Step<Self> {
        let mut vendored = Self {
            listed_only: compare(go_version, FIRST_LISTED_GO) != Ordering::Less,
            ..Self::default()
        };
        let text = String::from_utf8_lossy(data);
        let mut current: Option<Release> = None;
        for line in text.split('\n') {
            vendored.line(&mut current, line, local)?;
        }
        Ok(vendored)
    }

    /// Takes one line of the file, where the lines before it are for
    /// the module `current`.
    fn line(&mut self, current: &mut Option<Release>, line: &str, local: &str) -> Step<()> {
        if let Some(rest) = line.strip_prefix("# ") {
            match self.module_line(rest) {
                Heading::Keeps => {}
                Heading::Clears => *current = None,
                Heading::Starts(module) => *current = Some(module),
            }
            return Ok(());
        }
        let Some(module) = current else {
            return Ok(());
        };
        if let Some(notes) = line.strip_prefix("## ") {
            return self.annotate(module, notes, local);
        }
        self.package_line(module, line);
        Ok(())
    }

    /// Takes the notes `notes` of a `## ` line for `module`. A Go newer
    /// than `local` stops the `go` command.
    fn annotate(&mut self, module: &Release, notes: &str, local: &str) -> Step<()> {
        let meta = self.meta.entry(module.clone()).or_default();
        for entry in notes.split(';').map(str::trim) {
            meta.explicit |= entry == "explicit";
            let Some(go) = entry.strip_prefix("go ") else {
                continue;
            };
            if compare(go, local) == Ordering::Greater {
                return Err(NeedsGo::Stops);
            }
            meta.go_version = Some(go.into());
        }
        Ok(())
    }

    /// Takes `line` as a package of `module` where it is one word that
    /// is an import path. A module with a package is in the build at
    /// the version of the file, so a higher version than one before it
    /// is added too.
    fn package_line(&mut self, module: &Release, line: &str) {
        let mut fields = line.split_ascii_whitespace();
        let (Some(package), None) = (fields.next(), fields.next()) else {
            return;
        };
        if check_import_path(package).is_err() {
            return;
        }
        self.packages.insert(package.into(), module.clone());
        let mut known = self.modules.iter().rev();
        let highest = known.find(|known| known.path == module.path);
        let is_higher = highest.is_none_or(|known| {
            mod_compare(&module.path, &known.version, &module.version) == Ordering::Less
        });
        if is_higher {
            self.modules.push(module.clone());
        }
    }

    /// Reads a module line, the words `rest` after `# `.
    fn module_line(&mut self, rest: &str) -> Heading {
        let fields: Vec<&str> = rest.split_ascii_whitespace().collect();
        let (module, after) = match fields.as_slice() {
            [] | [_] => return Heading::Keeps,
            [path, version, after @ ..] if is_version(version) => {
                (Release::new(path, version), after)
            }
            [path, after @ ..] if after.first() == Some(&"=>") => (Release::new(path, ""), after),
            _ => return Heading::Clears,
        };
        if let ["=>", new, rest @ ..] = after {
            let replacement = match rest {
                [] => Some(Release::new(new, "")),
                [version] if is_version(version) => Some(Release::new(new, version)),
                _ => None,
            };
            let meta = self.meta.entry(module.clone()).or_default();
            if let Some(replacement) = replacement {
                meta.replacement = Some(replacement);
                self.replaced.push(module.clone());
            }
        }
        Heading::Starts(module)
    }

    /// The Go version that a `## go` line gives `module`.
    pub fn go_version(&self, module: &Release) -> Option<&str> {
        self.meta.get(module)?.go_version.as_deref()
    }

    /// Whether the file has a `## explicit` line for `module`.
    fn is_explicit(&self, module: &Release) -> bool {
        self.meta.get(module).is_some_and(|meta| meta.explicit)
    }

    /// Whether the file lists the package `path`.
    pub fn lists(&self, path: &str) -> bool {
        self.packages.contains_key(path)
    }

    /// The module of the package `path` where the file lists it.
    pub fn module_of(&self, path: &str) -> Option<&Release> {
        self.packages.get(path)
    }

    /// Whether the `go` command takes the package `path` from the
    /// vendor directory: from Go 1.23 only one that the file lists.
    pub fn takes(&self, path: &str) -> bool {
        !self.listed_only || self.lists(path)
    }

    /// Whether the directory is that of a workspace.
    pub const fn for_workspace(&self) -> bool {
        self.for_workspace
    }

    /// The version of the module `path` that the build selects.
    pub fn selected(&self, path: &str) -> Option<&str> {
        self.selected.get(path).map(|version| &**version)
    }

    /// The modules that the build selects, each at its version, in the
    /// order of their paths as Go's build list has them.
    pub fn build_list(&self) -> Vec<Release> {
        let mut list: Vec<Release> = self
            .selected
            .iter()
            .map(|(path, version)| Release::new(path, version))
            .collect();
        list.sort_unstable_by(|one, other| one.path.cmp(&other.path));
        list
    }

    /// Go's `checkVendorConsistency` for the main modules `mains`, whose
    /// `go.mod` files require `requires`, as `replacements` replaces
    /// modules, with the check of `initVendor` that a module that is
    /// alone requires every module with a package at its version. Any
    /// difference stops the `go` command. Then the modules that the
    /// build selects are known: those the main modules require and
    /// those with packages here, and no others.
    pub fn settle(
        &mut self,
        mains: &[Module],
        requires: &[Release],
        replacements: &Replacements,
    ) -> Step<()> {
        let is_main = |old: &Release| {
            old.version.is_empty() && mains.iter().any(|module| module.path == old.path)
        };
        // Go's `Replacement`, which never replaces a main module itself.
        let replaced_by = |old: &Release| replacements.of(old).filter(|_| !is_main(old));
        let replaces_alike = |line: &Line| {
            let marked = self
                .meta
                .get(&line.old)
                .and_then(|meta| meta.replacement.as_ref());
            let target = replaced_by(&line.old).map(|target| match target {
                Target::Dir { shown, .. } => Release::new(shown, ""),
                Target::Module(release) => release.clone(),
            });
            marked == target.as_ref()
        };
        let mut lines = mains.iter().flat_map(|module| &module.replaces);
        let consistent = requires.iter().all(|release| self.is_explicit(release))
            && lines.all(replaces_alike)
            && self
                .modules
                .iter()
                .all(|release| !self.is_explicit(release) || requires.contains(release))
            && self.replaced.iter().all(|old| replaced_by(old).is_some());
        let roots = mains.iter().flat_map(|module| &module.roots);
        let mut selected = HashMap::new();
        for root in roots {
            note_higher(&mut selected, &root.release, mains);
        }
        // A module that is alone requires every module with a package
        // at that version.
        let rooted = self.for_workspace
            || self.modules.iter().all(|release| {
                let version = selected.get(&release.path);
                version.is_some_and(|version| **version == *release.version)
            });
        for release in &self.modules {
            note_higher(&mut selected, release, mains);
        }
        self.selected = selected;
        match (consistent && rooted, self.for_workspace) {
            (true, _) => Ok(()),
            (false, false) => Err(NeedsGo::Stops),
            (false, true) => Err(NeedsGo::WorkStops),
        }
    }
}
