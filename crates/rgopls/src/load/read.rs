//! One package as `go list` prints it and `lsptypes` decodes it:
//! go/packages' `jsonPackage`, read field by field.

use lsptypes::Value;

use super::package::{Listed, Module};

/// The fields of `jsonPackage` by their number, in the order Go
/// declares them.
pub mod field {
    pub const IMPORT_PATH: usize = 0;
    pub const DIR: usize = 1;
    pub const NAME: usize = 2;
    pub const GO_FILES: usize = 5;
    pub const COMPILED_GO_FILES: usize = 6;
    pub const IGNORED_GO_FILES: usize = 7;
    pub const IGNORED_OTHER_FILES: usize = 8;
    pub const EMBED_FILES: usize = 10;
    /// The first of the nine lists of files that are not Go: C, C++,
    /// Objective-C, headers, Fortran, assembly, the two of SWIG and
    /// objects, with the cgo files among them.
    pub const C_FILES: usize = 11;
    pub const CGO_FILES: usize = 12;
    /// The last of those lists.
    pub const SYSO_FILES: usize = 20;
    pub const IMPORTS: usize = 21;
    pub const IMPORT_MAP: usize = 22;
    pub const MODULE: usize = 24;
    pub const FOR_TEST: usize = 29;
    pub const DEP_ONLY: usize = 30;
    pub const ERROR: usize = 31;
    pub const DEPS_ERRORS: usize = 32;
}

/// The fields of go/packages' `Module` by their number.
mod module {
    pub const PATH: usize = 0;
    pub const VERSION: usize = 1;
    pub const REPLACE: usize = 2;
    pub const DIR: usize = 6;
    pub const GO_MOD: usize = 7;
    pub const GO_VERSION: usize = 8;
}

/// One decoded package.
#[derive(Clone, Copy, Debug)]
pub struct Json<'t, 'a>(pub Value<'t, 'a>);

/// The string in the field number `at` of the struct `value`.
pub fn text<'t>(value: Value<'t, '_>, at: usize) -> &'t str {
    value.nth(at).map_or("", Value::text)
}

/// The error that `value`, a pointer to a `PackageError`, points to.
fn listed(value: Value<'_, '_>) -> Option<Listed> {
    let error = value.pointee()?;
    let stack = error.nth(0).into_iter().flat_map(Value::items);
    Some(Listed {
        import_stack: stack.map(|path| path.text().to_owned()).collect(),
        pos: text(error, 1).to_owned(),
        err: text(error, 2).to_owned(),
    })
}

impl<'t> Json<'t, '_> {
    /// The string in the field number `at`.
    pub fn text(self, at: usize) -> &'t str {
        text(self.0, at)
    }

    /// The strings of the list in the field number `at`.
    pub fn list(self, at: usize) -> impl ExactSizeIterator<Item = &'t str> {
        let field = self.0.nth(at).unwrap_or(self.0);
        field.items().map(Value::text)
    }

    /// The entries of the map in the field `ImportMap`: an import
    /// path as the source spells it, and the ID it stands for.
    pub fn import_map(self) -> impl Iterator<Item = (&'t str, &'t str)> {
        let field = self.0.nth(field::IMPORT_MAP).unwrap_or(self.0);
        field.entries().map(|(path, id)| (path, id.text()))
    }

    /// Whether the package is listed only because another needs it.
    pub fn dep_only(self) -> bool {
        self.0.nth(field::DEP_ONLY).is_some_and(Value::bool)
    }

    /// The error of the package, if it has one.
    pub fn error(self) -> Option<Listed> {
        self.0.nth(field::ERROR).and_then(listed)
    }

    /// The errors of the packages it depends on. A `null` in the
    /// list is left out: Go has a nil pointer there, and gopls dies
    /// of it.
    pub fn deps_errors(self) -> Vec<Listed> {
        let errors = self.0.nth(field::DEPS_ERRORS).unwrap_or(self.0);
        errors.items().filter_map(listed).collect()
    }

    /// The module of the package, with the modules that stand in for
    /// it, if it has one.
    pub fn module(self) -> Option<Module> {
        // A module that replaces one that replaces one, and so on: the
        // outermost comes first.
        let mut chain = Vec::new();
        let mut next = self.0.nth(field::MODULE).and_then(Value::pointee);
        while let Some(value) = next {
            chain.push(Module {
                path: text(value, module::PATH).to_owned(),
                version: text(value, module::VERSION).to_owned(),
                replace: None,
                dir: text(value, module::DIR).to_owned(),
                go_mod: text(value, module::GO_MOD).to_owned(),
                go_version: text(value, module::GO_VERSION).to_owned(),
            });
            next = value.nth(module::REPLACE).and_then(Value::pointee);
        }
        chain.into_iter().rev().reduce(|inner, mut outer| {
            outer.replace = Some(Box::new(inner));
            outer
        })
    }
}
