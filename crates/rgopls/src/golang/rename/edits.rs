//! The edits of a renaming in one package: gopls's `renamer.update`,
//! `updatePkgName` and `updateCommentDocLinks`.

use gosyntax::ast::{CommentGroup, Decl, Id, Ident, ImportSpec, Node, Pos, TypeSwitchStmt};
use gotypes::{ObjId, ObjKind, Type, is_interface, unalias};

use super::super::File;
use super::super::objects::package_level;
use super::super::objects::switched;
use super::Unbuilt;
use super::check::Renamer;
use super::doc::{
    Link, at_offset, comment_at, doc_comment, is_directive, link_names, path_to, slice, words,
};
use super::methods::{is_abstract, receiver};
use gosyntax::literal::unquote_bytes;

/// A change to a file of the package: the bytes from `start` up to
/// `end` of the file at `unit` become `new`.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Edit {
    /// The file it changes, an index of the package's units.
    pub unit: usize,
    /// Where the text it replaces starts in that file.
    pub start: Pos,
    /// Where that text ends.
    pub end: Pos,
    /// The text that replaces it.
    pub new: String,
}

/// A place that names a renamed object.
#[derive(Clone, Copy, Debug)]
enum Item {
    /// An identifier that uses it.
    Use(Id<Ident>),
    /// An identifier that declares it.
    Def(Id<Ident>),
    /// An import without a name, which declares its package name.
    Import(Id<ImportSpec>),
    /// The name of a type switch, for the variable of a clause.
    Clause(Id<Ident>),
}

impl Renamer<'_> {
    /// Checks that `targets` can be renamed, and stops at the first
    /// conflict: the checks of gopls's `renameObjects`. Whether no
    /// conflict was found and nothing unbuilt.
    pub fn check_all(&mut self, targets: &[ObjId]) -> bool {
        self.change_methods = targets.iter().any(|&target| is_abstract(self, target));
        for &target in targets {
            self.check(target);
            if !self.conflicts.is_empty() || self.unbuilt.is_some() {
                return false;
            }
        }
        true
    }

    /// The edits that rename every object the checks noted, with
    /// the words of their doc comments and the doc links that name
    /// them: gopls's `update`.
    ///
    /// # Errors
    ///
    /// What is not built.
    pub fn edits(&self) -> Result<Vec<Edit>, Unbuilt> {
        let mut edits = Vec::new();
        for (unit, at) in self.package.units.iter().enumerate() {
            for item in self.items(at.file, at.info) {
                self.edit(unit, at.file, item, &mut edits)?;
            }
        }
        self.doc_links(&mut edits)?;
        Ok(edits)
    }

    /// The places of `file` that name a renamed object, in no order:
    /// the server sorts the edits.
    fn items(&self, file: &File, info: &gocheck::FileInfo) -> Vec<Item> {
        let tree = file.tree();
        let mut items = Vec::new();
        for id in tree.ids::<Ident>() {
            if info.use_of(id).is_some_and(|obj| self.renames(obj)) {
                items.push(Item::Use(id));
            }
            if info
                .def(id)
                .and_then(gocheck::Declared::object)
                .is_some_and(|obj| self.renames(obj))
            {
                items.push(Item::Def(id));
            }
        }
        for spec in tree.ids::<ImportSpec>() {
            let unnamed = tree.get(spec).name.is_none();
            if unnamed && info.import(spec).is_some_and(|obj| self.renames(obj)) {
                items.push(Item::Import(spec));
            }
        }
        for switch in tree.ids::<TypeSwitchStmt>() {
            let Some(switched) = switched(tree, switch.into()) else {
                continue;
            };
            let clauses = tree.list(tree.get(tree.get(switch).body).list).iter();
            let renamed = clauses
                .filter(|&&clause| info.clause_var(clause).is_some_and(|obj| self.renames(obj)));
            items.extend(renamed.map(|_| Item::Clause(switched.name)));
        }
        items
    }

    /// Adds to `edits` what renames at `item` of the file at `unit`.
    fn edit(
        &self,
        unit: usize,
        file: &File,
        item: Item,
        edits: &mut Vec<Edit>,
    ) -> Result<(), Unbuilt> {
        let tree = file.tree();
        let info = self.package.units.get(unit).ok_or(Unbuilt::Odd)?.info;
        let (id, def) = match item {
            Item::Use(id) => (id, false),
            Item::Def(id) | Item::Clause(id) => (id, true),
            Item::Import(spec) => {
                let obj = info.import(spec).ok_or(Unbuilt::Odd)?;
                edits.push(self.pkg_name(unit, file, spec, obj)?);
                return Ok(());
            }
        };
        if let Item::Def(id) = item
            && let Some(obj) = info.def(id).and_then(gocheck::Declared::object)
            && let Some(ObjKind::PkgName { .. }) = self
                .package
                .store
                .objects
                .get(obj)
                .map(|object| object.kind)
        {
            let path = path_to(file, id);
            let spec = import_spec(&path);
            edits.push(self.pkg_name(unit, file, spec.ok_or(Unbuilt::Odd)?, obj)?);
            return Ok(());
        }
        let ident = tree.get(id);
        edits.push(Edit {
            unit,
            start: ident.pos,
            end: tree.end(id),
            new: self.to.to_owned(),
        });
        if def && let Some(doc) = doc_comment(file, &path_to(file, id)) {
            self.doc_words(unit, file, doc, edits);
        }
        Ok(())
    }

    /// The edit of the import `spec` of the file at `unit` that
    /// renames its package name `obj`: the text before the path is
    /// the new name and a space, or nothing where that is the name of
    /// the package: gopls's `updatePkgName`.
    fn pkg_name(
        &self,
        unit: usize,
        file: &File,
        spec: Id<ImportSpec>,
        obj: ObjId,
    ) -> Result<Edit, Unbuilt> {
        let store = self.package.store;
        let Some(ObjKind::PkgName { imported }) = store.objects.get(obj).map(|object| object.kind)
        else {
            return Err(Unbuilt::Odd);
        };
        let name = store
            .packages
            .get(imported)
            .map(|pkg| store.names.get(pkg.name));
        let tree = file.tree();
        let new = if name == Some(self.to) {
            String::new()
        } else {
            format!("{} ", self.to)
        };
        Ok(Edit {
            unit,
            start: tree.pos(spec),
            end: tree.pos(tree.get(spec).path),
            new,
        })
    }

    /// The edits of the words of the doc comment `doc` that are the
    /// old name, line by line, but in directives.
    fn doc_words(&self, unit: usize, file: &File, doc: Id<CommentGroup>, edits: &mut Vec<Edit>) {
        let tree = file.tree();
        for (at, comment) in tree.list(tree.get(doc).list).iter().enumerate() {
            let text = comment.text(file.src());
            if is_directive(&text) {
                continue;
            }
            let pos = tree.pos(comment_at(tree, doc, at));
            let lines = comment_lines(file, pos, &text);
            for (start, part) in lines {
                let found = words(part, self.from.as_bytes());
                edits.extend(
                    found
                        .into_iter()
                        .map(|part| self.replacing(unit, start, part)),
                );
            }
        }
    }

    /// The edits of the doc links of the package that name a renamed
    /// import, `[name.X]`, or a renamed exported object of a package
    /// scope, `[T]`, `[*T.F]` or `[pkg.T]` from another package:
    /// gopls's `updateCommentDocLinks`.
    fn doc_links(&self, edits: &mut Vec<Edit>) -> Result<(), Unbuilt> {
        let store = self.package.store;
        for &obj in &self.objects {
            let object = store.objects.get(obj).ok_or(Unbuilt::Odd)?;
            if matches!(object.kind, ObjKind::PkgName { .. }) {
                self.import_links(object, edits);
            } else {
                self.scope_links(object, edits);
            }
        }
        Ok(())
    }

    /// The edits of the doc links to the import `object` in its file.
    fn import_links(&self, object: &gotypes::Object, edits: &mut Vec<Edit>) {
        let name = self.package.store.names.get(object.name).as_bytes();
        let Some((unit, _)) = self.package.locate(object.pos).filter(|_| name != b".") else {
            return;
        };
        let link = Link {
            qualifier: b"",
            name,
            dotted: true,
        };
        self.links_in(unit, link, edits);
    }

    /// The edits of the doc links to `object` in every file of the
    /// package, if a doc link can name it.
    fn scope_links(&self, object: &gotypes::Object, edits: &mut Vec<Edit>) {
        let store = self.package.store;
        let declared = object.pkg.filter(|_| store.names.is_exported(object.name));
        let Some((declared, receiver)) = declared.zip(self.receiver_link(object)) else {
            return;
        };
        for unit in 0..self.package.units.len() {
            let mut qualifier = self.qualifier(unit, declared);
            qualifier.extend_from_slice(&receiver);
            let link = Link {
                qualifier: &qualifier,
                name: store.names.get(object.name).as_bytes(),
                dotted: object.kind == ObjKind::TypeName,
            };
            self.links_in(unit, link, edits);
        }
    }

    /// What a doc link writes before the name of `object` in its own
    /// package, if a doc link can name it: nothing for an object of
    /// the package scope, and the name of the type and a dot for a
    /// method of an exported defined type of the package scope that is
    /// no interface.
    fn receiver_link(&self, object: &gotypes::Object) -> Option<Vec<u8>> {
        let store = self.package.store;
        if package_level(store, object) {
            return Some(Vec::new());
        }
        let mut base = unalias(store, receiver(self, object)?);
        if let Type::Pointer(elem) = store.types.get(base) {
            base = unalias(store, elem);
        }
        let Type::Named(at) = store.types.get(base) else {
            return None;
        };
        let name = store.objects.get(store.types.named_at(at)?.obj)?;
        let linked = !is_interface(store, base)
            && store.names.is_exported(name.name)
            && package_level(store, name);
        let mut text = store.names.get(name.name).as_bytes().to_vec();
        text.push(b'.');
        linked.then_some(text)
    }

    /// What the doc links of the file at `unit` name the package
    /// `declared` by, with the dot after it: nothing for the package
    /// of the renaming, else the name of the first import of it with
    /// a name that is no `_` or `.`, or else the name of the package.
    fn qualifier(&self, unit: usize, declared: gotypes::PkgId) -> Vec<u8> {
        let store = self.package.store;
        let Some(pkg) = store
            .packages
            .get(declared)
            .filter(|_| declared != self.package.pkg)
        else {
            return Vec::new();
        };
        let mut qualifier = store.names.get(pkg.name).as_bytes().to_vec();
        if let Some(file) = self.package.units.get(unit).map(|unit| unit.file) {
            let (tree, src) = (file.tree(), file.src());
            let path = store.names.get(pkg.path).as_bytes();
            let named = tree.all::<ImportSpec>().iter().find_map(|spec| {
                let name = tree.get(spec.name?).name(src);
                let quoted = tree.get(spec.path).value(src);
                let imported = unquote_bytes(&quoted).ok()?;
                (*imported == *path && name != b"_" && name != b".").then_some(name)
            });
            if let Some(name) = named {
                qualifier = name.to_vec();
            }
        }
        qualifier.push(b'.');
        qualifier
    }

    /// The edits of the doc links of `link` in the doc comments of the
    /// file at `unit` that sit at the top: of the package and of each
    /// declaration.
    fn links_in(&self, unit: usize, link: Link<'_>, edits: &mut Vec<Edit>) {
        let Some(file) = self.package.units.get(unit).map(|unit| unit.file) else {
            return;
        };
        let tree = file.tree();
        let decls = tree
            .list(tree.file().decls)
            .iter()
            .map(|decl| match decl.kind() {
                Decl::Gen(decl) => tree.get(decl).doc,
                Decl::Func(decl) => tree.get(decl).doc,
                Decl::Bad(_) => None,
            });
        for doc in std::iter::once(tree.file().doc).chain(decls).flatten() {
            for at in 0..tree.list(tree.get(doc).list).len() {
                let comment = comment_at(tree, doc, at);
                let pos = tree.pos(comment);
                let text = slice(file.src(), pos, tree.end(comment));
                let found = link_names(text, link);
                edits.extend(
                    found
                        .into_iter()
                        .map(|part| self.replacing(unit, pos, part)),
                );
            }
        }
    }

    /// The edit that renames the part from `from` to `to` bytes after
    /// `pos` of the file at `unit`.
    fn replacing(&self, unit: usize, pos: Pos, (from, to): (usize, usize)) -> Edit {
        Edit {
            unit,
            start: at_offset(pos, from),
            end: at_offset(pos, to),
            new: self.to.to_owned(),
        }
    }
}

/// The import declaration of `path`, if it has one.
fn import_spec(path: &[Node]) -> Option<Id<ImportSpec>> {
    path.iter().rev().find_map(|node| {
        if let Node::Spec(spec) = node
            && let gosyntax::ast::Spec::Import(spec) = spec.kind()
        {
            return Some(spec);
        }
        None
    })
}

/// A line of a comment: where it starts, and its text.
type Line<'t> = (Pos, &'t [u8]);

/// The lines of the comment `text` that starts at `pos` of `file`,
/// each with where it starts.
fn comment_lines<'t>(file: &File, pos: Pos, text: &'t [u8]) -> Vec<Line<'t>> {
    let first = file.line(pos);
    let starts = std::iter::once(Some(pos)).chain((1..).map(|line| file.line_start(first + line)));
    starts
        .zip(text.split(|&byte| byte == b'\n'))
        .filter_map(|(start, part)| Some((start?, part)))
        .collect()
}
