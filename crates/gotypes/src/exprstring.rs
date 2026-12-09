//! The text of an expression as an error shows it: Go's `ExprString`.
//!
//! The text is shortened where Go shortens it: a function literal is
//! its type and the word `literal`, and a composite literal shows
//! that it has elements, not which.
//!
//! Go's writer calls itself for each expression inside one. This one
//! does too, as deep as [`DEEP`], and keeps a list of what is left to
//! write from there on, because a source can be nested 100,000 deep.

use gosyntax::ast::{
    BasicLit, BinaryExpr, CallExpr, ChanDir, ChanType, CompositeLit, Expr, ExprId, Field,
    FieldList, FuncType, Id, Ident, SliceExpr, Tree,
};
use gounicode::lossy;

/// What Go writes for no expression.
const NONE: &str = "(ast: <nil>)";

/// How deep an expression is written by the writer calling itself.
/// Deeper ones are written from a list, so that the stack does not
/// decide how deep a source may be nested.
const DEEP: u32 = 160;

/// How many bytes a text has room for at first: Go's buffer starts
/// with as many, and most texts fit.
const ROOM: usize = 64;

/// A piece of the text of an expression that is made of pieces.
#[derive(Clone, Copy)]
enum Piece<'a> {
    /// An expression.
    Expr(ExprId),
    /// The name of an identifier.
    Name(Id<Ident>),
    /// The parameters and the results of a function type.
    Signature(Id<FuncType>),
    /// A field of a struct, of an interface where the flag is set, or
    /// of a list of parameters.
    Field(&'a Field, bool),
}

/// A piece that waits.
#[derive(Clone, Copy)]
enum Step<'a> {
    /// A text as it is.
    Text(&'static str),
    Piece(Piece<'a>),
}

/// Go's `WriteExpr`. It says the pieces of an expression in their
/// order, and a piece is written at once, by the writer calling
/// itself as Go's does, down to [`DEEP`]. Below that the pieces wait
/// in a list.
struct Writer<'a> {
    tree: &'a Tree,
    /// The source the tree was parsed from, which has the names.
    src: &'a [u8],
    out: &'a mut Vec<u8>,
    /// How many pieces the one that is written is inside.
    depth: u32,
    /// The depth from which the pieces wait: [`DEEP`], or less for a
    /// test.
    deep: u32,
    /// Whether the pieces wait in `todo`.
    waiting: bool,
    /// The pieces that wait, the next one last.
    todo: Vec<Step<'a>>,
    /// Where in `todo` the pieces start that the piece being written
    /// has said.
    said: usize,
}

impl<'a> Writer<'a> {
    /// Whether a piece that is said now has to wait for one before it.
    const fn behind(&self) -> bool {
        self.todo.len() > self.said
    }

    /// Says that `piece` is the next piece.
    fn emit(&mut self, piece: Piece<'a>) {
        if self.waiting {
            self.todo.push(Step::Piece(piece));
        } else if self.depth >= self.deep {
            self.unwind(piece);
        } else {
            self.depth += 1;
            self.write(piece);
            self.depth -= 1;
        }
    }

    /// Says that `text` is the next piece. It waits only behind a
    /// piece that waits.
    #[inline]
    fn text(&mut self, text: &'static str) {
        if self.behind() {
            self.todo.push(Step::Text(text));
        } else {
            self.out.extend_from_slice(text.as_bytes());
        }
    }

    /// Says that the name of `ident` is the next piece.
    fn named(&mut self, ident: Id<Ident>) {
        if self.behind() {
            self.todo.push(Step::Piece(Piece::Name(ident)));
        } else {
            self.name(ident);
        }
    }

    /// Says that the expression `x` is the next piece: `emit`, written
    /// out for the piece that is said most, which spares the writer a
    /// twentieth of its work.
    fn sub(&mut self, x: ExprId) {
        if self.waiting {
            self.todo.push(Step::Piece(Piece::Expr(x)));
        } else if self.depth >= self.deep {
            self.unwind(Piece::Expr(x));
        } else {
            self.depth += 1;
            self.expr(x);
            self.depth -= 1;
        }
    }

    /// An expression that a node may not have.
    fn opt(&mut self, x: Option<ExprId>) {
        if let Some(x) = x {
            self.sub(x);
        }
    }

    /// An expression that Go writes as nil when it is missing.
    fn or_none(&mut self, x: Option<ExprId>) {
        match x {
            Some(x) => self.sub(x),
            None => self.text(NONE),
        }
    }

    /// Writes `first` and all that is inside it without calling
    /// itself: a piece says its pieces, which wait in their order
    /// before the ones that waited already.
    fn unwind(&mut self, first: Piece<'a>) {
        self.waiting = true;
        self.todo.push(Step::Piece(first));
        while let Some(step) = self.todo.pop() {
            match step {
                Step::Text(text) => self.out.extend_from_slice(text.as_bytes()),
                Step::Piece(piece) => self.unfold(piece),
            }
        }
        self.waiting = false;
    }

    /// Writes what `piece` starts with and lets the rest of it wait,
    /// the first of it last.
    fn unfold(&mut self, piece: Piece<'a>) {
        self.said = self.todo.len();
        self.write(piece);
        if let Some(said) = self.todo.get_mut(self.said..) {
            said.reverse();
        }
    }

    fn write(&mut self, piece: Piece<'a>) {
        match piece {
            Piece::Expr(x) => self.expr(x),
            Piece::Name(ident) => self.name(ident),
            Piece::Signature(signature) => self.signature(signature),
            Piece::Field(field, interface) => self.field(field, interface),
        }
    }

    /// `items` as `say` says each, with `sep` between two.
    fn listed<I: Iterator>(
        &mut self,
        items: I,
        sep: &'static str,
        say: impl Fn(&mut Self, I::Item),
    ) {
        for (at, item) in items.enumerate() {
            if at > 0 {
                self.text(sep);
            }
            say(self, item);
        }
    }

    fn exprs(&mut self, exprs: &[ExprId]) {
        self.listed(exprs.iter().copied(), ", ", Self::sub);
    }

    fn fields(&mut self, fields: &'a [Field], sep: &'static str, interface: bool) {
        self.listed(fields.iter(), sep, |writer, field| {
            writer.emit(Piece::Field(field, interface));
        });
    }

    /// The names of a field, then its type. A method of an interface is
    /// its name and its signature.
    fn field(&mut self, field: &Field, interface: bool) {
        let names = self.tree.list(field.names);
        self.listed(names.iter().copied(), ", ", Self::named);
        if let Expr::FuncType(signature) = field.ty.kind()
            && interface
        {
            self.emit(Piece::Signature(signature));
        } else {
            if !field.names.is_empty() {
                self.text(" ");
            }
            self.sub(field.ty);
        }
    }

    /// The parameters in parentheses, then the results: one without a
    /// name as it is, more or named ones in parentheses.
    fn signature(&mut self, signature: Id<FuncType>) {
        let tree = self.tree;
        let signature = tree.get(signature);
        self.text("(");
        self.fields(tree.list(tree.get(signature.params).list), ", ", false);
        self.text(")");
        let results = signature.results.map(|results| tree.get(results).list);
        let results = results.map_or(&[][..], |list| tree.list(list));
        if let [only] = results
            && only.names.is_empty()
        {
            self.text(" ");
            self.sub(only.ty);
        } else if !results.is_empty() {
            self.text(" (");
            self.fields(results, ", ", false);
            self.text(")");
        }
    }

    /// A slice expression. The second colon is written when the source
    /// has it.
    fn slice(&mut self, x: SliceExpr) {
        self.sub(x.x);
        self.text("[");
        self.opt(x.low);
        self.text(":");
        self.opt(x.high);
        if x.slice3 {
            self.text(":");
            self.opt(x.max);
        }
        self.text("]");
    }

    fn call(&mut self, call: CallExpr) {
        self.sub(call.fun);
        self.text("(");
        self.exprs(self.tree.list(call.args));
        let dots = call.ellipsis.is_valid();
        self.text(if dots { "...)" } else { ")" });
    }

    /// An index, or type arguments, in brackets after `x`.
    fn index(&mut self, x: ExprId, indices: &[ExprId]) {
        self.sub(x);
        self.text("[");
        self.exprs(indices);
        self.text("]");
    }

    /// `open`, the fields of a struct or the methods and embedded types
    /// of an interface, and a closing brace.
    fn braced(&mut self, open: &'static str, fields: Id<FieldList>, interface: bool) {
        self.text(open);
        self.fields(self.tree.list(self.tree.get(fields).list), "; ", interface);
        self.text("}");
    }

    /// `open`, an expression if there is one and a closing bracket,
    /// then another expression: an array type and a map type.
    fn bracketed(&mut self, open: &'static str, inside: Option<ExprId>, after: ExprId) {
        self.text(open);
        self.opt(inside);
        self.text("]");
        self.sub(after);
    }

    fn chan(&mut self, chan: ChanType) {
        self.text(match chan.dir {
            ChanDir::Send => "chan<- ",
            ChanDir::Recv => "<-chan ",
            ChanDir::Both => "chan ",
        });
        self.sub(chan.value);
    }

    /// A composite literal shows that it has elements, not which.
    fn composite(&mut self, literal: CompositeLit) {
        self.or_none(literal.ty);
        self.text(if literal.elts.is_empty() {
            "{}"
        } else {
            "{…}"
        });
    }

    fn binary(&mut self, binary: BinaryExpr) {
        self.sub(binary.x);
        self.text(" ");
        self.text(binary.op.as_str());
        self.text(" ");
        self.sub(binary.y);
    }

    /// `before` and an expression if there is one.
    fn prefixed(&mut self, before: &'static str, x: Option<ExprId>) {
        self.text(before);
        self.opt(x);
    }

    /// `x`, then `before`, an expression that Go writes as nil when it
    /// is missing, and a closing parenthesis.
    fn parenthesized(&mut self, x: Option<ExprId>, before: &'static str, inside: Option<ExprId>) {
        self.opt(x);
        self.text(before);
        self.or_none(inside);
        self.text(")");
    }

    fn expr(&mut self, x: ExprId) {
        let tree = self.tree;
        match x.kind() {
            Expr::Bad(_) => self.out.extend_from_slice(b"(ast: *ast.BadExpr)"),
            Expr::KeyValue(_) => self.out.extend_from_slice(b"(ast: *ast.KeyValueExpr)"),
            Expr::Ident(id) => self.name(id),
            Expr::Ellipsis(id) => self.prefixed("...", tree.get(id).elt),
            Expr::BasicLit(id) => self.literal(tree.get(id)),
            Expr::FuncLit(id) => {
                self.text("(func");
                self.emit(Piece::Signature(tree.get(id).ty));
                self.text(" literal)");
            }
            Expr::CompositeLit(id) => self.composite(tree.get(id)),
            Expr::Paren(id) => self.parenthesized(None, "(", Some(tree.get(id).x)),
            Expr::Selector(id) => {
                self.sub(tree.get(id).x);
                self.text(".");
                self.named(tree.get(id).sel);
            }
            Expr::Index(id) => self.index(tree.get(id).x, &[tree.get(id).index]),
            Expr::IndexList(id) => self.index(tree.get(id).x, tree.list(tree.get(id).indices)),
            Expr::Slice(id) => self.slice(tree.get(id)),
            Expr::TypeAssert(id) => self.parenthesized(Some(tree.get(id).x), ".(", tree.get(id).ty),
            Expr::Call(id) => self.call(tree.get(id)),
            Expr::Star(id) => self.prefixed("*", Some(tree.get(id).x)),
            Expr::Unary(id) => self.prefixed(tree.get(id).op.as_str(), Some(tree.get(id).x)),
            Expr::Binary(id) => self.binary(tree.get(id)),
            Expr::ArrayType(id) => self.bracketed("[", tree.get(id).len, tree.get(id).elt),
            Expr::StructType(id) => self.braced("struct{", tree.get(id).fields, false),
            Expr::FuncType(id) => {
                self.text("func");
                self.emit(Piece::Signature(id));
            }
            Expr::InterfaceType(id) => self.braced("interface{", tree.get(id).methods, true),
            Expr::MapType(id) => self.bracketed("map[", Some(tree.get(id).key), tree.get(id).value),
            Expr::ChanType(id) => self.chan(tree.get(id)),
        }
    }

    /// A name is written when it is said: the pieces before it are
    /// written by then.
    fn name(&mut self, ident: Id<Ident>) {
        let name = self.tree.get(ident).name(self.src);
        self.out.extend_from_slice(name);
    }

    /// A literal as the source has it.
    fn literal(&mut self, literal: BasicLit) {
        self.out.extend_from_slice(&literal.value(self.src));
    }
}

/// Writes the expression `x` to `out` as Go's `WriteExpr` does.
///
/// `tree` holds `x` and was parsed from `src`. The text is the source
/// without its blanks and comments, shortened for a function literal
/// and a composite literal. For no expression it is what Go writes
/// for a nil one.
///
/// The bytes are Go's, so a literal with bytes that are no UTF-8 has
/// them here too. [`expr_string`] makes a text of them.
pub fn write_expr(out: &mut Vec<u8>, tree: &Tree, src: &[u8], x: Option<ExprId>) {
    write_within(DEEP, out, (tree, src), x);
}

/// [`write_expr`] for the tree and its source `of`, with the writer
/// calling itself `deep` deep and no deeper.
pub fn write_within(deep: u32, out: &mut Vec<u8>, of: (&Tree, &[u8]), x: Option<ExprId>) {
    let (tree, src) = of;
    let mut writer = Writer {
        tree,
        src,
        out,
        depth: 0,
        deep,
        waiting: false,
        todo: Vec::new(),
        said: 0,
    };
    writer.or_none(x);
}

/// The text of the expression `x`, as Go's `ExprString`: see
/// [`write_expr`].
///
/// A byte that is no UTF-8 is U+FFFD in the text, which is how Go's
/// JSON encoder sends the text to an editor.
#[must_use]
pub fn expr_string(tree: &Tree, src: &[u8], x: Option<ExprId>) -> String {
    let leaf = x.is_none_or(|x| matches!(x.kind(), Expr::Ident(_) | Expr::BasicLit(_)));
    let mut out = Vec::with_capacity(if leaf { 0 } else { ROOM });
    write_expr(&mut out, tree, src, x);
    String::from_utf8(out).unwrap_or_else(|error| lossy(error.as_bytes()).into_owned())
}
