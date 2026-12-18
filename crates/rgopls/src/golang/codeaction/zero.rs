//! The text of a value for a field of a struct literal that gopls
//! fills: gopls's `populateValue` with x/tools' `ZeroExpr` and
//! `TypeExpr`, written as the text Go's printer gives the trees they
//! make, which have no places.

use gotypes::{
    Basic, ChanDir, Info, List, ObjId, PkgId, Spelling, Store, Type, TypeId, path, type_set,
    type_string, unalias, under,
};

/// What writes types and values as a file of a package spells them.
#[derive(Clone, Copy)]
pub(super) struct Speller<'a> {
    /// The types.
    pub store: &'a Store,
    /// The package of the file.
    pub pkg: PkgId,
    /// The imports of the file that have a name of their own: the path
    /// and the name.
    pub renamed: &'a [(String, String)],
}

impl Speller<'_> {
    /// x/tools' `FileQualifier` for the package of the path `pkgpath`
    /// and the name `name`, which is not the package of the file.
    fn qualifier<'n>(&'n self, pkgpath: &str, name: &'n str) -> &'n str {
        match self.renamed.iter().rev().find(|(path, _)| path == pkgpath) {
            Some((_, renamed)) if renamed == "." => "",
            Some((_, renamed)) => renamed,
            None => name,
        }
    }

    /// The qualifier of the package `pkg`: nothing for the package of
    /// the file.
    fn qualifier_of(&self, pkg: Option<PkgId>) -> &str {
        let Some(pkg) = pkg.filter(|&pkg| pkg != self.pkg) else {
            return "";
        };
        let name = self
            .store
            .packages
            .get(pkg)
            .map_or("", |package| self.store.names.get(package.name));
        self.qualifier(path(self.store, pkg), name)
    }

    /// Appends the name of the object `obj` with its qualifier.
    fn name(&self, out: &mut String, obj: ObjId) {
        let Some(object) = self.store.objects.get(obj) else {
            return;
        };
        let qualifier = self.qualifier_of(object.pkg);
        if !qualifier.is_empty() {
            out.push_str(qualifier);
            out.push('.');
        }
        out.push_str(self.store.names.get(object.name));
    }

    /// Appends the types of `list`, each after `", "` but the first.
    fn type_list(&self, out: &mut String, list: &[TypeId]) {
        for (at, &typ) in list.iter().enumerate() {
            if at > 0 {
                out.push_str(", ");
            }
            self.type_expr(out, typ);
        }
    }

    /// Appends `typ` as x/tools' `TypeExpr` writes it.
    pub fn type_expr(&self, out: &mut String, typ: TypeId) {
        let store = self.store;
        match store.types.get(typ) {
            Type::Basic(Basic::UnsafePointer) => {
                out.push_str(self.qualifier("unsafe", "unsafe"));
                out.push_str(".Pointer");
            }
            Type::Basic(basic) => out.push_str(basic.name()),
            Type::Pointer(elem) => {
                out.push('*');
                self.type_expr(out, elem);
            }
            Type::Array(array) => {
                out.push('[');
                out.push_str(&array.len.get().to_string());
                out.push(']');
                self.type_expr(out, array.elem);
            }
            Type::Slice(elem) => {
                out.push_str("[]");
                self.type_expr(out, elem);
            }
            Type::Map(map) => {
                out.push_str("map[");
                self.type_expr(out, map.key);
                out.push(']');
                self.type_expr(out, map.elem);
            }
            Type::Chan(chan) => {
                out.push_str(chan_prefix(chan.dir));
                self.type_expr(out, chan.elem);
            }
            Type::Signature(at) => {
                out.push_str("func");
                self.signature(out, store.types.signature(at));
            }
            Type::TypeParam(param) => self.name(out, param.obj),
            Type::Named(at) => {
                let Some(named) = store.types.named(at) else {
                    return;
                };
                self.name(out, named.obj);
                let instance = named.inst.and_then(|inst| store.instances.get(inst));
                let targs = instance.map_or(List::EMPTY, |instance| instance.targs);
                self.type_args(out, targs.of(&store.types.pools().types));
            }
            Type::Alias(at) => {
                let Some(alias) = store.types.alias(at) else {
                    return;
                };
                self.name(out, alias.obj);
                self.type_args(out, alias.targs.of(&store.types.pools().types));
            }
            Type::Struct(_) | Type::Interface(_) | Type::Tuple(_) | Type::Union(_) => {
                let spelling = Spelling::file(self.pkg, self.renamed);
                out.push_str(&type_string(store, Some(typ), spelling));
            }
        }
    }

    /// Appends the type arguments `targs` in brackets, if there are
    /// any.
    fn type_args(&self, out: &mut String, targs: &[TypeId]) {
        if targs.is_empty() {
            return;
        }
        out.push('[');
        self.type_list(out, targs);
        out.push(']');
    }

    /// The variables of the tuple `tuple`.
    fn vars(&self, tuple: Option<TypeId>) -> &[ObjId] {
        let store = self.store;
        match tuple.map(|tuple| store.types.get(tuple)) {
            Some(Type::Tuple(vars)) => vars.of(&store.types.pools().objs),
            _ => List::EMPTY.of(&store.types.pools().objs),
        }
    }

    /// Appends the parameters and results of `signature` as Go's
    /// printer writes the `FuncType` that `TypeExpr` makes: named
    /// parameters, results without names.
    fn signature(&self, out: &mut String, signature: gotypes::Signature) {
        let store = self.store;
        let params = self.vars(signature.params);
        out.push('(');
        for (at, &param) in params.iter().enumerate() {
            if at > 0 {
                out.push_str(", ");
            }
            let Some(object) = store.objects.get(param) else {
                continue;
            };
            let name = store.names.get(object.name);
            if !name.is_empty() {
                out.push_str(name);
                out.push(' ');
            }
            let Some(typ) = object.typ else {
                continue;
            };
            if let Type::Slice(elem) = store.types.get(typ)
                && signature.variadic
                && at + 1 == params.len()
            {
                out.push_str("...");
                self.type_expr(out, elem);
            } else {
                self.type_expr(out, typ);
            }
        }
        out.push(')');
        let results: Vec<TypeId> = self
            .vars(signature.results)
            .iter()
            .filter_map(|&result| store.objects.get(result)?.typ)
            .collect();
        match results.as_slice() {
            [] => {}
            [one] => {
                out.push(' ');
                self.type_expr(out, *one);
            }
            many => {
                out.push_str(" (");
                self.type_list(out, many);
                out.push(')');
            }
        }
    }

    /// Appends the zero value of `typ` as x/tools' `ZeroExpr` writes
    /// it, and whether it is valid.
    pub fn zero(&self, out: &mut String, typ: TypeId) -> bool {
        let store = self.store;
        match store.types.get(typ) {
            Type::Basic(basic) => zero_basic(out, basic),
            Type::Pointer(_)
            | Type::Slice(_)
            | Type::Chan(_)
            | Type::Map(_)
            | Type::Signature(_) => {
                out.push_str("nil");
                true
            }
            Type::Interface(_) => {
                if type_set(store, typ).is_some_and(gotypes::TypeSet::is_method_set) {
                    out.push_str("nil");
                    true
                } else {
                    out.push_str("\"invalid\"");
                    false
                }
            }
            Type::Named(_) | Type::Alias(_) => {
                let Some(underlying) = under(store, typ) else {
                    return false;
                };
                if matches!(
                    store.types.get(underlying),
                    Type::Struct(_) | Type::Array(_)
                ) {
                    self.composite(out, typ);
                    return true;
                }
                if let Type::Alias(_) = store.types.get(typ) {
                    self.zero(out, unalias(store, typ))
                } else {
                    self.zero(out, underlying)
                }
            }
            Type::Array(_) | Type::Struct(_) => {
                self.composite(out, typ);
                true
            }
            Type::TypeParam(param) => {
                out.push_str("*new(");
                out.push_str(gotypes::name(store, param.obj));
                out.push(')');
                true
            }
            Type::Tuple(_) | Type::Union(_) => false,
        }
    }

    /// Appends `T{}` for the type `typ`.
    fn composite(&self, out: &mut String, typ: TypeId) {
        self.type_expr(out, typ);
        out.push_str("{}");
    }

    /// Appends the value gopls fills a field of the type `typ` with,
    /// as its `populateValue` writes it, and whether there is one.
    pub fn value(&self, out: &mut String, typ: TypeId) -> bool {
        let store = self.store;
        match store.types.get(typ) {
            Type::TypeParam(_) | Type::Interface(_) | Type::Struct(_) | Type::Basic(_) => {
                self.zero(out, typ)
            }
            Type::Named(_) | Type::Alias(_) => {
                let underlying = under(store, typ).map(|under| store.types.get(under));
                if matches!(underlying, Some(Type::Map(_) | Type::Slice(_))) {
                    self.composite(out, typ);
                    true
                } else {
                    self.zero(out, typ)
                }
            }
            Type::Map(_) | Type::Slice(_) | Type::Array(_) => {
                self.composite(out, typ);
                true
            }
            Type::Chan(_) => {
                out.push_str("make(");
                self.type_expr(out, typ);
                out.push(')');
                true
            }
            Type::Signature(_) => {
                self.type_expr(out, typ);
                out.push_str(" {\n\tpanic(\"TODO\")\n}");
                true
            }
            Type::Pointer(elem) => self.pointer(out, elem),
            Type::Tuple(_) | Type::Union(_) => false,
        }
    }

    /// Appends the value of a field of the pointer type `*elem`.
    fn pointer(&self, out: &mut String, elem: TypeId) -> bool {
        let store = self.store;
        let base = unalias(store, elem);
        let underlying = under(store, base).map(|under| store.types.get(under));
        match underlying {
            Some(Type::Struct(_) | Type::Array(_) | Type::Slice(_) | Type::Map(_)) => {
                let mut value = String::new();
                if !self.value(&mut value, elem) {
                    return false;
                }
                out.push('&');
                out.push_str(&value);
                return true;
            }
            Some(Type::Interface(_)) if !matches!(store.types.get(base), Type::TypeParam(_)) => {
                return self.zero(out, elem);
            }
            _ => {}
        }
        if !self.zero(&mut String::new(), elem) {
            return false;
        }
        out.push_str("new(");
        self.type_expr(out, elem);
        out.push(')');
        true
    }
}

/// What a channel type of the direction `dir` starts with.
const fn chan_prefix(dir: ChanDir) -> &'static str {
    match dir {
        ChanDir::SendRecv => "chan ",
        ChanDir::SendOnly => "chan<- ",
        ChanDir::RecvOnly => "<-chan ",
    }
}

/// Appends the zero value of the basic type `basic`, and whether it
/// is valid.
fn zero_basic(out: &mut String, basic: Basic) -> bool {
    let info = basic.info();
    if info.any(Info::BOOLEAN) {
        out.push_str("false");
    } else if info.any(Info::NUMERIC) {
        out.push('0');
    } else if info.any(Info::STRING) {
        out.push_str("\"\"");
    } else if matches!(basic, Basic::UnsafePointer | Basic::UntypedNil) {
        out.push_str("nil");
    } else {
        out.push_str("\"invalid\"");
        return false;
    }
    true
}
