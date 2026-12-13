//! What the checker learns about the nodes of a file: Go's `types.Info`,
//! in one table per file with a row for each node.

use std::collections::HashMap;

use goconstant::Value;
use gosyntax::ast::{
    ExprId, Field, FuncType, Id, Ident, ImportSpec, SelectorExpr, Slots, StmtId, Stored, Tree,
    TypeSpec,
};
use gotypes::{BuildMix, List, ObjId, ScopeId, Selection, TypeId};

use crate::operand::Mode;

/// Notes `value` for the node `id` of `tree` in `slots`, which get
/// room for every node of the kind with the first value.
fn note<N: Stored, T: Clone>(slots: &mut Vec<Option<T>>, tree: &Tree, id: Id<N>, value: T) {
    if slots.is_empty() {
        slots.resize(tree.all::<N>().len(), None);
    }
    if let Some(entry) = slots.get_mut(id.index()) {
        *entry = Some(value);
    }
}

/// An identifier that declares, where nothing is declared: the name
/// of the package and a `_`-less object that is redeclared have no
/// object.
const DECLARES_NOTHING: u32 = 1;

/// The numbers above this one are an object's number plus it.
const FIRST_OBJECT: u32 = 2;

/// What is known of one expression.
///
/// Go keeps an expression that has no final type yet in a second map,
/// `untyped`. Here it is `pending` in the same row, and what it hides
/// is in [`FileInfo::hidden`].
#[derive(Clone, Copy, Debug, Default)]
pub struct Slot {
    /// The type, once anything is known.
    pub typ: Option<TypeId>,
    /// Where the value of a constant is in [`FileInfo::values`], plus
    /// one.
    pub val: u32,
    /// The mode. An invalid mode is no entry.
    pub mode: Mode,
    /// Whether the type is not final: an untyped type that an outer
    /// expression may still replace.
    pub pending: bool,
    /// Whether the expression is the operand of a shift that is not
    /// constant: its final type must be an integer type.
    pub lhs: bool,
}

/// The mode, the type and the value of an expression: Go's
/// `types.TypeAndValue`.
#[derive(Clone, Copy, Debug)]
pub struct TypeAndValue<'a> {
    /// What the expression is: a constant, a type, a variable.
    pub mode: Mode,
    /// Its type.
    pub typ: TypeId,
    /// Its value, if it is a constant.
    pub value: Option<&'a Value>,
}

/// What an identifier declares: an entry of Go's `Info.Defs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Declared {
    /// No object: the name of a package declares none.
    Nothing,
    /// An object.
    Object(ObjId),
}

impl Declared {
    /// The object, if the identifier declares one.
    #[must_use]
    pub const fn object(self) -> Option<ObjId> {
        match self {
            Self::Nothing => None,
            Self::Object(object) => Some(object),
        }
    }
}

/// An instance of a generic type that the source writes: an entry of
/// Go's `Info.Instances`, which has it for the name of the generic
/// type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Instantiation {
    /// The type arguments as they are written.
    pub targs: List<TypeId>,
    /// The instance.
    pub typ: TypeId,
}

/// What the checker found in one file.
#[derive(Debug)]
pub struct FileInfo {
    /// The scope of the file.
    scope: Option<ScopeId>,
    /// The Go version that the file is checked for.
    version: String,
    /// Which row each expression has.
    slots: Slots,
    /// A row for each expression.
    types: Vec<Slot>,
    /// The values of the constant expressions.
    values: Vec<Value>,
    /// What each identifier declares.
    defs: Vec<u32>,
    /// What each identifier refers to.
    uses: Vec<Option<ObjId>>,
    /// The final entries that a pending one hides, by row: an
    /// expression that is checked again, as the value that a constant
    /// inherits is.
    hidden: HashMap<usize, Slot>,
    /// The object that each field declares without a name. Empty
    /// until the first one is noted.
    implicits: Vec<Option<ObjId>>,
    /// The scope of each function type. Empty until the first one is
    /// noted.
    func_scopes: Vec<Option<ScopeId>>,
    /// The scope of each statement that opens one: a block, an `if`,
    /// a `for`, a `switch` and its clauses.
    stmt_scopes: HashMap<StmtId, ScopeId, BuildMix>,
    /// The scope of the type parameters of each type declaration
    /// that has them. Empty until the first one is noted.
    spec_scopes: Vec<Option<ScopeId>>,
    /// The variable that each clause of a type switch declares for
    /// the name of the guard.
    clause_vars: HashMap<StmtId, ObjId, BuildMix>,
    /// What each selector expression selects. Empty until the first
    /// one is noted.
    selections: Vec<Option<Selection>>,
    /// The package name that each import spec declares. Empty until
    /// the first one is noted.
    imports: Vec<Option<ObjId>>,
    /// The instance that each name of a generic type is given type
    /// arguments for.
    instances: HashMap<Id<Ident>, Instantiation, BuildMix>,
}

impl FileInfo {
    /// Empty tables for the nodes of `tree`.
    pub(crate) fn new(tree: &Tree) -> Self {
        let slots = Slots::of(tree);
        let idents = tree.all::<Ident>().len();
        Self {
            scope: None,
            version: String::new(),
            slots,
            types: vec![Slot::default(); slots.len()],
            values: Vec::new(),
            defs: vec![0; idents],
            uses: vec![None; idents],
            hidden: HashMap::new(),
            implicits: Vec::new(),
            func_scopes: Vec::new(),
            stmt_scopes: HashMap::default(),
            spec_scopes: Vec::new(),
            clause_vars: HashMap::default(),
            selections: Vec::new(),
            imports: Vec::new(),
            instances: HashMap::default(),
        }
    }

    /// What is recorded for the expression `x`, as Go's `Info.Types`.
    #[must_use]
    pub fn type_of(&self, x: ExprId) -> Option<TypeAndValue<'_>> {
        let slot = self.types.get(self.slots.at(x))?;
        let typ = slot.typ.filter(|_| slot.mode != Mode::Invalid)?;
        Some(TypeAndValue {
            mode: slot.mode,
            typ,
            value: self.value(slot),
        })
    }

    /// The scope of the file, and none for a file that the checker
    /// left out because its package name is another.
    #[must_use]
    pub const fn scope(&self) -> Option<ScopeId> {
        self.scope
    }

    /// The Go version that the file is checked for: Go's
    /// `Info.FileVersions`.
    #[must_use]
    pub fn version(&self) -> &str {
        &self.version
    }

    /// Gives the file its scope.
    pub(crate) const fn set_scope(&mut self, scope: ScopeId) {
        self.scope = Some(scope);
    }

    /// Gives the file its Go version.
    pub(crate) fn set_version(&mut self, version: String) {
        self.version = version;
    }

    /// What the identifier `id` declares, as Go's `Info.Defs`, and
    /// none for an identifier that declares nothing.
    #[must_use]
    pub fn def(&self, id: Id<Ident>) -> Option<Declared> {
        let entry = *self.defs.get(id.index())?;
        let Some(number) = entry.checked_sub(FIRST_OBJECT) else {
            return (entry == DECLARES_NOTHING).then_some(Declared::Nothing);
        };
        let object = ObjId::at(usize::try_from(number).unwrap_or(usize::MAX))?;
        Some(Declared::Object(object))
    }

    /// The object that the identifier `id` refers to, as Go's
    /// `Info.Uses`.
    #[must_use]
    pub fn use_of(&self, id: Id<Ident>) -> Option<ObjId> {
        self.uses.get(id.index()).copied().flatten()
    }

    /// The object that the field `field` declares without a name, a
    /// parameter or a result: an entry of Go's `Info.Implicits`.
    #[must_use]
    pub fn implicit(&self, field: Id<Field>) -> Option<ObjId> {
        self.implicits.get(field.index()).copied().flatten()
    }

    /// The scope of the function type `func`, as Go's `Info.Scopes`
    /// has it.
    #[must_use]
    pub fn func_scope(&self, func: Id<FuncType>) -> Option<ScopeId> {
        self.func_scopes.get(func.index()).copied().flatten()
    }

    /// The scope of the type parameters of the type declaration
    /// `spec`, as Go's `Info.Scopes` has it.
    #[must_use]
    pub fn spec_scope(&self, spec: Id<TypeSpec>) -> Option<ScopeId> {
        self.spec_scopes.get(spec.index()).copied().flatten()
    }

    /// The scope of the statement `stmt` in a body, as Go's
    /// `Info.Scopes` has it.
    #[must_use]
    pub fn stmt_scope(&self, stmt: StmtId) -> Option<ScopeId> {
        self.stmt_scopes.get(&stmt).copied()
    }

    /// The variable that the clause `clause` of a type switch
    /// `switch v := x.(type)` declares for `v`: an entry of Go's
    /// `Info.Implicits`.
    #[must_use]
    pub fn clause_var(&self, clause: StmtId) -> Option<ObjId> {
        self.clause_vars.get(&clause).copied()
    }

    /// The package name that the import `spec` declares. For a spec
    /// without a name it is an entry of Go's `Info.Implicits`, and
    /// with one the name declares it.
    #[must_use]
    pub fn import(&self, spec: Id<ImportSpec>) -> Option<ObjId> {
        self.imports.get(spec.index()).copied().flatten()
    }

    /// Notes that the import `spec` of `tree` declares the package
    /// name `obj`, as Go's `recordImplicit` does for a spec without a
    /// name.
    pub(crate) fn record_import(&mut self, tree: &Tree, spec: Id<ImportSpec>, obj: ObjId) {
        note(&mut self.imports, tree, spec, obj);
    }

    /// The instance of the generic type that `name` names, where the
    /// source gives it type arguments: Go's `Info.Instances`.
    #[must_use]
    pub fn instance(&self, name: Id<Ident>) -> Option<Instantiation> {
        self.instances.get(&name).copied()
    }

    /// Notes the instance `made` of the generic type that `name`
    /// names.
    pub(crate) fn record_instance(&mut self, name: Id<Ident>, made: Instantiation) {
        self.instances.insert(name, made);
    }

    /// What the selector expression `x` selects: an entry of Go's
    /// `Info.Selections`.
    #[must_use]
    pub fn selection(&self, x: Id<SelectorExpr>) -> Option<&Selection> {
        self.selections.get(x.index())?.as_ref()
    }

    /// Notes what the selector expression `x` of `tree` selects, as
    /// Go's `recordSelection`.
    pub(crate) fn record_selection(&mut self, tree: &Tree, x: Id<SelectorExpr>, of: Selection) {
        note(&mut self.selections, tree, x, of);
    }

    /// Notes that the field `field` of `tree` declares `obj` without
    /// a name, as Go's `recordImplicit`.
    pub(crate) fn record_implicit(&mut self, tree: &Tree, field: Id<Field>, obj: ObjId) {
        note(&mut self.implicits, tree, field, obj);
    }

    /// Notes the scope of the function type `func` of `tree`, as
    /// Go's `recordScope`.
    pub(crate) fn record_scope(&mut self, tree: &Tree, func: Id<FuncType>, scope: ScopeId) {
        note(&mut self.func_scopes, tree, func, scope);
    }

    /// Notes the scope of the type parameters of the type declaration
    /// `spec` of `tree`, as Go's `recordScope`.
    pub(crate) fn record_spec_scope(&mut self, tree: &Tree, spec: Id<TypeSpec>, scope: ScopeId) {
        note(&mut self.spec_scopes, tree, spec, scope);
    }

    /// Notes the scope of the statement `stmt`, as Go's
    /// `recordScope`.
    pub(crate) fn record_stmt_scope(&mut self, stmt: StmtId, scope: ScopeId) {
        self.stmt_scopes.insert(stmt, scope);
    }

    /// Notes the variable `obj` that the clause `clause` of a type
    /// switch declares, as Go's `recordImplicit`.
    pub(crate) fn record_clause_var(&mut self, clause: StmtId, obj: ObjId) {
        self.clause_vars.insert(clause, obj);
    }

    /// The value of the constant of `slot`.
    fn value(&self, slot: &Slot) -> Option<&Value> {
        let at = usize::try_from(slot.val.checked_sub(1)?).ok()?;
        self.values.get(at).filter(|_| slot.mode == Mode::Constant)
    }

    /// The row of `x`.
    pub(crate) fn slot(&self, x: ExprId) -> Slot {
        let slot = self.types.get(self.slots.at(x));
        slot.copied().unwrap_or_default()
    }

    /// The value in the row `slot`.
    pub(crate) fn value_of(&self, slot: &Slot) -> Option<Value> {
        self.value(slot).cloned()
    }

    /// Notes that the identifier `id` declares `obj`, as Go's
    /// `recordDef`.
    pub(crate) fn record_def(&mut self, id: Id<Ident>, obj: Option<ObjId>) {
        if let Some(entry) = self.defs.get_mut(id.index()) {
            *entry = obj.map_or(DECLARES_NOTHING, |obj| obj.number() + FIRST_OBJECT - 1);
        }
    }

    /// Notes that the identifier `id` refers to `obj`, as Go's
    /// `recordUse`.
    pub(crate) fn record_use(&mut self, id: Id<Ident>, obj: ObjId) {
        if let Some(entry) = self.uses.get_mut(id.index()) {
            *entry = Some(obj);
        }
    }

    /// Keeps `val` and answers where it is, for [`Slot::val`]. The
    /// place of a pending entry that `x` already has is used again.
    fn keep(&mut self, x: ExprId, val: Option<Value>) -> u32 {
        let Some(val) = val else {
            return 0;
        };
        let old = self.slot(x);
        let reused = usize::try_from(old.val.wrapping_sub(1)).ok();
        if old.pending
            && let Some(place) = reused.and_then(|at| self.values.get_mut(at))
        {
            *place = val;
            return old.val;
        }
        self.values.push(val);
        u32::try_from(self.values.len()).unwrap_or(0)
    }

    /// Gives `x` an entry whose type is not final, as Go's
    /// `rememberUntyped`. A final entry from an earlier check of `x`
    /// stays behind it.
    pub(crate) fn remember(&mut self, x: ExprId, mode: Mode, typ: TypeId, val: Option<Value>) {
        let val = self.keep(x, val);
        let at = self.slots.at(x);
        let Some(slot) = self.types.get_mut(at) else {
            return;
        };
        if !slot.pending && slot.mode != Mode::Invalid {
            self.hidden.insert(at, *slot);
        }
        *slot = Slot {
            typ: Some(typ),
            val,
            mode,
            pending: true,
            lhs: false,
        };
    }

    /// Gives `x` its final entry, as Go's `recordTypeAndValue`, for
    /// an operand that is valid.
    ///
    /// An expression that is untyped and pending keeps that entry: Go
    /// keeps its two maps apart and writes the untyped one last. Only
    /// a literal where a type is read meets this, checked as a value
    /// and then recorded as the invalid type, and nothing gives it a
    /// type afterwards. One that is checked again, for the next
    /// constant of its group, is untyped again.
    pub(crate) fn record(&mut self, x: ExprId, mode: Mode, typ: TypeId, val: Option<Value>) {
        let at = self.slots.at(x);
        if self.types.get(at).is_some_and(|slot| slot.pending) {
            return;
        }
        let val = self.keep(x, val);
        if let Some(slot) = self.types.get_mut(at) {
            *slot = Slot {
                typ: Some(typ),
                val,
                mode,
                pending: false,
                lhs: false,
            };
        }
    }

    /// Gives the final entry of `x` the type `typ`, as Go's
    /// `recordCommaOkTypes` changes what is recorded.
    pub(crate) fn retype(&mut self, x: ExprId, typ: TypeId) {
        if let Some(slot) = self.types.get_mut(self.slots.at(x)) {
            slot.typ = Some(typ);
        }
    }

    /// Changes the pending entry of `x`, if it has one.
    pub(crate) fn amend<F: FnOnce(&mut Slot)>(&mut self, x: ExprId, change: F) {
        let at = self.slots.at(x);
        if let Some(slot) = self.types.get_mut(at).filter(|slot| slot.pending) {
            change(slot);
        }
    }

    /// Gives the pending entry of `x` the value `val`, as Go's
    /// `updateExprVal`.
    pub(crate) fn set_value(&mut self, x: ExprId, val: Value) {
        if self.slot(x).pending {
            let val = self.keep(x, Some(val));
            self.amend(x, |slot| slot.val = val);
        }
    }

    /// Takes the pending entry of `x` away, as Go deletes it from
    /// `untyped`: what it hid shows again.
    pub(crate) fn forget(&mut self, x: ExprId) {
        let at = self.slots.at(x);
        let before = if self.hidden.is_empty() {
            None
        } else {
            self.hidden.remove(&at)
        };
        if let Some(slot) = self.types.get_mut(at) {
            *slot = before.unwrap_or_default();
        }
    }

    /// Lets go of what only the check needed, once the package is
    /// checked: the entries that were hidden and the room for more
    /// values. What is still pending is final then, as Go records it
    /// last of all (`recordUntyped`).
    pub(crate) fn seal(&mut self) {
        self.hidden = HashMap::new();
        self.values.shrink_to_fit();
    }

    /// Gives `x` the final entry that its pending entry `old` becomes
    /// with the type `typ`, after [`Self::forget`]: Go records the
    /// mode and the value that were remembered.
    pub(crate) fn put(&mut self, x: ExprId, typ: TypeId, old: &Slot) {
        if let Some(slot) = self.types.get_mut(self.slots.at(x)) {
            *slot = Slot {
                typ: Some(typ),
                pending: false,
                lhs: false,
                ..*old
            };
        }
    }
}
