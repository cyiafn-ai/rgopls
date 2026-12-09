//! Runs a program of types as the recorder's `run` does.

use recorded::unescape;

use std::collections::HashMap;

use super::{generic, words};
use crate::{
    Array, Basic, Chan, ChanDir, CtxId, Len, Map, ObjId, ObjKind, PkgId, Store, Type, TypeId,
    new_context, new_package,
};

/// What a program has on its stack.
#[derive(Clone, Copy)]
pub enum Item {
    /// A type, or the type that is none.
    Type(Option<TypeId>),
    /// An object.
    Obj(ObjId),
}

/// A type or a package that a word may leave out.
pub struct Maybe<T>(pub Option<T>);

/// The state of a program.
pub struct Machine {
    /// Where everything is made.
    pub store: Store,
    /// The packages a word names by number, after no package.
    pub pkgs: [PkgId; 5],
    /// The stack.
    pub stack: Vec<Item>,
    /// What a word kept by number.
    pub kept: HashMap<usize, Item>,
    /// The contexts a word names by number, after no context.
    pub ctxts: [Option<CtxId>; 4],
}

/// A word, split at its colons.
pub struct Word<'a>(pub Vec<&'a str>);

impl Word<'_> {
    /// The text of the part `at`.
    pub fn text(&self, at: usize) -> Option<String> {
        String::from_utf8(unescape(self.0.get(at)?)?).ok()
    }

    /// The number that the part `at` is.
    pub fn number(&self, at: usize) -> Option<i64> {
        self.0.get(at)?.parse().ok()
    }

    /// The count that the part `at` is.
    pub fn count(&self, at: usize) -> Option<usize> {
        self.0.get(at)?.parse().ok()
    }

    /// Whether the part `at` is 1.
    pub fn flag(&self, at: usize) -> bool {
        self.0.get(at) == Some(&"1")
    }
}

impl Machine {
    /// A machine with the packages of the recorder.
    pub fn new() -> Self {
        let mut store = Store::new();
        let pkgs = [
            new_package(&mut store, "example.com/a", "a"),
            new_package(&mut store, "example.com/long/b", "b"),
            new_package(&mut store, "", "c"),
            new_package(&mut store, "sync/atomic", "atomic"),
            new_package(&mut store, "internal/runtime/atomic", "atomic"),
        ];
        let mut ctxts = [None; 4];
        for ctxt in ctxts.iter_mut().skip(1) {
            *ctxt = new_context(&mut store);
        }
        Self {
            store,
            pkgs,
            stack: Vec::new(),
            kept: HashMap::new(),
            ctxts,
        }
    }

    /// The package that the part `at` of `word` numbers: 0 is none.
    pub fn pkg(&self, word: &Word<'_>, at: usize) -> Option<Maybe<PkgId>> {
        let number = word.count(at)?;
        if number == 0 {
            return Some(Maybe(None));
        }
        Some(Maybe(Some(*self.pkgs.get(number - 1)?)))
    }

    /// Takes the type on top, which may be none.
    pub fn typ(&mut self) -> Option<Maybe<TypeId>> {
        match self.stack.pop()? {
            Item::Type(typ) => Some(Maybe(typ)),
            Item::Obj(_) => None,
        }
    }

    /// Takes the type on top.
    pub fn some_type(&mut self) -> Option<TypeId> {
        self.typ()?.0
    }

    /// Takes the object on top.
    pub fn obj(&mut self) -> Option<ObjId> {
        match self.stack.pop()? {
            Item::Obj(obj) => Some(obj),
            Item::Type(_) => None,
        }
    }

    /// Takes the object on top if it is of the kind `wanted` asks for.
    pub fn obj_of(&mut self, wanted: fn(ObjKind) -> bool) -> Option<ObjId> {
        let obj = self.obj()?;
        wanted(self.store.objects.get(obj)?.kind).then_some(obj)
    }

    /// Takes `count` objects of one kind, in the order they were pushed.
    pub fn objs(&mut self, count: usize, wanted: fn(ObjKind) -> bool) -> Option<Vec<ObjId>> {
        let mut list = (0..count)
            .map(|_| self.obj_of(wanted))
            .collect::<Option<Vec<_>>>()?;
        list.reverse();
        Some(list)
    }

    /// Takes `count` types, in the order they were pushed.
    pub fn types(&mut self, count: usize) -> Option<Vec<TypeId>> {
        let mut list = (0..count)
            .map(|_| self.some_type())
            .collect::<Option<Vec<_>>>()?;
        list.reverse();
        Some(list)
    }

    /// Takes `count` type parameters, in the order they were pushed.
    pub fn tparams(&mut self, count: usize) -> Option<Vec<TypeId>> {
        let list = self.types(count)?;
        let is_param = |&typ: &TypeId| matches!(self.store.types.get(typ), Type::TypeParam(_));
        list.iter().all(is_param).then_some(list)
    }

    /// The node of `typ`.
    pub fn node(&self, typ: TypeId) -> Type {
        self.store.types.get(typ)
    }

    /// Runs a program. The answer is what it leaves on top of the stack,
    /// or nothing where Go panics.
    pub fn run(&mut self, program: &str) -> Option<Item> {
        for word in program.split(' ') {
            let word = Word(word.split(':').collect());
            let item = self.step(&word)?;
            self.stack.push(item);
        }
        self.stack.pop()
    }

    /// The type that `program` leaves on top.
    pub fn made(&mut self, program: &str) -> TypeId {
        let Some(Item::Type(Some(typ))) = self.run(program) else {
            panic!("{program} makes no type");
        };
        typ
    }

    /// Runs one word. `None` is where Go panics.
    fn step(&mut self, word: &Word<'_>) -> Option<Item> {
        let name = *word.0.first()?;
        let typ = |typ| Item::Type(Some(typ));
        match name {
            "basic" | "univ" | "univobj" | "unsafeobj" | "niltype" | "dup" | "pick" => {
                self.leaf(name, word)
            }
            "array" | "slice" | "pointer" | "map" | "chan" => self.plain(name, word).map(typ),
            "struct" => words::strukt(self, word).map(typ),
            "tuple" => words::tuple(self, word).map(typ),
            "sig" => words::signature(self, word).map(typ),
            "iface" => words::interface(self, word).map(typ),
            "union" => words::union(self, word).map(typ),
            "var" | "param" | "field" | "const" | "pkgname" | "label" | "tname" | "func" => {
                words::object(self, name, word).map(Item::Obj)
            }
            "named" | "setunder" | "addmethod" | "tparam" | "setconstraint" | "alias" | "under" => {
                words::declared(self, name, word).map(typ)
            }
            "implicit" | "settparams" => words::marked(self, name, word),
            "keep" | "load" | "inst" | "method" => generic::word(self, name, word),
            _ => words::other(self, name, word),
        }
    }

    /// The words that take nothing from the stack, or only look at it.
    fn leaf(&self, name: &str, word: &Word<'_>) -> Option<Item> {
        let store = &self.store;
        let lookup = |scope| {
            let name = store.names.find(&word.text(1)?)?;
            store.scopes.lookup(scope, name)
        };
        let unsafe_scope = store.packages.get(store.universe.unsafe_pkg)?.scope;
        match name {
            "basic" => {
                let basic = Basic::ALL.get(word.count(1)?)?;
                Some(Item::Type(Some(basic.id())))
            }
            "univ" => {
                let object = store.objects.get(lookup(store.universe.scope)?)?;
                Some(Item::Type(object.typ))
            }
            "univobj" => lookup(store.universe.scope).map(Item::Obj),
            "unsafeobj" => lookup(unsafe_scope).map(Item::Obj),
            "niltype" => Some(Item::Type(None)),
            "dup" => self.stack.last().copied(),
            _ => {
                let depth = word.count(1)?;
                let at = self.stack.len().checked_sub(depth + 1)?;
                self.stack.get(at).copied()
            }
        }
    }

    /// The words that make a type of one or two other types.
    fn plain(&mut self, name: &str, word: &Word<'_>) -> Option<TypeId> {
        let elem = self.some_type()?;
        let typ = match name {
            "array" => {
                let len = Len::new(word.number(1)?);
                Type::Array(Array { elem, len })
            }
            "slice" => Type::Slice(elem),
            "pointer" => Type::Pointer(elem),
            "map" => {
                let key = self.some_type()?;
                Type::Map(Map { key, elem })
            }
            _ => {
                let dirs = [ChanDir::SendRecv, ChanDir::SendOnly, ChanDir::RecvOnly];
                let dir = *dirs.get(word.count(1)?)?;
                Type::Chan(Chan { dir, elem })
            }
        };
        Some(self.store.types.push(typ))
    }
}
