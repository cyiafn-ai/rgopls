//! A package as `go list -json` prints it: Go's `json.MarshalIndent` of
//! the fields gopls asks for.

use gobuild::List;
use json::write_str;

use super::gomod::Module;
use super::modinfo::Required;
use super::package::{Compiled, ErrorId, Mapped, Owner, Package, PackageError};

/// Where the `go` command keeps the files that the `cgo` tool makes. A
/// listing made here names them by this word, for it has no such file.
const CGO_OUTPUT: &str = "<cgo>";

/// The file lists after `CompiledGoFiles`, each with Go's name for it.
const OTHER_LISTS: [(&str, List); 11] = [
    ("IgnoredGoFiles", List::IgnoredGo),
    ("IgnoredOtherFiles", List::IgnoredOther),
    ("CFiles", List::C),
    ("CXXFiles", List::Cxx),
    ("MFiles", List::M),
    ("HFiles", List::H),
    ("FFiles", List::F),
    ("SFiles", List::S),
    ("SwigFiles", List::Swig),
    ("SwigCXXFiles", List::SwigCxx),
    ("SysoFiles", List::Syso),
];

/// A JSON object that is being written.
struct Object<'o> {
    /// Where it is written.
    out: &'o mut String,
    /// How deep it is nested.
    depth: usize,
    /// Whether it has a member.
    has_member: bool,
}

impl<'o> Object<'o> {
    /// Opens an object nested `depth` deep.
    fn open(out: &'o mut String, depth: usize) -> Self {
        out.push('{');
        Self {
            out,
            depth,
            has_member: false,
        }
    }

    /// Starts a line nested `extra` deeper than the object.
    fn line(&mut self, extra: usize) {
        self.out.push('\n');
        for _ in 0..self.depth + extra {
            self.out.push('\t');
        }
    }

    /// Starts the line of the next member.
    fn next(&mut self) {
        if self.has_member {
            self.out.push(',');
        }
        self.has_member = true;
        self.line(1);
    }

    /// Writes the name of the next member, which needs no escape.
    fn name(&mut self, name: &str) {
        self.next();
        self.out.push('"');
        self.out.push_str(name);
        self.out.push_str("\": ");
    }

    /// A member that is a string, left out when it is empty.
    fn text(&mut self, name: &str, value: &str) {
        if !value.is_empty() {
            self.always(name, value);
        }
    }

    /// A member that is a string.
    fn always(&mut self, name: &str, value: &str) {
        self.name(name);
        write_str(self.out, value);
    }

    /// A member that is `true`, left out when it is not.
    fn flag(&mut self, name: &str, value: bool) {
        if value {
            self.name(name);
            self.out.push_str("true");
        }
    }

    /// The strings `values` as an array, after the name of its member.
    fn array<'v, I: Iterator<Item = &'v str>>(&mut self, values: I) {
        self.out.push('[');
        let mut is_first = true;
        for value in values {
            if !is_first {
                self.out.push(',');
            }
            is_first = false;
            self.line(2);
            write_str(self.out, value);
        }
        if !is_first {
            self.line(1);
        }
        self.out.push(']');
    }

    /// A member that is a list of strings, left out when it is empty.
    fn list<'v, I: Iterator<Item = &'v str>>(&mut self, name: &str, values: I) {
        let mut values = values.peekable();
        if values.peek().is_some() {
            self.name(name);
            self.array(values);
        }
    }

    /// A member that is a list of strings on boxes.
    fn boxes(&mut self, name: &str, values: &[Box<str>]) {
        self.list(name, values.iter().map(|value| &**value));
    }

    /// Closes the object.
    fn close(mut self) {
        if self.has_member {
            self.line(0);
        }
        self.out.push('}');
    }
}

/// Writes an error nested `depth` deep.
fn write_error(out: &mut String, depth: usize, error: &PackageError) {
    let mut object = Object::open(out, depth);
    object.name("ImportStack");
    object.array(error.import_stack.iter().map(|path| &**path));
    object.always("Pos", &error.pos);
    object.always("Err", &error.err);
    object.close();
}

/// The files that Go says are compiled of `package`.
fn compiled_files(package: &Package) -> Vec<&str> {
    let go_files = package.listed(List::Go);
    match package.compiled {
        Compiled::Nothing => Vec::new(),
        Compiled::GoFiles => go_files.collect(),
        Compiled::Cgo => {
            let made = package.listed(List::Cgo).count() + 2;
            go_files
                .chain(std::iter::repeat_n(CGO_OUTPUT, made))
                .collect()
        }
    }
}

/// Writes a main module as the value of a member of a package.
fn write_module(out: &mut String, module: &Module) {
    let mut object = Object::open(out, 1);
    object.text("Path", &module.path);
    object.flag("Main", true);
    object.text("Dir", &module.root);
    object.text("GoMod", &module.go_mod());
    object.text("GoVersion", &module.go_version);
    object.close();
}

/// Writes a module of the module cache as the value of a member of a
/// package.
fn write_required(out: &mut String, module: &Required) {
    let mut object = Object::open(out, 1);
    object.text("Path", &module.path);
    object.text("Version", &module.version);
    if let Some(replace) = &module.replace {
        object.name("Replace");
        let mut inner = Object::open(object.out, 2);
        inner.text("Path", &replace.path);
        inner.text("Dir", &replace.dir);
        inner.text("GoMod", &replace.go_mod);
        inner.text("GoVersion", &replace.go_version);
        inner.close();
    }
    object.text("Time", &module.time);
    object.flag("Indirect", module.is_indirect);
    object.text("Dir", &module.dir);
    object.text("GoMod", &module.go_mod);
    object.text("GoVersion", &module.go_version);
    object.text("Sum", &module.sum);
    object.text("GoModSum", &module.go_mod_sum);
    object.close();
}

/// Writes the import map of a package, which is not empty.
fn write_import_map(out: &mut String, map: &[Mapped]) {
    let mut object = Object::open(out, 1);
    for mapped in map {
        object.next();
        write_str(object.out, &mapped.written);
        object.out.push_str(": ");
        write_str(object.out, &mapped.resolved);
    }
    object.close();
}

/// The modules that the packages of a listing are in.
#[derive(Clone, Copy, Debug)]
pub struct Owners<'a> {
    /// The main modules.
    pub mains: &'a [Module],
    /// The modules of the module cache.
    pub required: &'a [Required],
}

impl Owners<'_> {
    /// Writes the module `owner` as the member `Module` of `object`.
    fn write(self, object: &mut Object<'_>, owner: Owner) {
        match owner {
            Owner::None => {}
            Owner::Main(place) => {
                if let Some(main) = self.mains.get(place) {
                    object.name("Module");
                    write_module(object.out, main);
                }
            }
            Owner::Required(place) => {
                if let Some(required) = self.required.get(place) {
                    object.name("Module");
                    write_required(object.out, required);
                }
            }
        }
    }
}

/// Appends `package` to `out` as `go list -json` prints it, with a line
/// end after it. `error` finds an error of the listing.
pub fn write_package<'e, E>(out: &mut String, package: &Package, owners: Owners<'_>, error: E)
where
    E: Fn(ErrorId) -> Option<&'e PackageError>,
{
    let mut object = Object::open(out, 0);
    object.text("Dir", &package.dir);
    object.text("ImportPath", &package.import_path);
    object.text("Name", &package.name);
    object.text("ForTest", &package.for_test);
    owners.write(&mut object, package.module);
    object.flag("DepOnly", package.dep_only);
    object.list("GoFiles", package.listed(List::Go));
    object.list("CgoFiles", package.listed(List::Cgo));
    object.list("CompiledGoFiles", compiled_files(package).into_iter());
    for (name, list) in OTHER_LISTS {
        object.list(name, package.listed(list));
    }
    object.boxes("EmbedFiles", &package.embed_files);
    object.boxes("Imports", &package.imports);
    if !package.import_map.is_empty() {
        object.name("ImportMap");
        write_import_map(object.out, &package.import_map);
    }
    if let Some(found) = package.error.and_then(&error) {
        object.name("Error");
        write_error(object.out, 1, found);
    }
    let deps_errors: Vec<&PackageError> = package
        .deps_errors
        .iter()
        .filter_map(|id| error(*id))
        .collect();
    if !deps_errors.is_empty() {
        object.name("DepsErrors");
        object.out.push('[');
        for (index, found) in deps_errors.into_iter().enumerate() {
            if index > 0 {
                object.out.push(',');
            }
            object.line(2);
            write_error(object.out, 2, found);
        }
        object.line(1);
        object.out.push(']');
    }
    object.list("TestGoFiles", package.listed(List::TestGo));
    object.boxes("TestImports", &package.test_imports);
    object.list("XTestGoFiles", package.listed(List::XTestGo));
    object.boxes("XTestImports", &package.xtest_imports);
    object.close();
    out.push('\n');
}
