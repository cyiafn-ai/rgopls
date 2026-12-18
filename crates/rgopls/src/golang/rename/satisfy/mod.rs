//! The pairs of types of a package where one must satisfy the other,
//! an interface: x/tools' `refactor/satisfy`, which gopls's check of
//! a renamed method asks. Like Go, this reads every assignment,
//! call, literal, comparison, send, return and assertion of the
//! package for the types on both sides.

mod literals;
mod stmts;
mod types;

use std::collections::{HashMap, HashSet};

use gocheck::{FileInfo, Mode};
use gosyntax::ast::{
    BinaryExpr, CallExpr, Expr, ExprId, Id, Ident, IndexExpr, List, Tree, TypeAssertExpr, unparen,
};
use gosyntax::token::Token;
use gotypes::{
    Basic, Builtin, ObjKind, SelectionKind, Store, Type, TypeId, identical, is_interface,
    method_set,
};

use self::stmts::block;
use self::types::{tuple_types, under_term};
use super::Package;
use crate::golang::assign::assignable;

/// That the type `rhs` does and must satisfy the interface `lhs`:
/// x/tools' `satisfy.Constraint`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Constraint {
    /// The interface.
    pub lhs: TypeId,
    /// The type that satisfies it.
    pub rhs: TypeId,
}

/// The constraints of `package`, each once, in the order they are
/// found: x/tools' `Finder.Find` over every file.
#[must_use]
pub fn constraints(package: &Package<'_>) -> Vec<Constraint> {
    let mut found = Found {
        list: Vec::new(),
        seen: HashSet::new(),
        methods: HashMap::new(),
    };
    for unit in package.units {
        let mut finder = Finder {
            store: package.store,
            tree: unit.file.tree(),
            src: unit.file.src(),
            info: unit.info,
            sig: None,
            found: &mut found,
        };
        stmts::file(&mut finder);
    }
    found.list
}

/// An identifier that an expression is or selects, and whether it
/// selects it.
type Named = (Id<Ident>, bool);

/// What the search has found so far, across the files.
struct Found {
    list: Vec<Constraint>,
    seen: HashSet<Constraint>,
    /// Whether each type asked about has methods.
    methods: HashMap<TypeId, bool>,
}

/// The search in one file: x/tools' `Finder` with its state.
struct Finder<'a, 'f> {
    pub(super) store: &'a Store,
    pub(super) tree: &'a Tree,
    /// The text the tree was parsed from.
    src: &'a [u8],
    pub(super) info: &'a FileInfo,
    /// The signature of the function whose body is read.
    pub(super) sig: Option<TypeId>,
    found: &'f mut Found,
}

impl Finder<'_, '_> {
    /// The text of the file.
    pub(super) const fn src(&self) -> &[u8] {
        self.src
    }

    /// The type of the expression `x`, if one is recorded.
    pub(super) fn recorded(&self, x: ExprId) -> Option<TypeId> {
        Some(self.info.type_of(x)?.typ)
    }

    /// The `i`th type of the tuple `tuple`, or the invalid type.
    pub(super) fn extract(&self, tuple: TypeId, i: usize) -> TypeId {
        let types = tuple_types(self.store, Some(tuple));
        types.get(i).copied().unwrap_or(Basic::Invalid.id())
    }

    /// Records that `rhs` goes where `lhs` is wanted, if `lhs` is an
    /// interface and both have methods: x/tools' `assign`.
    pub(super) fn assign(&mut self, lhs: TypeId, rhs: TypeId) {
        let store = self.store;
        if identical(store, lhs, rhs) || !is_interface(store, lhs) {
            return;
        }
        if !self.has_methods(lhs) || !self.has_methods(rhs) {
            return;
        }
        let constraint = Constraint { lhs, rhs };
        if self.found.seen.insert(constraint) {
            self.found.list.push(constraint);
        }
    }

    /// Whether the method set of `typ` is not empty.
    fn has_methods(&mut self, typ: TypeId) -> bool {
        let store = self.store;
        *self
            .found
            .methods
            .entry(typ)
            .or_insert_with(|| !method_set(store, typ).selections().is_empty())
    }

    /// x/tools' `typeAssert`, for `x.(T)` where `x` has the interface
    /// type `iface`.
    pub(super) fn type_assert(&mut self, iface: TypeId, typ: TypeId) {
        if assignable(self.store, typ, iface) {
            self.assign(iface, typ);
        }
    }

    /// x/tools' `compare`, for `x == y`.
    pub(super) fn compare(&mut self, x: TypeId, y: TypeId) {
        if assignable(self.store, x, y) {
            self.assign(y, x);
        } else if assignable(self.store, y, x) {
            self.assign(x, y);
        }
    }

    /// x/tools' `exprN`: an expression that gives several values.
    pub(super) fn expr_n(&mut self, x: ExprId) -> TypeId {
        let tuple = self
            .recorded(x)
            .filter(|&typ| matches!(self.store.types.get(typ), Type::Tuple(_)));
        let kind = x.kind();
        if let Expr::Paren(paren) = kind {
            return self.expr_n(self.tree.get(paren).x);
        }
        if let Expr::Call(call) = kind {
            let fun = self.expr(self.tree.get(call).fun);
            if let Some(sig) = self.signature_of(fun) {
                self.call(sig, self.tree.get(call).args);
            }
        } else if let Expr::Index(index) = kind {
            let index = self.tree.get(index);
            let x = self.expr(index.x);
            let key = self.expr(index.index);
            if let Some(map_key) = self.map_key(x) {
                self.assign(key, map_key);
            }
        } else if let Expr::TypeAssert(assert) = kind {
            let x = self.expr(self.tree.get(assert).x);
            if let Some(&first) = tuple_types(self.store, tuple).first() {
                self.type_assert(x, first);
            }
        } else if let Expr::Unary(unary) = kind {
            self.expr(self.tree.get(unary).x);
        }
        tuple.unwrap_or(Basic::Invalid.id())
    }

    /// The signature under a term of `typ`, if one is.
    fn signature_of(&self, typ: TypeId) -> Option<TypeId> {
        under_term(self.store, typ, |under| matches!(under, Type::Signature(_)))
    }

    /// The key type of a map under a term of `typ`, if one is.
    fn map_key(&self, typ: TypeId) -> Option<TypeId> {
        let map = under_term(self.store, typ, |under| matches!(under, Type::Map(_)))?;
        let Type::Map(map) = self.store.types.get(map) else {
            return None;
        };
        Some(map.key)
    }

    /// The parameter types of the signature `sig` and whether it is
    /// variadic.
    fn params(&self, sig: TypeId) -> (Vec<TypeId>, bool) {
        let Type::Signature(at) = self.store.types.get(sig) else {
            return (Vec::new(), false);
        };
        let sig = self.store.types.signature(at);
        (tuple_types(self.store, sig.params), sig.variadic)
    }

    /// x/tools' `call`: each argument goes to its parameter. Go's
    /// check for an argument that is an `Ellipsis` never holds, since
    /// the parser keeps `...` in the call, so neither does this.
    fn call(&mut self, sig: TypeId, args: List<ExprId>) {
        let args = self.tree.list(args);
        let Some(&first) = args.first() else {
            return;
        };
        let tuple = self
            .recorded(first)
            .filter(|&typ| matches!(self.store.types.get(typ), Type::Tuple(_)));
        let actual = if tuple.is_some() {
            self.expr(first);
            tuple_types(self.store, tuple)
        } else {
            args.iter().map(|&arg| self.expr(arg)).collect()
        };
        let (params, variadic) = self.params(sig);
        let normal = if variadic {
            params.len().saturating_sub(1)
        } else {
            actual.len()
        };
        for (&param, &arg) in params.iter().zip(&actual).take(normal) {
            self.assign(param, arg);
        }
        if !variadic {
            return;
        }
        let last = params.last().map(|&last| self.store.types.get(last));
        let Some(Type::Slice(elem)) = last else {
            return;
        };
        for &arg in actual.iter().skip(normal) {
            self.assign(elem, arg);
        }
    }

    /// x/tools' `builtin`: the arguments of a call of a built-in with
    /// the signature `sig`.
    fn builtin(&mut self, builtin: Builtin, sig: TypeId, call: CallExpr) {
        let args = self.tree.list(call.args);
        if matches!(builtin, Builtin::Make | Builtin::New) {
            // The first argument may be a type, which is not read.
            let read: Vec<ExprId> = args
                .iter()
                .enumerate()
                .filter(|&(i, &arg)| i != 0 || !self.is_type(arg))
                .map(|(_, &arg)| arg)
                .collect();
            for arg in read {
                self.expr(arg);
            }
        } else if builtin == Builtin::Append {
            self.append(args);
        } else if builtin == Builtin::Delete {
            let map = args.first().map(|&map| self.expr(map));
            let key = args.get(1).map(|&key| self.expr(key));
            if let (Some(map), Some(key)) = (map, key)
                && let Some(map_key) = self.map_key(map)
            {
                self.assign(map_key, key);
            }
        } else {
            self.call(sig, call.args);
        }
    }

    /// Whether `x` is a type.
    fn is_type(&self, x: ExprId) -> bool {
        self.info
            .type_of(x)
            .is_some_and(|tv| tv.mode == Mode::TypeExpr)
    }

    /// The arguments of a call of `append`, each an element of the
    /// slice that is the first.
    fn append(&mut self, args: &[ExprId]) {
        let Some(&first) = args.first() else {
            return;
        };
        let slice = self.expr(first);
        let elem = under_term(self.store, slice, |under| matches!(under, Type::Slice(_)));
        let Some(Type::Slice(elem)) = elem.map(|slice| self.store.types.get(slice)) else {
            return;
        };
        for &arg in args.iter().skip(1) {
            let typ = self.expr(arg);
            self.assign(elem, typ);
        }
    }

    /// x/tools' `expr`: an expression that is no type and defines no
    /// name, with its type.
    pub(super) fn expr(&mut self, x: ExprId) -> TypeId {
        let recorded = self.info.type_of(x);
        if let Some(tv) = recorded.filter(|tv| tv.value.is_some()) {
            return tv.typ;
        }
        let typ = recorded.map_or(Basic::Invalid.id(), |tv| tv.typ);
        let kind = x.kind();
        if let Expr::Ident(id) = kind {
            return self.used(id);
        }
        if let Expr::Selector(selector) = kind {
            let sel = self.tree.get(selector);
            let Some(selection) = self.info.selection(selector) else {
                return self.used(sel.sel);
            };
            if selection.kind != SelectionKind::MethodExpr {
                self.expr(sel.x);
            }
        } else {
            self.walk(kind, typ);
        }
        typ
    }

    /// The type of the object that `id` uses, or the invalid type.
    fn used(&self, id: Id<Ident>) -> TypeId {
        let used = self
            .info
            .use_of(id)
            .and_then(|obj| self.store.objects.get(obj));
        used.and_then(|obj| obj.typ).unwrap_or(Basic::Invalid.id())
    }

    /// The rest of x/tools' `expr` for an expression of the kind
    /// `kind` with the type `typ`: what is inside it.
    fn walk(&mut self, kind: Expr, typ: TypeId) {
        match kind {
            Expr::Ellipsis(ellipsis) => {
                if let Some(elt) = self.tree.get(ellipsis).elt {
                    self.expr(elt);
                }
            }
            Expr::FuncLit(lit) => {
                let saved = self.sig.replace(typ);
                block(self, self.tree.get(lit).body);
                self.sig = saved;
            }
            Expr::CompositeLit(lit) => literals::composite(self, typ, self.tree.get(lit)),
            Expr::Paren(paren) => {
                self.expr(self.tree.get(paren).x);
            }
            Expr::Index(index) => self.index(self.tree.get(index)),
            Expr::Slice(slice) => {
                let slice = self.tree.get(slice);
                for part in [Some(slice.x), slice.low, slice.high, slice.max]
                    .into_iter()
                    .flatten()
                {
                    self.expr(part);
                }
            }
            Expr::TypeAssert(assert) => self.assertion(self.tree.get(assert)),
            Expr::Call(call) => self.call_expr(self.tree.get(call)),
            Expr::Star(star) => {
                self.expr(self.tree.get(star).x);
            }
            Expr::Unary(unary) => {
                self.expr(self.tree.get(unary).x);
            }
            Expr::Binary(binary) => self.binary(self.tree.get(binary)),
            Expr::KeyValue(kv) => {
                let kv = self.tree.get(kv);
                self.expr(kv.key);
                self.expr(kv.value);
            }
            Expr::Bad(_)
            | Expr::Ident(_)
            | Expr::BasicLit(_)
            | Expr::Selector(_)
            | Expr::IndexList(_)
            | Expr::ArrayType(_)
            | Expr::StructType(_)
            | Expr::FuncType(_)
            | Expr::InterfaceType(_)
            | Expr::MapType(_)
            | Expr::ChanType(_) => {}
        }
    }

    /// `x.(T)`.
    fn assertion(&mut self, assert: TypeAssertExpr) {
        let x = self.expr(assert.x);
        if let Some(asserted) = assert.ty.and_then(|ty| self.recorded(ty)) {
            self.type_assert(x, asserted);
        }
    }

    /// `x op y`, where `==` and `!=` compare.
    fn binary(&mut self, binary: BinaryExpr) {
        let (x, y) = (self.expr(binary.x), self.expr(binary.y));
        if binary.op == Token::Eql || binary.op == Token::Neq {
            self.compare(x, y);
        }
    }

    /// `x[i]`, unless `x` is a generic function or type with its type
    /// arguments.
    fn index(&mut self, index: IndexExpr) {
        let name = self.named(index.x);
        if name.is_some_and(|(name, _)| self.info.instance(name).is_some()) {
            return;
        }
        let x = self.expr(index.x);
        let key = self.expr(index.index);
        if let Some(map_key) = self.map_key(x) {
            self.assign(map_key, key);
        }
    }

    /// The identifier that `x` is or selects, and whether it selects
    /// it.
    fn named(&self, x: ExprId) -> Option<Named> {
        if let Expr::Selector(selector) = x.kind() {
            return Some((self.tree.get(selector).sel, true));
        }
        let Expr::Ident(id) = x.kind() else {
            return None;
        };
        Some((id, false))
    }

    /// A call: a conversion, a built-in or an ordinary call.
    fn call_expr(&mut self, call: CallExpr) {
        let fun = self.info.type_of(call.fun);
        if let Some(fun) = fun.filter(|tv| tv.mode == Mode::TypeExpr) {
            let arg = self.tree.list(call.args).first().map(|&arg| self.expr(arg));
            self.assign(fun.typ, arg.unwrap_or(Basic::Invalid.id()));
            return;
        }
        let name = self.named(unparen(self.tree, call.fun));
        let builtin = name.and_then(|(id, selected)| {
            let obj = self.store.objects.get(self.info.use_of(id)?)?;
            let ObjKind::Builtin(builtin) = obj.kind else {
                return None;
            };
            // Go takes the signature of a call of package `unsafe`
            // from the callee, and of a built-in from its name.
            let callee = if selected { call.fun } else { ExprId::from(id) };
            Some((builtin, selected, self.recorded(callee)?))
        });
        if let Some((builtin, selected, sig)) = builtin {
            if selected {
                self.call(sig, call.args);
            } else {
                self.builtin(builtin, sig, call);
            }
            return;
        }
        let fun = self.expr(call.fun);
        if let Some(sig) = self.signature_of(fun) {
            self.call(sig, call.args);
        }
    }
}
