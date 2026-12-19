//! Workspace symbols: gopls's `cache/symbols` (the symbols of a file,
//! from its syntax alone) and `golang/workspace_symbol.go` (the
//! matchers of a query and the ranking of what they match).

mod matcher;
mod ranked;

pub use matcher::{Matcher, Matching};
pub use ranked::{Found, Ranked, Space, Style};

use gosyntax::ast::{Decl, Expr, ExprId, Field, FuncDecl, Id, Ident, Node, Spec, Tree, unindex};
use gosyntax::token::Token;
use gotypes::expr_string;
use gounicode::lossy;
use protocol::Range;

use super::File;
use super::symbols::Kind;

/// A symbol of a file: gopls's `symbols.Symbol`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    /// The name, with the names it is declared in before it and dots
    /// between, as `T.Field`.
    pub name: String,
    /// The kind.
    pub kind: Kind,
    /// The range of its name, or of an embedded field.
    pub range: Range,
}

/// What is left to read of a type declaration: the `walkField` and
/// `walkType` of gopls's `symbolWalker`, written as a stack, since
/// types nest deeply. The top of the stack is read first.
enum Task {
    /// A field of a struct or a method or embedded type of an
    /// interface, declared in a path of names.
    Field(Id<Field>, Members, Vec<Id<Ident>>),
    /// A name of a field, its kind, its type and the path it is
    /// declared in.
    Name(Id<Ident>, Kind, ExprId, Vec<Id<Ident>>),
}

/// The kinds of the members of a struct or interface type: of an
/// embedded type, and of a named member.
#[derive(Clone, Copy)]
struct Members {
    /// The kind of an embedded type.
    unnamed: Kind,
    /// The kind of a named member.
    named: Kind,
}

/// The symbols of `file`, in the order of the text: gopls's
/// `symbolizeFile`.
///
/// Each function and method (with the name of its receiver's type in
/// front), type, variable and constant declared at the top, and the
/// fields of struct types and methods and embedded types of
/// interfaces, by the path of names they are declared in. A symbol
/// whose node has no place in the file is left out.
#[must_use]
pub fn of_file(file: &File) -> Vec<Symbol> {
    let tree = file.tree();
    let mut walk = Walk {
        file,
        tree,
        symbols: Vec::new(),
    };
    for &decl in tree.list(tree.file().decls) {
        match decl.kind() {
            Decl::Func(id) => walk.function(id),
            Decl::Gen(id) => {
                let decl = tree.get(id);
                for &spec in tree.list(decl.specs) {
                    walk.spec(spec.kind(), decl.tok == Token::Const);
                }
            }
            Decl::Bad(_) => {}
        }
    }
    walk.symbols
}

/// The symbols found so far.
struct Walk<'a> {
    file: &'a File,
    tree: &'a Tree,
    symbols: Vec<Symbol>,
}

impl Walk<'_> {
    /// The symbol of a function, or of a method by its receiver type.
    fn function(&mut self, id: Id<FuncDecl>) {
        let decl = self.tree.get(id);
        let first = decl
            .recv
            .and_then(|recv| self.tree.list(self.tree.get(recv).list).first());
        let Some(&first) = first else {
            self.declare(decl.name, Kind::Function, &[]);
            return;
        };
        let recv = receiver_name(self.tree, first.ty);
        let path: Vec<Id<Ident>> = recv.into_iter().collect();
        self.declare(decl.name, Kind::Method, &path);
    }

    /// The symbols of a spec: a type and its members, or each name of
    /// variables or constants.
    fn spec(&mut self, spec: Spec, constant: bool) {
        match spec {
            Spec::Type(id) => {
                let spec = self.tree.get(id);
                let kind = if let Expr::InterfaceType(_) = spec.ty.kind() {
                    Kind::Interface
                } else if let Expr::StructType(_) = spec.ty.kind() {
                    Kind::Struct
                } else {
                    Kind::Class
                };
                self.declare(spec.name, kind, &[]);
                self.members(spec.ty, &[spec.name]);
            }
            Spec::Value(id) => {
                let kind = if constant {
                    Kind::Constant
                } else {
                    Kind::Variable
                };
                for &name in self.tree.list(self.tree.get(id).names) {
                    self.declare(name, kind, &[]);
                }
            }
            Spec::Import(_) => {}
        }
    }

    /// The symbols of the members of the type `ty`, declared in `path`,
    /// and of their members in turn.
    fn members(&mut self, ty: ExprId, path: &[Id<Ident>]) {
        let mut tasks = Vec::new();
        self.push_fields(ty, path, &mut tasks);
        while let Some(task) = tasks.pop() {
            match task {
                Task::Field(field, members, path) => self.field(field, members, &path, &mut tasks),
                Task::Name(name, kind, ty, mut path) => {
                    self.declare(name, kind, &path);
                    path.push(name);
                    self.push_fields(ty, &path, &mut tasks);
                }
            }
        }
    }

    /// The symbol of `field` if it is embedded, and the names it
    /// declares put on `tasks`, the first on top.
    fn field(
        &mut self,
        field: Id<Field>,
        members: Members,
        path: &[Id<Ident>],
        tasks: &mut Vec<Task>,
    ) {
        let names = self.tree.list(self.tree.get(field).names);
        if names.is_empty() {
            self.embedded(field, members.unnamed, path);
        }
        let ty = self.tree.get(field).ty;
        let each = names.iter().rev();
        tasks.extend(each.map(|&name| Task::Name(name, members.named, ty, path.to_vec())));
    }

    /// Puts the fields of `ty`, if it is a struct or interface type,
    /// on `tasks`, the first on top.
    fn push_fields(&self, ty: ExprId, path: &[Id<Ident>], tasks: &mut Vec<Task>) {
        let (list, members) = if let Expr::StructType(id) = ty.kind() {
            let members = Members {
                unnamed: Kind::Field,
                named: Kind::Field,
            };
            (self.tree.get(id).fields, members)
        } else if let Expr::InterfaceType(id) = ty.kind() {
            let members = Members {
                unnamed: Kind::Interface,
                named: Kind::Method,
            };
            (self.tree.get(id).methods, members)
        } else {
            return;
        };
        let list = self.tree.get(list).list;
        let fields = (0..self.tree.list(list).len()).rev().map(|at| list.id(at));
        tasks.extend(fields.map(|field| Task::Field(field, members, path.to_vec())));
    }

    /// The symbol of the embedded field `field`: by the name it selects,
    /// or by the text of its type.
    fn embedded(&mut self, field: Id<Field>, kind: Kind, path: &[Id<Ident>]) {
        let ty = self.tree.get(field).ty;
        let name = if let Expr::Selector(selector) = ty.kind() {
            self.text(self.tree.get(selector).sel)
        } else {
            expr_string(self.tree, self.file.src(), Some(ty))
        };
        self.named(&name, kind, Node::Field(field), path);
    }

    /// Adds the symbol of the name `id`, of the kind `kind`, declared
    /// in `path`: gopls's `declare`.
    fn declare(&mut self, id: Id<Ident>, kind: Kind, path: &[Id<Ident>]) {
        let name = self.text(id);
        self.named(&name, kind, Node::Expr(id.into()), path);
    }

    /// Adds the symbol `name`, of the kind `kind`, at `node`, declared
    /// in `path`, unless `node` has no place in the file.
    fn named(&mut self, name: &str, kind: Kind, node: Node, path: &[Id<Ident>]) {
        let Some(range) = self.file.range(self.tree.pos(node), self.tree.end(node)) else {
            return;
        };
        let mut full = String::new();
        for &part in path {
            full.push_str(&self.text(part));
            full.push('.');
        }
        full.push_str(name);
        self.symbols.push(Symbol {
            name: full,
            kind,
            range,
        });
    }

    /// The text of the identifier `id`.
    fn text(&self, id: Id<Ident>) -> String {
        lossy(self.tree.get(id).name(self.file.src())).into_owned()
    }
}

/// The name of the receiver type `ty`, past parentheses, stars and
/// type parameters: the name that x/tools's `astutil.UnpackRecv`
/// gives.
fn receiver_name(tree: &Tree, ty: ExprId) -> Option<Id<Ident>> {
    let mut x = ty;
    loop {
        x = if let Expr::Paren(paren) = x.kind() {
            tree.get(paren).x
        } else if let Expr::Star(star) = x.kind() {
            tree.get(star).x
        } else {
            break;
        };
    }
    x = unindex(tree, x);
    if let Expr::Ident(name) = x.kind() {
        Some(name)
    } else {
        None
    }
}
