//! Whether a renaming is safe in one package: gopls's `renamer` and
//! its checks (`rename_check.go`); those of methods are in
//! `methods.rs`.

use gosyntax::ast::{Expr, Node, Pos, Spec};
use gosyntax::literal::quote;
use gosyntax::token::is_exported;
use gotypes::{Lookup, Name, ObjId, ObjKind, Object, ScopeId, Selection, Type, VarKind};

use super::super::enclosing;
use super::super::objects::{is_method, kind, package_level};
use super::super::references::origin;
use super::methods::method;
use super::satisfy::Constraint;
use super::uses::{Use, enclosing_scope, ident_pos, lexical, uses};
use super::{Package, Unbuilt};

/// A line of a conflict: the place it is about in the store, if any,
/// and the words after it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// Where it is, in the store's row; none for no place.
    pub pos: Pos,
    /// gopls's words for it.
    pub text: String,
}

/// A renaming of some objects of a package to one name, with what its
/// checks found: gopls's `renamer`.
#[derive(Debug)]
pub struct Renamer<'a> {
    pub(super) package: Package<'a>,
    /// The new name, and the store's name of that text, if it has one.
    pub(super) to: &'a str,
    pub(super) to_name: Option<Name>,
    /// The name of the first object renamed.
    pub(super) from: String,
    /// The lines of the conflicts found.
    pub(super) conflicts: Vec<Conflict>,
    /// The objects to rename, in the order they were found.
    pub(super) objects: Vec<ObjId>,
    /// What the checks came to that is not built.
    pub(super) unbuilt: Option<Unbuilt>,
    /// Whether the renaming started at a method of an interface, and
    /// so renames the methods that must keep satisfying it.
    pub(super) change_methods: bool,
    /// The constraints of the package, once asked for.
    pub(super) satisfied: Option<Vec<Constraint>>,
}

impl<'a> Renamer<'a> {
    /// A renaming in `package` to `to` of objects of which the first is
    /// named `from`.
    #[must_use]
    pub fn new(package: Package<'a>, from: &str, to: &'a str) -> Self {
        Self {
            package,
            to,
            to_name: package.store.names.find(to),
            from: from.to_owned(),
            conflicts: Vec::new(),
            objects: Vec::new(),
            unbuilt: None,
            change_methods: false,
            satisfied: None,
        }
    }

    /// The object `obj`.
    pub(super) fn object(&self, obj: ObjId) -> Option<&'a Object> {
        self.package.store.objects.get(obj)
    }

    /// The text of the name of `object`.
    pub(super) fn name(&self, object: &Object) -> &'a str {
        self.package.store.names.get(object.name)
    }

    /// Notes a line of a conflict: gopls's `errorf`.
    pub(super) fn errorf(&mut self, pos: Pos, text: String) {
        self.conflicts.push(Conflict { pos, text });
    }

    /// The first line of most conflicts.
    pub(super) fn renaming(&mut self, object: &Object, suffix: &str) {
        let kind = kind(self.package.store, object);
        let (name, to) = (quote(self.name(object)), quote(self.to));
        self.errorf(
            object.pos,
            format!("renaming this {kind} {name} to {to}{suffix}"),
        );
    }

    /// Checks that `from` can be renamed, and notes it and what it
    /// takes with it: gopls's `check`.
    pub fn check(&mut self, from: ObjId) {
        if self.objects.contains(&from) || self.unbuilt.is_some() {
            return;
        }
        self.objects.push(from);
        let Some(object) = self.object(from) else {
            self.unbuilt = Some(Unbuilt::Odd);
            return;
        };
        if matches!(object.kind, ObjKind::PkgName { .. }) {
            self.in_file_block(from, object);
        } else if matches!(object.kind, ObjKind::Label { .. }) {
            self.label(object);
        } else if self.package_level(object) {
            self.in_package_block(from, object);
        } else if matches!(
            object.kind,
            ObjKind::Var {
                kind: VarKind::Field,
                ..
            }
        ) {
            self.struct_field(from, object);
        } else if is_method(self.package.store, object) {
            method(self, from, object);
        } else if self.depth(object) >= 4 {
            self.lexical(from, object);
        } else {
            self.unbuilt = Some(Unbuilt::Odd);
        }
    }

    /// Whether `object` is of the scope of its package.
    fn package_level(&self, object: &Object) -> bool {
        package_level(self.package.store, object)
    }

    /// How many scopes are around `object`, its own included:
    /// gopls's `isLocal` holds from four on.
    fn depth(&self, object: &Object) -> usize {
        let scopes = &self.package.store.scopes;
        std::iter::successors(object.parent, |&scope| scopes.get(scope)?.parent()).count()
    }

    /// The scope of the package of the renaming.
    fn package_scope(&self) -> Option<ScopeId> {
        Some(self.package.store.packages.get(self.package.pkg)?.scope)
    }

    /// The object `name` stands for at `pos` from `scope` outwards.
    fn lookup(&self, scope: ScopeId, name: Option<Name>, pos: Pos) -> Option<(ScopeId, ObjId)> {
        gotypes::lookup_parent(self.package.store, scope, name?, pos)
    }

    /// gopls's `checkInFileBlock`, for the name of an import.
    fn in_file_block(&mut self, from: ObjId, object: &'a Object) {
        if self.to == "init" {
            let to = quote(self.to);
            self.errorf(
                object.pos,
                format!("{to} is not a valid imported package name"),
            );
        }
        let scope = self.package_scope();
        let prev = scope
            .zip(self.to_name)
            .and_then(|(scope, to)| self.package.store.scopes.lookup(scope, to));
        if let Some(prev) = prev {
            self.renaming(object, " would conflict");
            self.about(prev, "\twith this package member ", "");
            return;
        }
        self.lexical(from, object);
    }

    /// gopls's `checkInPackageBlock`, for an object of the scope of
    /// the package.
    fn in_package_block(&mut self, from: ObjId, object: &'a Object) {
        if let Some(&used) = uses(&self.package, from).first() {
            self.export(object, used);
        }
        if self.to == "init" {
            self.initializer(from, object);
        }
        let ours = object.pkg == Some(self.package.pkg);
        let clash = self.package.units.iter().filter(|_| ours).find_map(|unit| {
            let scope = unit.info.scope()?;
            let (found, prev) = self.lookup(scope, self.to_name, Pos::NONE)?;
            (found == scope).then_some(prev)
        });
        if let Some(prev) = clash {
            self.renaming(object, " would conflict");
            self.about(prev, "\twith this ", "");
            return;
        }
        self.lexical(from, object);
    }

    /// The conflict of renaming `object` of the package scope to
    /// `init`.
    fn initializer(&mut self, from: ObjId, object: &'a Object) {
        let kind = kind(self.package.store, object);
        if kind != "func" {
            let to = quote(self.to);
            self.errorf(
                object.pos,
                format!("you cannot have a {kind} at package level named {to}"),
            );
            return;
        }
        if let Some((unit, id)) = uses(&self.package, from).first().copied() {
            let (name, to) = (quote(self.name(object)), quote(self.to));
            self.errorf(
                object.pos,
                format!("renaming this func {name} to {to} would make it a package initializer"),
            );
            let pos = ident_pos(&self.package, unit, id);
            self.errorf(pos, "\tbut references to it exist".to_owned());
        }
    }

    /// gopls's `checkInLexicalScope`: no same-block, super-block or
    /// sub-block conflict, and the fields a type is embedded as.
    fn lexical(&mut self, from: ObjId, object: &'a Object) {
        let store = self.package.store;
        if let Some(block) = object.parent {
            let end = store
                .scopes
                .get(block)
                .map_or(Pos::NONE, gotypes::Scope::end);
            match self.lookup(block, self.to_name, end) {
                Some((found, to)) if found == block => {
                    self.renaming(object, "");
                    self.about(to, "\tconflicts with ", " in same block");
                    return;
                }
                Some((_, to)) => self.super_block(from, object, to),
                None => {}
            }
        }
        let shadowed = lexical(&self.package, from)
            .into_iter()
            .find_map(|(unit, id)| {
                let block = enclosing_scope(&self.package, unit, id)?;
                let pos = ident_pos(&self.package, unit, id);
                let from_block = self
                    .lookup(block, Some(object.name), pos)
                    .map(|(scope, _)| scope);
                let (to_block, to) = self.lookup(block, self.to_name, pos)?;
                self.deeper(Some(to_block), from_block).then_some((pos, to))
            });
        if let Some((pos, to)) = shadowed {
            self.renaming(object, "");
            self.errorf(
                pos,
                "\twould cause this reference to become shadowed".to_owned(),
            );
            self.about(to, "\tby this intervening ", " definition");
        }
        if object.kind == ObjKind::TypeName {
            let fields: Vec<ObjId> = uses(&self.package, from)
                .into_iter()
                .filter_map(|(unit, id)| self.package.units.get(unit)?.info.def(id)?.object())
                .collect();
            for field in fields {
                self.check(field);
            }
        }
    }

    /// The super-block check: whether a use of `to`, which the new
    /// name stands for in a scope around that of `object`, would see
    /// `from` instead.
    fn super_block(&mut self, from: ObjId, object: &'a Object, to: ObjId) {
        let shadowed = lexical(&self.package, to)
            .into_iter()
            .find_map(|(unit, id)| {
                let block = enclosing_scope(&self.package, unit, id)?;
                let pos = ident_pos(&self.package, unit, id);
                let (_, seen) = self.lookup(block, Some(object.name), pos)?;
                (seen == from).then_some(pos)
            });
        if let Some(pos) = shadowed {
            self.renaming(object, "");
            self.errorf(pos, "\twould shadow this reference".to_owned());
            self.about(to, "\tto the ", " declared here");
        }
    }

    /// Whether the scope `x` is deeper than `y`: gopls's `deeper`.
    fn deeper(&self, x: Option<ScopeId>, y: Option<ScopeId>) -> bool {
        let scopes = &self.package.store.scopes;
        let (mut x, mut y) = (x, y);
        loop {
            match (x, y) {
                (None, _) => return false,
                (Some(a), Some(b)) if a == b => return false,
                (Some(_), None) => return true,
                (Some(a), Some(b)) => {
                    x = scopes.get(a).and_then(gotypes::Scope::parent);
                    y = scopes.get(b).and_then(gotypes::Scope::parent);
                }
            }
        }
    }

    /// gopls's `checkLabel`.
    fn label(&mut self, object: &'a Object) {
        let prev = object
            .parent
            .zip(self.to_name)
            .and_then(|(scope, to)| self.package.store.scopes.lookup(scope, to));
        if let Some(prev) = prev.and_then(|prev| self.object(prev)) {
            let (name, to) = (quote(self.name(object)), quote(self.name(prev)));
            self.errorf(object.pos, format!("renaming this label {name} to {to}"));
            self.errorf(prev.pos, "\twould conflict with this one".to_owned());
        }
    }

    /// gopls's `checkStructField`.
    fn struct_field(&mut self, from: ObjId, object: &'a Object) {
        let Some(prev) = self.declared_field(object) else {
            return self.selections(from, object);
        };
        self.renaming(object, "");
        self.about(prev, "\twould conflict with this ", "");
    }

    /// At the declaration of the field `object`, if the package
    /// declares it: the field or method that the new name already
    /// names there, if any.
    fn declared_field(&self, object: &'a Object) -> Option<ObjId> {
        let (unit, local) = self.package.locate(object.pos)?;
        let unit = self.package.units.get(unit)?;
        let tree = unit.file.tree();
        let path = enclosing::path(tree, unit.file.src(), local, local).nodes;
        let mut outward = path
            .iter()
            .skip_while(|node| !matches!(node, Node::FieldList(_)));
        let (Some(_), Some(&Node::Expr(strukt))) = (outward.next(), outward.next()) else {
            return None;
        };
        let mut outward = outward
            .skip_while(|node| matches!(node, Node::Expr(x) if matches!(x.kind(), Expr::Paren(_))));
        let store = self.package.store;
        if let Some(Node::Spec(spec)) = outward.next()
            && let Spec::Type(spec) = spec.kind()
        {
            let named = unit
                .info
                .def(tree.get(spec).name)
                .and_then(gocheck::Declared::object);
            let typ = named.and_then(|named| self.object(named)?.typ)?;
            let wanted = (Some(self.package.pkg), self.to);
            let Lookup::Found { obj, index, .. } =
                gotypes::lookup_field_or_method(store, typ, true, wanted)
            else {
                return None;
            };
            return (index.as_slice().len() == 1).then_some(obj);
        }
        let under = unit
            .info
            .type_of(strukt)
            .and_then(|typed| gotypes::under(store, typed.typ))?;
        let Type::Struct(fields) = store.types.get(under) else {
            return None;
        };
        let fields = fields.fields.of(&store.types.pools().objs);
        fields.iter().copied().find(|&field| {
            self.object(field)
                .is_some_and(|field| self.name(field) == self.to)
        })
    }

    /// gopls's `checkSelections`: that every selection of the field
    /// `from` and of a field or method named as the new name selects
    /// what it did.
    pub(super) fn selections(&mut self, from: ObjId, object: &'a Object) {
        if let Some(&used) = uses(&self.package, from).first()
            && !self.export(object, used)
        {
            return;
        }
        let found = self
            .package
            .units
            .iter()
            .enumerate()
            .find_map(|(unit, file)| {
                let tree = file.file.tree();
                tree.ids::<gosyntax::ast::SelectorExpr>().find_map(|x| {
                    let (delta, obj) = self.clash(from, object, file.info.selection(x)?)?;
                    Some((delta, ident_pos(&self.package, unit, tree.get(x).sel), obj))
                })
            });
        if let Some((delta, at, obj)) = found {
            self.selection_conflict(object, delta, at, obj);
        }
    }

    /// How a renaming of `from`, the field `object`, would change
    /// `selection`: the difference of depths gopls's
    /// `selectionConflict` takes and the object it names, if it does.
    fn clash(&self, from: ObjId, object: &Object, selection: &Selection) -> Option<(isize, ObjId)> {
        let selects_from = selection.obj == from;
        let wanted = if selects_from {
            self.to
        } else if self
            .object(selection.obj)
            .is_some_and(|sel| self.name(sel) == self.to)
        {
            self.name(object)
        } else {
            return None;
        };
        let store = self.package.store;
        let Lookup::Found { obj, index, .. } =
            gotypes::lookup_field_or_method(store, selection.recv, true, (object.pkg, wanted))
        else {
            return None;
        };
        let depth = |path: &gotypes::Path| isize::try_from(path.as_slice().len()).unwrap_or(0);
        let delta = depth(&index) - depth(&selection.index);
        if delta > 0 {
            None
        } else if selects_from {
            Some((delta, obj))
        } else {
            (obj == from).then_some((-delta, selection.obj))
        }
    }

    /// gopls's `checkExport` at the use `used` of `object`: whether
    /// the new name leaves it named there, which an unexported name
    /// does not from another package. gopls takes the use from a Go
    /// map, this the first.
    fn export(&mut self, object: &'a Object, (unit, id): Use) -> bool {
        if is_exported(self.to) || object.pkg == Some(self.package.pkg) {
            return true;
        }
        let (name, to) = (quote(self.name(object)), quote(self.to));
        self.errorf(
            object.pos,
            format!("renaming {name} to {to} would make it unexported"),
        );
        let store = self.package.store;
        let path = store
            .packages
            .get(self.package.pkg)
            .map_or("", |pkg| store.names.get(pkg.path));
        self.errorf(
            ident_pos(&self.package, unit, id),
            format!(
                "\tbreaking references from packages such as {}",
                quote(path)
            ),
        );
        false
    }

    /// gopls's `selectionConflict`.
    fn selection_conflict(&mut self, object: &'a Object, delta: isize, at: Pos, obj: ObjId) {
        self.renaming(object, "");
        let (here, there) = match delta {
            ..0 => (
                "\twould change the referent of this selection",
                "\tof this ",
            ),
            0 => ("\twould make this reference ambiguous", "\twith this "),
            1.. => ("\twould shadow this selection", "\tof the "),
        };
        self.errorf(at, here.to_owned());
        self.about(obj, there, if delta > 0 { " declared here" } else { "" });
    }

    /// Notes a line about the object `obj`, with the words `before`
    /// and `after` its kind, if it has a place.
    pub(super) fn about(&mut self, obj: ObjId, before: &str, after: &str) {
        if let Some(obj) = self.object(obj) {
            let kind = kind(self.package.store, obj);
            self.errorf(obj.pos, format!("{before}{kind}{after}"));
        }
    }

    /// Whether `obj`, or what it was instantiated from, is renamed:
    /// gopls's `containsOrigin`.
    pub(super) fn renames(&self, obj: ObjId) -> bool {
        self.objects.contains(&obj) || self.objects.contains(&origin(self.package.store, obj))
    }
}
