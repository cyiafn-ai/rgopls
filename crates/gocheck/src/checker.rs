//! The checker of one package: Go's `Checker`, its `checkFiles` and
//! `initFiles`.

use std::collections::{HashMap, HashSet};

use goconstant::Value;
use gosyntax::ast::{ExprId, Id, Ident, Node, Pos, Tree};
use gotypes::{BuildMix, ObjId, PkgId, Qualifier, ScopeId, Sizes, Store, TypeId, new_package};

use crate::built::{Unchecked, built};
use crate::code::Code;
use crate::cycles::direct_cycles;
use crate::decl::{cleanup, package_objects};
use crate::declinfo::{Decl, Declares, Group};
use crate::delayed::{Delayed, process_delayed};
use crate::funcs::Pending;
use crate::imports::{Importer, Imports, unused_imports};
use crate::info::FileInfo;
use crate::initorder::{InitOrder, init_order};
use crate::report::{Error, Span, at, error, span};
use crate::resolve::collect_objects;
use crate::source::{Files, Source};
use crate::typesets::{Written, watch};
use crate::version::{CURRENT, Lang, Since, asked, is_version, of_file, too_new};

/// How a package is checked: Go's `types.Config`, as far as it is
/// built.
#[derive(Clone, Copy, Debug)]
pub struct Config<'a> {
    /// The Go version of the package, such as `go1.21`, or nothing for
    /// the newest: Go's `Config.GoVersion`.
    pub go_version: &'a str,
    /// The sizes of the types of the target: Go's `Config.Sizes`.
    pub sizes: Sizes,
    /// Where the packages come from that the files import: Go's
    /// `Config.Importer`. Without one every import is an error.
    pub importer: Option<&'a dyn Importer>,
    /// The name of the package as Go's `NewChecker` is handed one: a
    /// file of another name is left out. Empty, the first file names it.
    pub name: &'a str,
}

impl Default for Config<'_> {
    fn default() -> Self {
        Self {
            go_version: "",
            sizes: Sizes::DEFAULT,
            importer: None,
            name: "",
        }
    }
}

/// A package after the check: what Go's `Config.Check` returns and
/// what it writes to its `Info`.
#[derive(Debug)]
pub struct Checked {
    /// The package, in the store.
    pub pkg: PkgId,
    /// How far into the store's row of positions the first file
    /// stands: the files of this package follow those of the packages
    /// checked before, with one position between two files, and a
    /// tree's position is that many positions further in the row.
    pub base: u32,
    /// The errors, in the order Go reports them.
    pub errors: Vec<Error>,
    /// What was found in each file, in the order of the files.
    pub files: Vec<FileInfo>,
    /// The order in which the variables of the package get their
    /// values: Go's `Info.InitOrder`.
    pub init_order: InitOrder,
    /// Whether Go's checker panics or never ends on the package: it
    /// asks what is under a type whose declaration it is still
    /// reading. The answer is then this checker's own.
    pub stuck: bool,
}

/// A name and the scope and the object that a lookup found for it.
pub type LookedUp = (Id<Ident>, (ScopeId, ObjId));

/// What the checker is in the middle of: Go's `environment`.
#[derive(Clone, Debug)]
pub struct Env<'a> {
    /// The file that is checked.
    pub file: usize,
    /// Its name, text and tree.
    pub source: Source<'a>,
    /// The scope that names are looked up in.
    pub scope: ScopeId,
    /// What the Go version of the file allows.
    pub lang: Lang,
    /// The declaration whose value is checked, or the first one of
    /// its group: the one that keeps what the value refers to.
    pub decl: Option<usize>,
    /// What `iota` is, inside a constant declaration.
    pub iota: Option<Value>,
    /// Where every error is reported while the value that a constant
    /// inherits is checked: at the constant.
    pub errpos: Option<Pos>,
    /// Whether an expression called a function or received from a
    /// channel since the argument of `len` or `cap` began: Go's
    /// `hasCallOrRecv`. Each declaration has its own.
    pub call_or_recv: bool,
    /// The results of the function whose body is checked, if it has
    /// any: what Go's `sig` is read for.
    pub results: Option<TypeId>,
    /// Whether the body that is checked has a label or a branch to
    /// one among the statements checked so far: Go's `hasLabel`,
    /// after which the labels of the body are checked.
    pub has_label: bool,
}

/// The state of one check: Go's `Checker`.
#[derive(Debug)]
pub struct Checker<'a> {
    /// The types, objects and scopes.
    pub store: &'a mut Store,
    /// How to check.
    pub conf: Config<'a>,
    /// The files, and the positions across them.
    pub files: Files<'a>,
    /// The package.
    pub pkg: PkgId,
    /// The scope of the package.
    pub scope: ScopeId,
    /// The files that have the name of the package.
    pub members: Vec<usize>,
    /// What each file allows.
    pub langs: Vec<Lang>,
    /// What is found in each file.
    pub info: Vec<FileInfo>,
    /// The errors so far.
    pub errors: Vec<Error>,
    /// The declarations of the package scope, then those of the local
    /// types, which are kept so that they can be on the path; what a
    /// local type refers to is a reference of its function, so none
    /// waits for anything. The object of the declaration `n` has the
    /// order `n + 1`.
    pub decls: Vec<Decl>,
    /// The declarations of types among them, by their numbers.
    pub type_decls: Vec<u32>,
    /// The declarations that are being checked, the outermost first:
    /// Go's `objPath`.
    pub path: Vec<u32>,
    /// The defined types and aliases that the declarations made, which
    /// `cleanup` settles: Go's `cleaners`.
    pub declared: Vec<TypeId>,
    /// The groups of variables that share a value.
    pub groups: Vec<Group>,
    /// The methods whose receivers name a type, until every type of
    /// the package is declared.
    pub pending: Vec<Pending>,
    /// The packages that the files import and their names.
    pub imports: Imports,
    /// The local variables and the names of imported packages that
    /// are used: Go's `usedVars` and `usedPkgNames`.
    pub used: HashSet<ObjId, BuildMix>,
    /// The calls of `panic` in bodies of functions with results: Go's
    /// `isPanic`, which a body may end with, by file.
    pub panics: HashSet<(usize, ExprId), BuildMix>,
    /// The methods of each defined type of the package, until the type
    /// is checked: Go's `methods`.
    pub methods: HashMap<ObjId, Vec<ObjId>>,
    /// Whether the package declares a method that a lookup can find.
    pub any_method: bool,
    /// The order of the values of the variables.
    pub init_order: InitOrder,
    /// What the checker is in the middle of.
    pub env: Env<'a>,
    /// The checks that wait.
    pub delayed: Vec<Delayed>,
    /// Where each interface type with elements is written, in the
    /// order they were made.
    pub faces: Vec<Written>,
    /// The file whose Go version the types were told of last.
    pub told: usize,
    /// The type of a literal without one, for the literal read next.
    pub hint: Option<TypeId>,
    /// What a selector found its name to be before the dot, for the
    /// name checked next.
    pub looked_up: Option<LookedUp>,
    /// Why the package is not checked after all.
    pub unchecked: Option<Unchecked>,
    /// How many steps that lead to themselves the checker is inside.
    pub depth: u32,
}

impl<'a> Checker<'a> {
    /// A checker of the package `pkg` of `sources`, of which `first`
    /// is the first.
    fn new(
        store: &'a mut Store,
        conf: Config<'a>,
        pkg: PkgId,
        (sources, first): (&'a [Source<'a>], Source<'a>),
    ) -> Self {
        let scope = store
            .packages
            .get(pkg)
            .map_or(store.universe.scope, |pkg| pkg.scope);
        let files = Files::new(sources, store.next_pos);
        store.next_pos = files.end();
        Self {
            store,
            conf,
            files,
            pkg,
            scope,
            members: Vec::new(),
            langs: vec![Lang::default(); sources.len()],
            info: sources
                .iter()
                .map(|source| FileInfo::new(&source.parsed.tree))
                .collect(),
            errors: Vec::new(),
            decls: Vec::new(),
            type_decls: Vec::new(),
            path: Vec::new(),
            declared: Vec::new(),
            groups: Vec::new(),
            pending: Vec::new(),
            imports: Imports::default(),
            methods: HashMap::new(),
            used: HashSet::default(),
            panics: HashSet::default(),
            any_method: false,
            init_order: InitOrder::default(),
            env: Env {
                file: 0,
                source: first,
                scope,
                lang: Lang::default(),
                decl: None,
                iota: None,
                errpos: None,
                call_or_recv: false,
                results: None,
                has_label: false,
            },
            delayed: Vec::new(),
            faces: Vec::new(),
            told: usize::MAX,
            hint: None,
            looked_up: None,
            unchecked: None,
            depth: 0,
        }
    }

    /// The tree of the file that is checked.
    pub const fn tree(&self) -> &'a Tree {
        &self.env.source.parsed.tree
    }

    /// The text of the file that is checked.
    pub const fn src(&self) -> &'a [u8] {
        self.env.source.src
    }

    /// How the checker writes the package of a name in a message:
    /// Go's `Checker.qualifier`.
    pub const fn qualifier(&self) -> Qualifier {
        Qualifier::Name(self.pkg)
    }

    /// What is found in the file that is checked.
    pub fn found(&mut self) -> Option<&mut FileInfo> {
        self.info.get_mut(self.env.file)
    }

    /// Goes on in the file `file`, outside every declaration. The
    /// caller has settled what the type sets found (`typesets.rs`),
    /// where any can have been computed since.
    pub fn enter(&mut self, file: usize) {
        let Some(&source) = self.files.get(file) else {
            return;
        };
        let scope = self.info.get(file).and_then(FileInfo::scope);
        self.env = Env {
            file,
            source,
            scope: scope.unwrap_or(self.scope),
            lang: self.langs.get(file).copied().unwrap_or_default(),
            decl: None,
            iota: None,
            errpos: None,
            call_or_recv: false,
            results: None,
            has_label: false,
        };
        watch(self);
    }

    /// The place among the groups of the group that a declaration of
    /// `what` is in.
    pub fn group_of(what: Declares) -> Option<usize> {
        let Declares::Var(Some(group)) = what else {
            return None;
        };
        usize::try_from(group.get()).ok()?.checked_sub(1)
    }

    /// Gives up the check for the reason `why`. The checker goes on,
    /// and its answer is dropped at the end.
    pub fn decline(&mut self, why: Unchecked) {
        self.unchecked.get_or_insert(why);
    }

    /// The name of the object `obj`.
    pub fn name_of(&self, obj: ObjId) -> &str {
        gotypes::name(self.store, obj)
    }

    /// The name of the package so far: nothing until a file gives one.
    fn package_name(&self) -> &str {
        let package = self.store.packages.get(self.pkg);
        package.map_or("", |package| self.store.names.get(package.name))
    }

    /// Whether the Go version of the file has the language of `since`,
    /// and Go's error at `at` for `what` if not: Go's `verifyVersionf`.
    pub fn verify_version(&mut self, at: Span, since: Since, what: &str) -> bool {
        let allowed = self.env.lang.allows(since);
        if !allowed {
            self.version_error(at, since, what);
        }
        allowed
    }

    /// Go's error at `at` for `what`, which the Go version of the
    /// file does not have before `since`: Go's `versionErrorf`.
    pub fn version_error(&mut self, at: Span, since: Since, what: &str) {
        let msg = format!("{what} requires {} or later", since.name());
        error(self, at, Code::UnsupportedFeature, msg);
    }

    /// Chooses the files of the package and the Go version of each:
    /// Go's `initFiles`.
    ///
    /// The first file that has a name other than `_` names the
    /// package, and a file of another name is left out. A file that
    /// the parser gave up on has no name and stays in.
    fn init_files(&mut self) {
        for file in 0..self.files.len() {
            self.enter(file);
            let root = self.tree().file();
            let name = root.name.map(|name| self.tree().get(name));
            let written = name.map_or(&b""[..], |name| name.name(self.src()));
            let written = std::str::from_utf8(written).unwrap_or_default();
            if self.package_name().is_empty() {
                self.name_package(written, root.name);
                self.members.push(file);
            } else if written == self.package_name() {
                self.members.push(file);
            } else {
                let msg = format!(
                    "package {written}; expected package {}",
                    self.package_name()
                );
                error(
                    self,
                    at(self, root.package_pos),
                    Code::MismatchedPkgName,
                    msg,
                );
            }
        }
        self.init_versions();
    }

    /// Names the package `written`, as the file in hand does at
    /// `name`. The name `_` is an error and names nothing.
    fn name_package(&mut self, written: &str, name: Option<Id<Ident>>) {
        if written != "_" {
            if let Some(package) = self.store.packages.get_mut(self.pkg) {
                package.name = self.store.names.intern(written);
            }
            return;
        }
        let at = name.map_or_else(|| at(self, Pos::NONE), |name| span(self, name));
        let msg = "invalid package name _".to_owned();
        error(self, at, Code::BlankPkgName, msg);
    }

    /// Reports a Go version that is newer than the checker and gives
    /// each file its version: the second half of Go's `initFiles`.
    fn init_versions(&mut self) {
        let package = self.conf.go_version;
        if is_version(package) && too_new(package) {
            self.enter(0);
            let lang = gover::version::lang(package);
            let msg = format!(
                "package requires newer Go version {lang} (application built with {CURRENT})"
            );
            error(self, span(self, Node::File), Code::TooNew, msg);
        }
        for file in self.members.clone() {
            self.enter(file);
            let asked = asked(self.tree(), self.src());
            if is_version(&asked)
                && too_new(&asked)
                && let Some(name) = self.tree().file().name
            {
                let lang = gover::version::lang(&asked);
                let msg = format!(
                    "file requires newer Go version {lang} (application built with {CURRENT})"
                );
                error(self, span(self, name), Code::TooNew, msg);
            }
            let version = of_file(package, &asked);
            if let Some(lang) = self.langs.get_mut(file) {
                *lang = Lang::of(&version);
            }
            if let Some(info) = self.info.get_mut(file) {
                info.set_version(version);
            }
        }
        // The types were told of files that had no version yet.
        self.told = usize::MAX;
    }

    /// Ends the check: what is left pending becomes final and the
    /// package is complete, as at the end of Go's `checkFiles`.
    fn finish(mut self) -> Result<Checked, Unchecked> {
        self.info.iter_mut().for_each(FileInfo::seal);
        self.store.types.watch().read(None);
        seal(self.store, self.pkg, self.conf.go_version)?;
        self.unchecked.map_or(
            Ok(Checked {
                pkg: self.pkg,
                base: self.files.base(),
                errors: self.errors,
                files: self.info,
                init_order: self.init_order,
                stuck: self.store.types.stuck(),
            }),
            Err,
        )
    }
}

/// Marks the package `pkg` as checked for the Go version `version`.
fn seal(store: &mut Store, pkg: PkgId, version: &str) -> Result<(), Unchecked> {
    let version = store.names.intern(version);
    if let Some(package) = store.packages.get_mut(pkg) {
        package.go_version = version;
        package.complete = true;
    }
    if store.is_full() {
        Err(Unchecked::Full)
    } else {
        Ok(())
    }
}

/// Checks the package of the files `sources` at the import path
/// `path`: Go's `Config.Check`.
///
/// The types, the objects and the scopes of the package are added to
/// `store`. The errors of the parser are not repeated here.
///
/// # Errors
///
/// [`Unchecked`] for a package that needs more of Go than the checker
/// has so far. The store then holds a package that is not complete.
pub fn check(
    store: &mut Store,
    conf: &Config<'_>,
    path: &str,
    sources: &[Source<'_>],
) -> Result<Checked, Unchecked> {
    if !sources
        .iter()
        .all(|source| built(&source.parsed.tree, source.src))
    {
        return Err(Unchecked::Syntax);
    }
    let pkg = new_package(store, path, conf.name);
    let Some(&first) = sources.first() else {
        seal(store, pkg, conf.go_version)?;
        return Ok(Checked {
            pkg,
            base: store.next_pos,
            errors: Vec::new(),
            files: Vec::new(),
            init_order: InitOrder::default(),
            stuck: false,
        });
    };
    let mut checker = Checker::new(store, *conf, pkg, (sources, first));
    checker.init_files();
    collect_objects(&mut checker);
    direct_cycles(&mut checker);
    package_objects(&mut checker);
    process_delayed(&mut checker, 0);
    cleanup(&mut checker);
    init_order(&mut checker);
    unused_imports(&mut checker);
    checker.finish()
}
