//! The nodes that enclose a part of a file: `astutil.PathEnclosingInterval`
//! of `golang.org/x/tools/go/ast/astutil`.

use gosyntax::ast::{ChanDir, Decl, Expr, ExprId, Node, Pos, Stmt, Tree, children};
use gosyntax::token::Token;

/// The nodes that enclose a part of a file, innermost first, and
/// whether the part is the innermost node alone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Path {
    /// The nodes from the innermost to the file. Never empty.
    pub nodes: Vec<Node>,
    /// Whether the part holds the innermost node and perhaps blanks
    /// beside it, and nothing else: Go's `exact`.
    pub exact: bool,
}

/// The node that encloses the text from `start` up to `end`, and the
/// nodes around it up to the file: Go's `PathEnclosingInterval`.
///
/// A node encloses the blanks beside it too, and a token counts as a
/// node that is left out of the path. An empty part is the byte after
/// `start`. A part that is outside the file, from the `package`
/// keyword to the end of the last declaration, gives the file alone.
#[must_use]
pub fn path(tree: &Tree, src: &[u8], start: Pos, end: Pos) -> Path {
    let (start, end) = if start > end {
        (end, start)
    } else {
        (start, end)
    };
    let file = Node::File;
    if start >= tree.end(file) || end <= tree.pos(file) {
        let nodes = vec![file];
        return Path {
            nodes,
            exact: false,
        };
    }
    let end = if start == end { start.plus(1) } else { end };
    let mut walk = Walk {
        tree,
        src,
        nodes: Vec::new(),
        children: Vec::new(),
        inner: Vec::new(),
    };
    let exact = walk.from(file, Part { start, end });
    let mut nodes = walk.nodes;
    nodes.reverse();
    Path { nodes, exact }
}

/// The part of the file that is asked about, from `start` up to `end`.
#[derive(Clone, Copy)]
struct Part {
    start: Pos,
    end: Pos,
}

/// A child of a node as Go's `childrenOf` gives it: a node or a token,
/// from `pos` up to `end`.
#[derive(Clone, Copy)]
struct Child {
    pos: Pos,
    end: Pos,
    /// The node, or nothing for a token.
    node: Option<Node>,
}

/// The way down the tree, with lists kept between the steps.
struct Walk<'a> {
    tree: &'a Tree,
    src: &'a [u8],
    /// The nodes passed, outermost first.
    nodes: Vec<Node>,
    children: Vec<Child>,
    inner: Vec<Node>,
}

/// What a step down from a node finds.
enum Found {
    /// The child node that holds the part, and the function type that
    /// Go puts in the path before it.
    Child(Node, Option<Node>),
    /// A token holds the part: the path ends exactly.
    Token,
    /// The part is in the blanks between two children: the path ends
    /// inexactly, whatever the part is.
    Between,
    /// No one child holds the part.
    None,
}

impl Walk<'_> {
    /// Goes down from `node` as Go's `visit` does, and answers whether
    /// the part is exactly the node where the path ends. Go recurses;
    /// a tree can be too deep for that here.
    fn from(&mut self, mut node: Node, mut part: Part) -> bool {
        loop {
            self.nodes.push(node);
            let (pos, end) = (self.tree.pos(node), self.tree.end(node));
            part.start = part.start.max(pos);
            part.end = part.end.min(end);
            self.children_of(node);
            match self.holder(node, part) {
                Found::Child(child, func) => {
                    self.nodes.extend(func);
                    node = child;
                }
                Found::Token => return true,
                Found::Between => return false,
                Found::None => return part.start == pos && part.end == end,
            }
        }
    }

    /// The child of `node` that holds `part` with the blanks beside it,
    /// from the list that [`Self::children_of`] made.
    fn holder(&self, node: Node, part: Part) -> Found {
        let Part { start, end } = part;
        for (at, child) in self.children.iter().enumerate() {
            let before = at.checked_sub(1).and_then(|at| self.children.get(at));
            let aug_pos = before.map_or(child.pos, |before| before.end);
            let next = self.children.get(at + 1);
            if next.is_some_and(|next| start >= child.end && end <= next.pos) {
                return Found::Between;
            }
            let aug_end = next.map_or(child.end, |next| next.pos);
            if aug_pos <= start && end <= aug_end {
                return self.found(node, child.node);
            }
            if start < child.end && end > aug_end {
                break;
            }
        }
        Found::None
    }

    /// What the walk finds in `node` where its child `inner` holds the
    /// part: a node, or a token where there is none.
    fn found(&self, node: Node, inner: Option<Node>) -> Found {
        inner.map_or(Found::Token, |inner| {
            Found::Child(inner, self.func_type(node, inner))
        })
    }

    /// The function type of the declaration `node` when its child
    /// `child` is a field list other than the receiver: Go leaves the
    /// type out of the children of a declaration and puts it in the
    /// path again here.
    fn func_type(&self, node: Node, child: Node) -> Option<Node> {
        let (Node::Decl(decl), Node::FieldList(list)) = (node, child) else {
            return None;
        };
        let Decl::Func(id) = decl.kind() else {
            return None;
        };
        let decl = self.tree.get(id);
        (decl.recv != Some(list)).then(|| Node::from(decl.ty))
    }

    /// Fills the list of children with Go's `childrenOf` of `node`: its
    /// nodes and its tokens, by where they start.
    fn children_of(&mut self, node: Node) {
        self.children.clear();
        if let Node::Decl(decl) = node
            && let Decl::Func(id) = decl.kind()
        {
            self.func_decl(id);
        } else {
            children(self.tree, node, &mut self.inner);
            for inner in self.inner.drain(..) {
                let (pos, end) = (self.tree.pos(inner), self.tree.end(inner));
                let node = Some(inner);
                self.children.push(Child { pos, end, node });
            }
            let mut tokens = Tokens(&mut self.children);
            tokens_of(self.tree, self.src, node, &mut tokens);
        }
        gosort::sort_by(&mut self.children, |a, b| a.pos < b.pos);
    }

    /// The children of a function declaration, which Go lists in its
    /// own way: the `func` keyword, the receiver, the name, the field
    /// lists of the type and the body, and no comment.
    fn func_decl(&mut self, id: gosyntax::ast::Id<gosyntax::ast::FuncDecl>) {
        let tree = self.tree;
        let decl = tree.get(id);
        let ty = tree.get(decl.ty);
        Tokens(&mut self.children).push(ty.func_pos, Token::Func);
        let nodes = [
            decl.recv.map(Node::from),
            Some(Node::from(decl.name)),
            ty.type_params.map(Node::from),
            Some(Node::from(ty.params)),
            ty.results.map(Node::from),
            decl.body.map(Node::from),
        ];
        for inner in nodes.into_iter().flatten() {
            let (pos, end) = (tree.pos(inner), tree.end(inner));
            let node = Some(inner);
            self.children.push(Child { pos, end, node });
        }
    }
}

/// Where the tokens of a node go.
struct Tokens<'a>(&'a mut Vec<Child>);

impl Tokens<'_> {
    /// A token that is `len` bytes from `pos` on: Go's `tok`.
    fn bytes(&mut self, pos: Pos, len: usize) {
        let end = pos.plus(u32::try_from(len).unwrap_or(u32::MAX));
        self.0.push(Child {
            pos,
            end,
            node: None,
        });
    }

    /// The token `token` at `pos`, as long as Go's text of it.
    fn push(&mut self, pos: Pos, token: Token) {
        self.bytes(pos, token.as_str().len());
    }

    /// Two brackets, one byte each.
    fn pair(&mut self, open: Pos, close: Pos) {
        self.bytes(open, 1);
        self.bytes(close, 1);
    }

    /// A bracket at `pos`, where there is one.
    fn bracket(&mut self, pos: Pos) {
        if pos.is_valid() {
            self.bytes(pos, 1);
        }
    }
}

/// Adds the tokens Go's `childrenOf` gives `node` to `out`, besides its
/// child nodes. A function declaration is not one of them.
fn tokens_of(tree: &Tree, src: &[u8], node: Node, out: &mut Tokens<'_>) {
    match node {
        Node::Expr(expr) => expr_tokens(tree, src, expr.kind(), out),
        Node::Stmt(stmt) => stmt_tokens(tree, stmt.kind(), out),
        Node::Decl(decl) => {
            if let Decl::Gen(id) = decl.kind() {
                let decl = tree.get(id);
                out.push(decl.tok_pos, decl.tok);
                if decl.lparen.is_valid() {
                    out.bytes(decl.lparen, 1);
                    out.bytes(decl.rparen, 1);
                }
            }
        }
        Node::FieldList(id) => {
            let list = tree.get(id);
            out.bracket(list.opening);
            out.bracket(list.closing);
        }
        Node::File => out.push(tree.file().package_pos, Token::Package),
        Node::Spec(_) | Node::Field(_) | Node::Comment(_) | Node::CommentGroup(_) => {}
    }
}

/// The tokens of an expression.
fn expr_tokens(tree: &Tree, src: &[u8], expr: Expr, out: &mut Tokens<'_>) {
    match expr {
        Expr::ArrayType(id) => {
            let array = tree.get(id);
            // Go puts the `]` after the element type.
            out.pair(array.lbrack, tree.end(array.elt));
        }
        Expr::BasicLit(id) => {
            let literal = tree.get(id);
            out.bytes(literal.pos, literal.value(src).len());
        }
        Expr::Binary(id) => out.push(tree.get(id).op_pos, tree.get(id).op),
        Expr::Unary(id) => out.push(tree.get(id).op_pos, tree.get(id).op),
        Expr::Call(id) => {
            let call = tree.get(id);
            out.pair(call.lparen, call.rparen);
            if call.ellipsis.is_valid() {
                out.bytes(call.ellipsis, 3);
            }
        }
        Expr::ChanType(id) => {
            let chan = tree.get(id);
            let len = match chan.dir {
                ChanDir::Recv | ChanDir::Send => 6,
                ChanDir::Both => 4,
            };
            out.bytes(chan.begin, len);
        }
        Expr::CompositeLit(id) => out.pair(tree.get(id).lbrace, tree.get(id).rbrace),
        Expr::Ellipsis(id) => out.bytes(tree.get(id).ellipsis, 3),
        Expr::FuncType(id) => {
            let func = tree.get(id).func_pos;
            if func.is_valid() {
                out.push(func, Token::Func);
            }
        }
        Expr::Ident(id) => {
            let ident = tree.get(id);
            out.bytes(ident.pos, ident.name(src).len());
        }
        Expr::Index(id) => out.pair(tree.get(id).lbrack, tree.get(id).rbrack),
        Expr::IndexList(id) => out.pair(tree.get(id).lbrack, tree.get(id).rbrack),
        Expr::Slice(id) => out.pair(tree.get(id).lbrack, tree.get(id).rbrack),
        Expr::Paren(id) => out.pair(tree.get(id).lparen, tree.get(id).rparen),
        Expr::InterfaceType(id) => out.push(tree.get(id).interface_pos, Token::Interface),
        Expr::KeyValue(id) => out.bytes(tree.get(id).colon, 1),
        Expr::MapType(id) => out.push(tree.get(id).map_pos, Token::Map),
        Expr::Star(id) => out.bytes(tree.get(id).star, 1),
        Expr::StructType(id) => out.push(tree.get(id).struct_pos, Token::Struct),
        Expr::TypeAssert(id) => {
            let assert = tree.get(id);
            out.bytes(assert.lparen.minus(1), 1);
            out.pair(assert.lparen, assert.rparen);
        }
        Expr::Bad(_) | Expr::FuncLit(_) | Expr::Selector(_) => {}
    }
}

/// The tokens of a statement.
fn stmt_tokens(tree: &Tree, stmt: Stmt, out: &mut Tokens<'_>) {
    // The keyword of a clause, which is `default` without a case.
    let mut clause = |case: Pos, default: bool, colon: Pos| {
        let keyword = if default { Token::Default } else { Token::Case };
        out.push(case, keyword);
        out.bytes(colon, 1);
    };
    match stmt {
        Stmt::Case(id) => {
            let case = tree.get(id);
            clause(case.case_pos, case.list.is_empty(), case.colon);
        }
        Stmt::Comm(id) => {
            let case = tree.get(id);
            clause(case.case_pos, case.comm.is_none(), case.colon);
        }
        Stmt::Assign(id) => out.push(tree.get(id).tok_pos, tree.get(id).tok),
        Stmt::Branch(id) => out.push(tree.get(id).tok_pos, tree.get(id).tok),
        Stmt::IncDec(id) => out.push(tree.get(id).tok_pos, tree.get(id).tok),
        Stmt::Block(id) => {
            out.bracket(tree.get(id).lbrace);
            out.bracket(tree.get(id).rbrace);
        }
        Stmt::Defer(id) => out.push(tree.get(id).defer_pos, Token::Defer),
        Stmt::Go(id) => out.push(tree.get(id).go_pos, Token::Go),
        Stmt::For(id) => out.push(tree.get(id).for_pos, Token::For),
        Stmt::If(id) => out.push(tree.get(id).if_pos, Token::If),
        Stmt::Labeled(id) => out.bytes(tree.get(id).colon, 1),
        Stmt::Range(id) => {
            let range = tree.get(id);
            out.push(range.for_pos, Token::For);
            out.push(range.tok_pos, range.tok);
        }
        Stmt::Return(id) => out.push(tree.get(id).return_pos, Token::Return),
        Stmt::Select(id) => out.push(tree.get(id).select_pos, Token::Select),
        Stmt::Send(id) => out.bytes(tree.get(id).arrow, 2),
        Stmt::Switch(id) => out.push(tree.get(id).switch_pos, Token::Switch),
        Stmt::TypeSwitch(id) => out.push(tree.get(id).switch_pos, Token::Switch),
        Stmt::Bad(_) | Stmt::Decl(_) | Stmt::Empty(_) | Stmt::Expr(_) => {}
    }
}

/// What kind of expression `x` is, in the words of x/tools'
/// `astutil.NodeDescription`.
#[must_use]
pub fn description(tree: &Tree, x: ExprId) -> String {
    let words = match x.kind() {
        Expr::Bad(_) => "bad expression",
        Expr::Ident(_) => "identifier",
        Expr::Ellipsis(_) => "ellipsis",
        Expr::BasicLit(_) => "basic literal",
        Expr::FuncLit(_) => "function literal",
        Expr::CompositeLit(_) => "composite literal",
        Expr::Paren(paren) => {
            return format!("parenthesized {}", description(tree, tree.get(paren).x));
        }
        Expr::Selector(_) => "selector",
        Expr::Index(_) => "index expression",
        Expr::IndexList(_) => "index list expression",
        Expr::Slice(_) => "slice expression",
        Expr::TypeAssert(_) => "type assertion",
        Expr::Call(call) => {
            let call = tree.get(call);
            if call.args.len() == 1 && !call.ellipsis.is_valid() {
                "function call (or conversion)"
            } else {
                "function call"
            }
        }
        Expr::Star(_) => "*-operation",
        Expr::Unary(unary) => {
            return format!("unary {} operation", tree.get(unary).op.as_str());
        }
        Expr::Binary(binary) => {
            return format!("binary {} operation", tree.get(binary).op.as_str());
        }
        Expr::KeyValue(_) => "key/value association",
        Expr::ArrayType(_) => "array type",
        Expr::StructType(_) => "struct type",
        Expr::FuncType(_) => "function type",
        Expr::InterfaceType(_) => "interface type",
        Expr::MapType(_) => "map type",
        Expr::ChanType(_) => "channel type",
    };
    words.to_owned()
}
