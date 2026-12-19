//! Where the candidates come from: the names in scope, the fields and
//! methods of a value, the members of a package. gopls's
//! `collectCompletions` and what it calls, and the making of the
//! completer in `Completion`.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gocheck::{Declared, FileInfo};
use gosyntax::ast::{CommentGroup, Decl, Expr, ExprId, Ident, Node, Pos, Spec};
use gotypes::{
    ObjId, ObjKind, PkgId, ScopeId, Store, Type, TypeId, is_interface, method_set,
    pointer_method_set, under,
};

use protocol::MapError;

use super::super::enclosing;
use super::super::objects::scope_of;
use super::candidate::{Candidate, Obj};
use super::candidate::{imported_by, is_var, type_of_obj};
use super::deep::{Deep, HIGH_SCORE, STD_SCORE};
use super::infer::Inference;
use super::keywords::{keyword_items, keywords};
use super::labels::{labels, wants_labels};
use super::lexical::lexical;
use super::members::members;
use super::place::{enclosing_composite_literal, enclosing_function, obj_chain, tv};
use super::postfix::postfix;
use super::surround::Matcher;
use super::surround::empty_switch;
use super::types::{is_pointer, type_is_valid};
use super::{Asked, Completer, Completion, Switches};

/// gopls offers the paths of packages in an import.
const IMPORT_PATH: &str = "rgopls: completion of import paths is not built yet";
/// gopls offers names in a comment.
const COMMENT: &str = "rgopls: completion in comments is not built yet";
/// gopls offers the names of struct fields in a literal.
const STRUCT_FIELDS: &str = "rgopls: completion of field names in struct literals is not built yet";
/// gopls offers package names for the package clause.
const PACKAGE_NAME: &str = "rgopls: completion of package names is not built yet";
/// gopls offers the names of test functions.
const DEFINITION: &str = "rgopls: completion of test function names is not built yet";
/// gopls offers a package that a new import would bring.
pub(super) const IMPORT: &str = "rgopls: completion that adds an import is not built yet";
/// gopls offers literals of types as snippets.
pub(super) const LITERAL: &str = "rgopls: completion of literals is not built yet";
/// gopls offers the fuzz targets of `*testing.F`.
const FUZZ: &str = "rgopls: completion of fuzz targets is not built yet";

/// What gopls answers before it makes a completer.
#[derive(Clone, Copy, Debug)]
pub(super) enum Early {
    /// No items.
    Nothing,
    /// No place in the file at the position asked about.
    Failed(MapError),
    /// What gopls offers here is not built.
    Unbuilt(&'static str),
}

impl From<Early> for Completion {
    fn from(early: Early) -> Self {
        match early {
            Early::Nothing => Self::Nothing,
            Early::Failed(error) => Self::Failed(error),
            Early::Unbuilt(unbuilt) => Self::Unbuilt(unbuilt),
        }
    }
}

/// The completer for `asked`, or what gopls answers before it makes
/// one: gopls's `Completion` up to `containingIdent`.
pub(super) fn new<'a>(store: &'a Store, asked: Asked<'a>) -> Result<Completer<'a>, Early> {
    let (file, info) = (asked.file, asked.info);
    let tree = file.tree();
    if !tree.file().package_pos.is_valid() {
        return Err(Early::Unbuilt(PACKAGE_NAME));
    }
    let offset = file.offset_of(asked.position).map_err(Early::Failed)?;
    let pos = Pos::at(u32::try_from(offset).ok().ok_or(Early::Nothing)?);
    let before = pos.minus(1);
    let path = enclosing::path(tree, file.src(), before, before).nodes;
    early(store, &asked, &path, pos)?;
    let shift = shift_of(store, info).ok_or(Early::Nothing)?;
    let scopes = scopes_of(store, &asked, &path);
    let mut completer = Completer {
        store,
        file,
        info,
        sources: asked.sources,
        pkg: asked.pkg,
        shift,
        renamed: file.renamed(),
        opts: asked.options,
        goversion: info.version().to_owned(),
        pos,
        path,
        scopes,
        seen: HashSet::new(),
        items: Vec::new(),
        surrounding: None,
        inferred_selector: None,
        inference: Inference::default(),
        enclosing_func: None,
        enclosing_lit: None,
        deep: Deep::new(asked.options.has(Switches::DEEP)),
        matcher: Matcher::Prefix(String::new()),
        method_sets: HashMap::new(),
        too_new: HashMap::new(),
        made: Vec::new(),
        needs: Vec::new(),
        unbuilt: None,
        wants: None,
        import_prefix: None,
    };
    completer.enclosing_func = enclosing_function(&completer);
    completer.enclosing_lit = enclosing_composite_literal(&completer, &completer.path, pos);
    Ok(completer)
}

/// How far the store's positions of the file are from the file's own:
/// where its file scope starts.
fn shift_of(store: &Store, info: &FileInfo) -> Option<u32> {
    let start = store.scopes.get(info.scope()?)?.pos();
    u32::try_from(start.offset()).ok()
}

/// The scopes around the place from the innermost out, through the
/// package and universe scopes.
fn scopes_of(store: &Store, asked: &Asked<'_>, path: &[Node]) -> Vec<Option<ScopeId>> {
    let tree = asked.file.tree();
    let mut scopes: Vec<_> = path
        .iter()
        .map(|&node| scope_of(tree, asked.info, node))
        .collect();
    scopes.push(store.packages.get(asked.pkg).map(|package| package.scope));
    scopes.push(Some(store.universe.scope));
    scopes
}

/// Adds the candidates of the place to the search or the items:
/// gopls's `collectCompletions`. False where gopls fails.
pub(super) fn collect(c: &mut Completer<'_>) {
    let tree = c.tree();
    let pos = c.pos;
    for spec in tree.all::<gosyntax::ast::ImportSpec>() {
        let path = tree.get(spec.path);
        if path.pos <= pos && pos <= path.end {
            c.refuse(IMPORT_PATH);
            return;
        }
    }
    for group in tree.ids::<CommentGroup>() {
        let group = Node::CommentGroup(group);
        if tree.pos(group) < pos && pos <= tree.end(group) {
            c.refuse(COMMENT);
            return;
        }
    }
    if let Some(lit) = c.enclosing_lit
        && lit.wants_fields(c.store)
    {
        c.refuse(STRUCT_FIELDS);
        return;
    }
    if let Some(branch) = wants_labels(c) {
        labels(c, branch);
        return;
    }
    if empty_switch(c) {
        keyword_items(c, &mut HashSet::new(), HIGH_SCORE, &["case", "default"]);
        return;
    }
    let first = c.path.first().copied().unwrap_or(Node::File);
    if let Node::Expr(x) = first {
        collect_at(c, x);
        return;
    }
    let bad_decl = matches!(first, Node::Decl(decl) if matches!(decl.kind(), Decl::Bad(_)));
    if bad_decl || first == Node::File {
        keywords(c);
    } else {
        lexical_or_inferred(c);
    }
}

/// Adds the candidates at the expression `x` that holds the place.
fn collect_at(c: &mut Completer<'_>, x: ExprId) {
    let tree = c.tree();
    if let Expr::Ident(id) = x.kind() {
        if tree.file().name == Some(id) {
            c.refuse(PACKAGE_NAME);
        } else if let Some(&Node::Expr(parent)) = c.path.get(1)
            && let Expr::Selector(sel) = parent.kind()
            && tree.get(sel).sel == id
        {
            selector(c, tree.get(sel).x, tree.get(id));
        } else {
            lexical(c);
        }
    } else if let Expr::TypeAssert(assert) = x.kind() {
        selector(c, tree.get(assert).x, Ident::default());
    } else if let Expr::Selector(sel) = x.kind() {
        let sel = tree.get(sel);
        selector(c, sel.x, tree.get(sel.sel));
    } else {
        lexical_or_inferred(c);
    }
}

/// The members of the name before a dot that the tree lost, or the
/// names in scope.
fn lexical_or_inferred(c: &mut Completer<'_>) {
    if !try_inferred_selector(c) {
        lexical(c);
    }
}

/// Adds the members of the name before a dot that the tree lost,
/// if it names something: gopls's `tryInferredSelector`.
fn try_inferred_selector(c: &mut Completer<'_>) -> bool {
    let Some(name) = c.inferred_selector.as_deref() else {
        return false;
    };
    let Some(name) = c.store.names.find(name) else {
        return false;
    };
    let scopes = c.scopes.clone();
    for scope in scopes.into_iter().flatten() {
        let Some(obj) = c.store.scopes.lookup(scope, name) else {
            continue;
        };
        let found = Obj::Real(obj);
        if let Some(pkg) = imported_by(c, found) {
            let members = package_members(c, pkg);
            enqueue_all(c, members);
            return true;
        }
        if let Some(typ) = type_of_obj(c, found)
            && type_is_valid(c.store, Some(typ))
        {
            let found = methods_and_fields(c, typ, is_var(c, found));
            enqueue_all(c, found);
            return true;
        }
    }
    false
}

/// Adds candidates to the search.
fn enqueue_all(c: &mut Completer<'_>, cands: Vec<Candidate>) {
    for cand in cands {
        c.deep.enqueue(cand);
    }
}

/// The candidates after the dot of a selector whose operand is `x`
/// and whose name is `sel`: gopls's `selector`. A type assertion
/// stands for a selector named `_`.
fn selector(c: &mut Completer<'_>, x: ExprId, sel: Ident) {
    c.inference.obj_chain = obj_chain(c, x);
    if let Some(tv) = tv(c, x) {
        let (typ, addressable) = (tv.typ, tv.mode == gocheck::Mode::Variable);
        let found = methods_and_fields(c, typ, addressable);
        enqueue_all(c, found);
        postfix(c, x, typ);
        return;
    }
    if let Expr::Ident(id) = x.kind()
        && let Some(obj) = c.info.use_of(id)
        && let Some(pkg) = imported_by(c, Obj::Real(obj))
        && c.store.packages.get(pkg).is_some_and(|package| {
            let path = c.store.names.get(package.path);
            c.sources.deps.iter().any(|dep| dep == path)
        })
    {
        let members = package_members(c, pkg);
        enqueue_all(c, members);
        return;
    }
    if c.opts.has(Switches::UNIMPORTED)
        && let Expr::Ident(id) = x.kind()
    {
        let src = c.src();
        let name = String::from_utf8_lossy(c.tree().get(id).name(src)).into_owned();
        let sel = String::from_utf8_lossy(sel.name(src)).into_owned();
        let prefix = c
            .surrounding
            .as_ref()
            .map_or(sel, |s| s.prefix().to_owned());
        members(c, &name, &prefix);
    }
}

/// The members of the package `pkg`: gopls's `packageMembers`.
pub(super) fn package_members(c: &mut Completer<'_>, pkg: PkgId) -> Vec<Candidate> {
    let Some(scope) = c.store.packages.get(pkg).map(|package| package.scope) else {
        return Vec::new();
    };
    let mut objects: Vec<ObjId> = c.store.scopes.objects(scope).collect();
    objects.sort_by(|&a, &b| gotypes::name(c.store, a).cmp(gotypes::name(c.store, b)));
    let mut found = Vec::with_capacity(objects.len());
    for obj in objects {
        if too_new(c, obj) {
            continue;
        }
        let obj = Obj::Real(obj);
        found.push(Candidate::new(obj, STD_SCORE, is_var(c, obj)));
    }
    found
}

/// The methods and fields of a value of type `typ`: gopls's
/// `methodsAndFields`.
pub(super) fn methods_and_fields(
    c: &mut Completer<'_>,
    typ: TypeId,
    addressable: bool,
) -> Vec<Candidate> {
    if is_star_testing_f(c, typ) {
        c.refuse(FUZZ);
    }
    let pointer = is_pointer(c.store, typ);
    let set = if let Some(set) = c.method_sets.get(&(typ, addressable)) {
        Arc::clone(set)
    } else {
        let set = if addressable && !is_interface(c.store, typ) && !pointer {
            pointer_method_set(c.store, typ)
        } else {
            method_set(c.store, typ)
        };
        let set = Arc::new(set);
        c.method_sets.insert((typ, addressable), Arc::clone(&set));
        set
    };
    let addressable = addressable || pointer;
    let mut found = Vec::new();
    for selection in set.selections() {
        if !too_new(c, selection.obj) {
            found.push(Candidate::new(
                Obj::Real(selection.obj),
                STD_SCORE,
                addressable,
            ));
        }
    }
    let mut fields = Vec::new();
    each_field(c, typ, &mut HashSet::new(), &mut fields);
    for field in fields {
        if !too_new(c, field) {
            found.push(Candidate::new(
                Obj::Real(field),
                STD_SCORE - 0.01,
                addressable,
            ));
        }
    }
    found
}

/// The fields of the struct `typ` or points to, and those of the
/// fields it embeds: gopls's `eachField`.
fn each_field(c: &Completer<'_>, typ: TypeId, seen: &mut HashSet<TypeId>, out: &mut Vec<ObjId>) {
    let store = c.store;
    let mut typ = typ;
    if let Some(core) = under(store, typ)
        && let Type::Pointer(elem) = store.types.get(core)
    {
        typ = elem;
    }
    let Some(st) = under(store, typ) else {
        return;
    };
    let Type::Struct(shape) = store.types.get(st) else {
        return;
    };
    if seen.contains(&st) {
        return;
    }
    for &field in shape.fields.of(&store.types.pools().objs) {
        out.push(field);
        let Some(object) = store.objects.get(field) else {
            continue;
        };
        if let ObjKind::Var { embedded: true, .. } = object.kind {
            seen.insert(st);
            if let Some(ftyp) = object.typ {
                each_field(c, ftyp, seen, out);
            }
        }
    }
}

/// Whether `typ` is `*testing.F`: gopls's `isStarTestingDotF`.
fn is_star_testing_f(c: &Completer<'_>, typ: TypeId) -> bool {
    let store = c.store;
    let Type::Pointer(elem) = store.types.get(typ) else {
        return false;
    };
    let Type::Named(at) = store.types.get(elem) else {
        return false;
    };
    let Some(obj) = store.types.named(at).map(|named| named.obj) else {
        return false;
    };
    store.objects.get(obj).is_some_and(|object| {
        gotypes::name(store, obj) == "F"
            && object
                .pkg
                .is_some_and(|pkg| gotypes::path(store, pkg) == "testing")
    })
}

/// Whether a standard-library object is too new for the Go version
/// of the file: gopls's `tooNew`.
fn too_new(c: &mut Completer<'_>, obj: ObjId) -> bool {
    let Some(pkg) = c.store.objects.get(obj).and_then(|object| object.pkg) else {
        return false;
    };
    let store = c.store;
    let goversion = &c.goversion;
    c.too_new
        .entry(pkg)
        .or_insert_with(|| super::super::stdlib::too_new(store, pkg, goversion))
        .contains(&obj)
}

/// What gopls answers before it makes a completer at the place `pos`
/// with the path `path`, where it answers early.
fn early(store: &Store, asked: &Asked<'_>, path: &[Node], pos: Pos) -> Result<(), Early> {
    let (tree, info) = (asked.file.tree(), asked.info);
    let Some(&Node::Expr(x)) = path.first() else {
        return Ok(());
    };
    let kind = x.kind();
    if matches!(kind, Expr::BasicLit(_)) {
        if matches!(path.get(1), Some(Node::Spec(spec)) if matches!(spec.kind(), Spec::Import(_))) {
            return Ok(());
        }
        return Err(Early::Nothing);
    }
    if let Expr::Call(call) = kind {
        let ellipsis = tree.get(call).ellipsis;
        if ellipsis.is_valid() && pos > ellipsis && pos <= ellipsis.plus(3) {
            return Err(Early::Nothing);
        }
        return Ok(());
    }
    let Expr::Ident(id) = kind else {
        return Ok(());
    };
    let Some(declared) = info.def(id) else {
        return Ok(());
    };
    let object = match declared {
        Declared::Object(obj) => store.objects.get(obj),
        Declared::Nothing => None,
    };
    if object.is_some_and(|o| matches!(o.kind, ObjKind::Var { embedded: true, .. }))
        || tree.file().name == Some(id)
    {
        return Ok(());
    }
    let func = object.is_some_and(|o| matches!(o.kind, ObjKind::Func { .. }));
    Err(if func && asked.test_file {
        Early::Unbuilt(DEFINITION)
    } else {
        Early::Nothing
    })
}

/// `x` to the power `n` as Go's `math.Pow` computes it for a whole
/// `n`: by squaring, from the lowest bit up.
pub fn pow(x: f64, n: usize) -> f64 {
    let mut result = 1.0;
    let mut square = x;
    let mut n = n;
    while n != 0 {
        if n & 1 == 1 {
            result *= square;
        }
        square *= square;
        n >>= 1;
    }
    result
}
