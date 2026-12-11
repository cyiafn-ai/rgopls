//! The labels of a body and the branches to them: Go's `labels.go`.

use gosyntax::ast::{BlockStmt, BranchStmt, Decl, Id, Ident, LabeledStmt, List, Pos, Stmt, StmtId};
use gosyntax::token::Token;
use gotypes::{ObjId, ObjKind, Object, ScopeId, insert, new_scope};

use crate::checker::Checker;
use crate::code::Code;
use crate::report::{at_obj, error, report, soft_error, span};
use crate::resolve::ident_text;

/// The statement with a label that a block belongs to, if any.
type Target = Option<Id<LabeledStmt>>;

/// A block of statements on the way to a branch: Go's `block`.
struct Block<'p> {
    /// The block around it.
    parent: Option<&'p Self>,
    /// The statement with a label that the block belongs to.
    lstmt: Target,
    /// The statements with labels of the block that a `goto` can reach.
    labels: Vec<Id<LabeledStmt>>,
}

/// What a walk of one block has met so far: Go's locals of
/// `blockBranches`.
#[derive(Default)]
struct Walk {
    /// The place of the last declaration of variables.
    var_decl: Option<Pos>,
    /// The `goto` statements whose label is not met yet.
    forward: Vec<Id<BranchStmt>>,
    /// The forward `goto` statements before that declaration.
    bad: Vec<Id<BranchStmt>>,
}

/// Checks the labels of the body `body` and the branches to them,
/// after its statements are checked: Go's `labels`.
pub fn labels(check: &mut Checker<'_>, body: Id<BlockStmt>) {
    let tree = check.tree();
    let whole: StmtId = body.into();
    let lift = |pos| check.files.lift(check.env.file, pos);
    let extent = [lift(tree.pos(whole)), lift(tree.end(whole))];
    let all = new_scope(check.store, None, extent);
    let forward = block_branches(check, all, (None, None), tree.get(body).list);
    for jump in forward {
        let Some(label) = check.tree().get(jump).label else {
            continue;
        };
        let name = ident_text(check, label);
        let alt = lookup(check, all, name);
        if let Some(alt) = alt {
            set_used(check, alt);
        }
        let (code, msg) = alt.map_or_else(
            || (Code::UndeclaredLabel, format!("label {name} not declared")),
            |_| (Code::JumpIntoBlock, format!("goto {name} jumps into block")),
        );
        error(check, span(check, label), code, msg);
    }
    let declared: Vec<ObjId> = check.store.scopes.objects(all).collect();
    for lbl in declared {
        let unused = check
            .store
            .objects
            .get(lbl)
            .is_some_and(|object| matches!(object.kind, ObjKind::Label { used: false }));
        if unused {
            let name = check.name_of(lbl);
            let msg = format!("label {name} declared and not used");
            soft_error(check, at_obj(check, lbl), Code::UnusedLabel, msg);
        }
    }
}

/// The label of `all` named `name`.
fn lookup(check: &mut Checker<'_>, all: ScopeId, name: &str) -> Option<ObjId> {
    let name = check.store.names.intern(name);
    check.store.scopes.lookup(all, name)
}

/// Notes that a branch uses the label `lbl`.
fn set_used(check: &mut Checker<'_>, lbl: ObjId) {
    if let Some(object) = check.store.objects.get_mut(lbl)
        && let ObjKind::Label { used } = &mut object.kind
    {
        *used = true;
    }
}

/// The name of the statement with a label `s`.
fn label_of<'a>(check: &Checker<'a>, s: Id<LabeledStmt>) -> &'a str {
    ident_text(check, check.tree().get(s).label)
}

impl Block<'_> {
    /// The statement with the label `name` that a `goto` in the block
    /// can jump to: Go's `gotoTarget`.
    fn goto_target(&self, check: &Checker<'_>, name: &str) -> Target {
        let mut block = Some(self);
        while let Some(b) = block {
            let found = b.labels.iter().find(|&&s| label_of(check, s) == name);
            if found.is_some() {
                return found.copied();
            }
            block = b.parent;
        }
        None
    }

    /// The statement with the label `name` that the block is inside:
    /// Go's `enclosingTarget`.
    fn enclosing_target(&self, check: &Checker<'_>, name: &str) -> Target {
        let mut block = Some(self);
        while let Some(b) = block {
            if let Some(s) = b.lstmt
                && label_of(check, s) == name
            {
                return Some(s);
            }
            block = b.parent;
        }
        None
    }
}

/// Walks the statements `list` of a block inside `parent`, which
/// belongs to the statement `lstmt`, declares their labels in `all`
/// and checks the branches with labels. The answer is the `goto`
/// statements whose label the block does not have: Go's
/// `blockBranches`.
fn block_branches(
    check: &mut Checker<'_>,
    all: ScopeId,
    (parent, lstmt): (Option<&Block<'_>>, Target),
    list: List<StmtId>,
) -> Vec<Id<BranchStmt>> {
    let mut b = Block {
        parent,
        lstmt,
        labels: Vec::new(),
    };
    let mut walk = Walk::default();
    for &s in check.tree().list(list) {
        stmt_branches(check, all, (&mut b, &mut walk), None, s);
    }
    walk.forward
}

/// Walks the statement `s` of the block `b`, which belongs to the
/// statement `lstmt`: Go's `stmtBranches`.
fn stmt_branches(
    check: &mut Checker<'_>,
    all: ScopeId,
    (b, walk): (&mut Block<'_>, &mut Walk),
    lstmt: Target,
    s: StmtId,
) {
    let tree = check.tree();
    let inner =
        |check: &mut Checker<'_>, b: &Block<'_>, walk: &mut Walk, l: Target, list: List<StmtId>| {
            let found = block_branches(check, all, (Some(b), l), list);
            walk.forward.extend(found);
        };
    match s.kind() {
        Stmt::Decl(id) => {
            if let Decl::Gen(d) = tree.get(id).decl.kind()
                && tree.get(d).tok == Token::Var
            {
                record_var_decl(walk, tree.get(d).tok_pos);
            }
        }
        Stmt::Labeled(id) => labeled(check, all, (b, walk), (lstmt, id)),
        Stmt::Branch(id) => branch(check, all, (b, walk), id),
        Stmt::Assign(id) => {
            let assign = tree.get(id);
            if assign.tok == Token::Define {
                record_var_decl(walk, tree.pos(s));
            }
        }
        Stmt::Block(id) => inner(check, b, walk, lstmt, tree.get(id).list),
        Stmt::If(id) => {
            let s = tree.get(id);
            stmt_branches(check, all, (b, walk), lstmt, s.body.into());
            if let Some(els) = s.els {
                stmt_branches(check, all, (b, walk), lstmt, els);
            }
        }
        Stmt::Case(id) => inner(check, b, walk, None, tree.get(id).body),
        Stmt::Comm(id) => inner(check, b, walk, None, tree.get(id).body),
        Stmt::Switch(id) => stmt_branches(check, all, (b, walk), lstmt, tree.get(id).body.into()),
        Stmt::TypeSwitch(id) => {
            stmt_branches(check, all, (b, walk), lstmt, tree.get(id).body.into());
        }
        Stmt::Select(id) => stmt_branches(check, all, (b, walk), lstmt, tree.get(id).body.into()),
        Stmt::For(id) => stmt_branches(check, all, (b, walk), lstmt, tree.get(id).body.into()),
        Stmt::Range(id) => stmt_branches(check, all, (b, walk), lstmt, tree.get(id).body.into()),
        Stmt::Bad(_)
        | Stmt::Empty(_)
        | Stmt::Expr(_)
        | Stmt::Send(_)
        | Stmt::IncDec(_)
        | Stmt::Go(_)
        | Stmt::Defer(_)
        | Stmt::Return(_) => {}
    }
}

/// Notes a declaration of variables at `pos`: the forward jumps so
/// far jump over it if their label comes after it.
fn record_var_decl(walk: &mut Walk, pos: Pos) {
    walk.var_decl = Some(pos);
    walk.bad.clone_from(&walk.forward);
}

/// Declares the label of the statement `id` in `all` and in the block
/// `b`, resolves the forward jumps to it and walks its statement,
/// which belongs to it, or to `lstmt` for the label `_`.
fn labeled(
    check: &mut Checker<'_>,
    all: ScopeId,
    (b, walk): (&mut Block<'_>, &mut Walk),
    (mut lstmt, id): (Target, Id<LabeledStmt>),
) {
    let s: LabeledStmt = check.tree().get(id);
    let name = ident_text(check, s.label);
    if name != "_" {
        let lbl = new_label(check, s.label, name);
        if let Some(alt) = insert(check.store, all, lbl) {
            let parts = [
                (at_obj(check, lbl), format!("label {name} already declared")),
                (at_obj(check, alt), format!("other declaration of {name}")),
            ];
            report(check, Code::DuplicateLabel, true, &parts);
        } else {
            b.labels.push(id);
            if let Some(info) = check.found() {
                info.record_def(s.label, Some(lbl));
            }
        }
        let jumps = std::mem::take(&mut walk.forward);
        for jump in jumps {
            let Some(label) = check.tree().get(jump).label else {
                continue;
            };
            if ident_text(check, label) != name {
                walk.forward.push(jump);
                continue;
            }
            set_used(check, lbl);
            if let Some(info) = check.found() {
                info.record_use(label, lbl);
            }
            if let Some(decl) = walk.var_decl
                && walk.bad.contains(&jump)
            {
                let line = check.files.line(check.files.lift(check.env.file, decl));
                let msg = format!("goto {name} jumps over variable declaration at line {line}");
                soft_error(check, span(check, label), Code::JumpOverDecl, msg);
            }
        }
        lstmt = Some(id);
    }
    stmt_branches(check, all, (b, walk), lstmt, s.stmt);
}

/// A label of the package at the identifier `ident`: Go's `NewLabel`.
fn new_label(check: &mut Checker<'_>, ident: Id<Ident>, name: &str) -> ObjId {
    let name = check.store.names.intern(name);
    let pos = check
        .files
        .lift(check.env.file, check.tree().get(ident).pos);
    check
        .store
        .objects
        .push(Object::label(pos, Some(check.pkg), name))
}

/// Checks the branch `id` with a label in the block `b`: a `break`
/// must name a statement around it that it can leave, a `continue` a
/// loop around it, and a `goto` whose label is not met yet waits.
fn branch(
    check: &mut Checker<'_>,
    all: ScopeId,
    (b, walk): (&mut Block<'_>, &mut Walk),
    id: Id<BranchStmt>,
) {
    let s: BranchStmt = check.tree().get(id);
    let Some(label) = s.label else {
        return;
    };
    let name = ident_text(check, label);
    let target = b.enclosing_target(check, name);
    let kind = target.map(|t| check.tree().get(t).stmt.kind());
    let (valid, what) = if s.tok == Token::Break {
        let leaves = |k: Stmt| {
            matches!(
                k,
                Stmt::Switch(_)
                    | Stmt::TypeSwitch(_)
                    | Stmt::Select(_)
                    | Stmt::For(_)
                    | Stmt::Range(_)
            )
        };
        (kind.is_some_and(leaves), "break")
    } else if s.tok == Token::Continue {
        let loops = |k: Stmt| matches!(k, Stmt::For(_) | Stmt::Range(_));
        (kind.is_some_and(loops), "continue")
    } else if s.tok == Token::Goto {
        if b.goto_target(check, name).is_none() {
            walk.forward.push(id);
            return;
        }
        (true, "goto")
    } else {
        let msg = format!("branch statement: {} {name}", s.tok.as_str());
        error(check, span(check, id), Code::InvalidSyntaxTree, msg);
        return;
    };
    if !valid {
        let msg = format!("invalid {what} label {name}");
        error(check, span(check, label), Code::MisplacedLabel, msg);
        return;
    }
    if let Some(lbl) = lookup(check, all, name) {
        set_used(check, lbl);
        if let Some(info) = check.found() {
            info.record_use(label, lbl);
        }
    }
}
