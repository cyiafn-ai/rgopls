//! Whether two expressions of a file are the same: x/tools'
//! `astutil.Equal`, with the test of identifiers that gopls's
//! `canExtractVariable` gives it.

use gocheck::{Declared, FileInfo};
use gosyntax::ast::{
    BlockStmt, ChanDir, Expr, ExprId, Id, Ident, Node, Pos, Stmt, Tree, Visitor, visit,
};
use gosyntax::token::Token;
use gotypes::ObjId;

use super::super::find::inspect;
use super::super::objects::object_of;

/// One step of the walk of an expression, in the order of the fields
/// of Go's nodes: two expressions are equal when their steps are, and
/// their identifiers pass the test.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Step {
    /// The end of a node of this type.
    End(&'static str),
    /// Whether a position is valid: Go compares no more of it.
    Valid(bool),
    /// A token.
    Token(Token),
    /// A flag.
    Flag(bool),
    /// The direction of a channel.
    Dir(ChanDir),
    /// Whether a child is there.
    Present(bool),
    /// How many children a list has.
    Len(usize),
    /// An identifier, which the test compares.
    Ident(Id<Ident>),
    /// The text of a literal.
    Text(Vec<u8>),
}

/// The steps of a walk.
struct Walk<'a> {
    tree: &'a Tree,
    src: &'a [u8],
    steps: Vec<Step>,
}

impl Walk<'_> {
    /// Walks `node`. A comment group is equal to any other.
    fn add(&mut self, node: Node) {
        if let Node::Expr(x) = node {
            if let Expr::Ident(id) = x.kind() {
                self.steps.push(Step::Ident(id));
                return;
            }
            if let Expr::BasicLit(lit) = x.kind() {
                let text = self.tree.get(lit).value(self.src).into_owned();
                self.steps.push(Step::Text(text));
            }
        }
        if let Node::CommentGroup(_) = node {
            return;
        }
        let tree = self.tree;
        let name = visit(tree, node, self);
        self.steps.push(Step::End(name));
    }
}

impl Visitor for Walk<'_> {
    fn pos(&mut self, _name: &'static str, pos: Pos) {
        self.steps.push(Step::Valid(pos.is_valid()));
    }

    fn token(&mut self, _name: &'static str, token: Token) {
        self.steps.push(Step::Token(token));
    }

    fn flag(&mut self, _name: &'static str, flag: bool) {
        self.steps.push(Step::Flag(flag));
    }

    fn dir(&mut self, _name: &'static str, dir: ChanDir) {
        self.steps.push(Step::Dir(dir));
    }

    fn node<N: Into<Node>>(&mut self, _name: &'static str, node: Option<N>) {
        let node = node.map(Into::into);
        self.steps.push(Step::Present(node.is_some()));
        if let Some(node) = node {
            self.add(node);
        }
    }

    fn nodes<I: Iterator<Item = Node>>(&mut self, _name: &'static str, nodes: I) {
        let nodes: Vec<Node> = nodes.collect();
        self.steps.push(Step::Len(nodes.len()));
        for node in nodes {
            self.add(node);
        }
    }
}

/// The steps of the walk of `x`.
fn walk(tree: &Tree, src: &[u8], x: ExprId) -> Vec<Step> {
    let mut walk = Walk {
        tree,
        src,
        steps: Vec::new(),
    };
    walk.add(Node::Expr(x));
    walk.steps
}

/// The objects that identifiers and clauses of type switches in `x`
/// declare.
fn declared(tree: &Tree, info: &FileInfo, x: ExprId) -> Vec<ObjId> {
    let mut found = Vec::new();
    inspect(tree, Node::Expr(x), |node| {
        if let Node::Expr(x) = node
            && let Expr::Ident(id) = x.kind()
        {
            found.extend(info.def(id).and_then(Declared::object));
        }
        if let Node::Stmt(stmt) = node
            && let Stmt::Case(_) = stmt.kind()
        {
            found.extend(info.clause_var(stmt));
        }
        true
    });
    found
}

/// What the test of identifiers reads.
struct Test<'a> {
    tree: &'a Tree,
    src: &'a [u8],
    info: &'a FileInfo,
}

impl Test<'_> {
    /// Whether `x` of `left` and `y` of `right` pass the test: both
    /// name objects declared in their expressions and are spelled the
    /// same, or both use one object.
    fn identical(&self, (x, left): (Id<Ident>, ExprId), (y, right): (Id<Ident>, ExprId)) -> bool {
        let (info, tree) = (self.info, self.tree);
        let inner = |id, root| {
            object_of(info, id).is_some_and(|obj| declared(tree, info, root).contains(&obj))
        };
        if inner(x, left) && inner(y, right) {
            return tree.get(x).name(self.src) == tree.get(y).name(self.src);
        }
        info.use_of(x)
            .is_some_and(|used| info.use_of(y) == Some(used))
    }
}

/// The expressions of `body` that are equal to `x`, in the order of
/// `ast.Inspect`: `x` itself among them, if it is in `body`.
pub(super) fn occurrences(
    tree: &Tree,
    src: &[u8],
    info: &FileInfo,
    (x, body): (ExprId, Id<BlockStmt>),
) -> Vec<ExprId> {
    let test = Test { tree, src, info };
    let wanted = walk(tree, src, x);
    let mut found = Vec::new();
    inspect(tree, Node::Stmt(body.into()), |node| {
        let Node::Expr(one) = node else {
            return true;
        };
        if one.tag() != x.tag() {
            return true;
        }
        let steps = walk(tree, src, one);
        let same = steps.len() == wanted.len()
            && steps.iter().zip(&wanted).all(|pair| match pair {
                (&Step::Ident(a), &Step::Ident(b)) => test.identical((a, one), (b, x)),
                (a, b) => a == b,
            });
        if same {
            found.push(one);
        }
        true
    });
    found
}
