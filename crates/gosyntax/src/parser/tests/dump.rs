//! A tree and its errors as text, line for line what `tools/gofixtures`
//! writes for Go's tree: one line for each node and each field, with every
//! position, and then one line for each error.

use std::fmt::Write as _;

use super::super::Parsed;
use crate::ast::{
    ChanDir, CommentGroup, Expr, ImportSpec, Node, Pos, SpecId, Tree, Visitor, visit,
};
use crate::literal::quote_bytes;
use crate::token::Token;

/// One thing to write: a finished line, a child, or a list of children.
enum Item {
    /// The text of a line after its indentation.
    Line(String),
    Node(String, Option<Node>),
    List(String, Vec<Node>),
}

/// Gathers the fields of one node as items.
#[derive(Default)]
struct Collector {
    items: Vec<Item>,
}

impl Collector {
    fn line(&mut self, name: &str, value: &str) {
        self.items.push(Item::Line(format!("{name}: {value}")));
    }
}

impl Visitor for Collector {
    fn pos(&mut self, name: &'static str, pos: Pos) {
        self.line(name, &offset(pos));
    }

    fn token(&mut self, name: &'static str, token: Token) {
        self.line(name, token.as_str());
    }

    fn flag(&mut self, name: &'static str, flag: bool) {
        self.line(name, &flag.to_string());
    }

    fn dir(&mut self, name: &'static str, dir: ChanDir) {
        let value = match dir {
            ChanDir::Send => "1",
            ChanDir::Recv => "2",
            ChanDir::Both => "3",
        };
        self.line(name, value);
    }

    fn node<N: Into<Node>>(&mut self, name: &'static str, node: Option<N>) {
        let node = node.map(Into::into);
        self.items.push(Item::Node(name.to_owned(), node));
    }

    fn nodes<I: Iterator<Item = Node>>(&mut self, name: &'static str, nodes: I) {
        self.items
            .push(Item::List(name.to_owned(), nodes.collect()));
    }
}

/// `pos` as the offset Go's tool prints.
fn offset(pos: Pos) -> String {
    if pos.is_valid() {
        pos.offset().to_string()
    } else {
        "-".to_owned()
    }
}

/// Where `node` starts and ends.
fn extent(tree: &Tree, node: Node) -> String {
    format!("[{},{})", offset(tree.pos(node)), offset(tree.end(node)))
}

/// Adds what Go keeps in a node and the tree leaves in the source or in
/// its arenas: the text of names, literals and comments, and the file's
/// lists of imports and comments.
fn extras(src: &[u8], tree: &Tree, node: Node, items: &mut Vec<Item>) {
    let text = if let Node::Expr(id) = node {
        if let Expr::Ident(ident) = id.kind() {
            Some(("Name", tree.get(ident).name(src).into()))
        } else if let Expr::BasicLit(lit) = id.kind() {
            Some(("Value", tree.get(lit).value(src)))
        } else {
            None
        }
    } else if let Node::Comment(id) = node {
        Some(("Text", tree.get(id).text(src)))
    } else {
        None
    };
    if let Some((name, text)) = text {
        items.push(Item::Line(format!("{name}: {}", quote_bytes(&text))));
    }
    if matches!(node, Node::File) {
        file_extras(tree, items);
    }
}

/// Go's `File.Imports` and `File.Comments`, and the empty name of the
/// file that Go answers with when it gives up.
fn file_extras(tree: &Tree, items: &mut Vec<Item>) {
    if tree.file().name.is_none() {
        let stub = ["Name: Ident [-,-)", " NamePos: -", " Name: \"\""];
        let name = items
            .iter()
            .position(|item| matches!(item, Item::Node(name, _) if name == "Name"));
        let at = name.unwrap();
        items.splice(at..=at, stub.map(|line| Item::Line(line.to_owned())));
    }
    let imports = tree.ids::<ImportSpec>().map(SpecId::from);
    let count = tree.all::<ImportSpec>().len();
    items.push(Item::Line(format!("Imports: [{count}]")));
    for (index, spec) in imports.enumerate() {
        let extent = extent(tree, spec.into());
        items.push(Item::Line(format!(" {index}: ImportSpec {extent}")));
    }
    let comments = tree.ids::<CommentGroup>().map(Node::from);
    items.push(Item::List("Comments".to_owned(), comments.collect()));
}

/// The text of `parsed`, which was parsed from `src`. The root is the
/// expression if `expr` is set, and the file otherwise.
pub fn dump(src: &[u8], parsed: &Parsed, expr: bool) -> String {
    let tree = &parsed.tree;
    let root = if expr {
        Item::Node("Expr".to_owned(), parsed.expr.map(Node::from))
    } else {
        Item::Node("File".to_owned(), Some(Node::File))
    };
    let mut out = String::new();
    // A stack, because a tree can be deeper than recursion can go.
    let mut pending = vec![(0, root)];
    while let Some((indent, item)) = pending.pop() {
        out.extend(std::iter::repeat_n(' ', indent));
        let children = match item {
            Item::Line(line) => {
                out.push_str(&line);
                Vec::new()
            }
            Item::Node(label, None) => {
                write!(out, "{label}: nil").unwrap();
                Vec::new()
            }
            Item::Node(label, Some(node)) => {
                let mut fields = Collector::default();
                let name = visit(tree, node, &mut fields);
                extras(src, tree, node, &mut fields.items);
                write!(out, "{label}: {name} {}", extent(tree, node)).unwrap();
                fields.items
            }
            Item::List(label, nodes) => {
                write!(out, "{label}: [{}]", nodes.len()).unwrap();
                let numbered = nodes.into_iter().enumerate();
                numbered
                    .map(|(index, node)| Item::Node(index.to_string(), Some(node)))
                    .collect()
            }
        };
        out.push('\n');
        pending.extend(children.into_iter().rev().map(|child| (indent + 1, child)));
    }
    for error in &parsed.errors {
        let message = quote_bytes(error.message.as_bytes());
        writeln!(out, "error {}: {message}", error.pos).unwrap();
    }
    out
}
