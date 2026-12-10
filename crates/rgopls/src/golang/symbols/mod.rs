//! The symbols of a Go file: gopls's `golang.DocumentSymbols`, which
//! reads the syntax alone.

use std::collections::HashMap;

use gosyntax::ast::{
    Decl, Expr, ExprId, Field, FieldList, FuncDecl, GenDecl, Id, Ident, Node, Spec, Tree, TypeSpec,
    ValueSpec,
};
use gosyntax::token::Token;
use gotypes::expr_string;
use gounicode::lossy;
use protocol::Range;

use super::File;

/// The kind of a symbol: the values of the LSP's `SymbolKind` that
/// gopls gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A type that is neither a struct nor an interface.
    Class,
    /// A method, or a method of an interface type.
    Method,
    /// A field of a struct, or a type an interface or struct embeds.
    Field,
    /// An interface type.
    Interface,
    /// A function.
    Function,
    /// A variable.
    Variable,
    /// A constant.
    Constant,
    /// A struct type.
    Struct,
}

impl Kind {
    /// The number of the kind in the LSP.
    #[must_use]
    pub const fn number(self) -> u8 {
        match self {
            Self::Class => 5,
            Self::Method => 6,
            Self::Field => 8,
            Self::Interface => 11,
            Self::Function => 12,
            Self::Variable => 13,
            Self::Constant => 14,
            Self::Struct => 23,
        }
    }
}

/// One symbol. Its children are in [`Symbols::all`], where several
/// symbols can share them: the fields of a struct type are the children
/// of each name declared with that type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Symbol {
    /// The name, with the receiver type in front for a method.
    pub name: String,
    /// The detail: the text of a type or signature.
    pub detail: String,
    /// The kind.
    pub kind: Kind,
    /// The range of the declaration, or none for a field that has no
    /// place in the file, which gopls answers as `0:0-0:0`.
    pub range: Option<Range>,
    /// The range of the name, or none as for `range`.
    pub selection: Option<Range>,
    /// The indexes of the children in [`Symbols::all`].
    pub children: Vec<usize>,
}

/// The symbols of a file.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Symbols {
    /// Every symbol, children before their parents.
    pub all: Vec<Symbol>,
    /// The indexes of the symbols of the file's declarations, in order.
    pub top: Vec<usize>,
}

/// What a type says of a symbol declared with it: gopls's
/// `typeDetails`.
#[derive(Clone, Debug)]
struct Details {
    kind: Kind,
    detail: String,
    children: Vec<usize>,
}

/// The symbols of `file` as gopls's `DocumentSymbols` finds them.
///
/// There is one for each function, method, type, variable and constant
/// declared at the top of the file whose name is not `_`, with the
/// fields and methods of struct and interface types as children.
///
/// A declaration whose range or name has no place in the file is left
/// out, as gopls leaves it out. gopls recurses into nested types; here
/// the types are read in a loop, children first, since a tree can be
/// 100,000 nodes deep.
#[must_use]
pub fn symbols(file: &File<'_>) -> Symbols {
    let mut out = Builder {
        file,
        tree: file.tree(),
        src: file.src(),
        symbols: Symbols::default(),
        details: HashMap::new(),
    };
    let tree = out.tree;
    for &decl in tree.list(tree.file().decls) {
        if let Decl::Func(id) = decl.kind() {
            out.function(id);
        } else if let Decl::Gen(id) = decl.kind() {
            out.general(id);
        }
    }
    out.symbols
}

/// The symbols found so far, and what the struct and interface types
/// read so far give the symbols declared with them.
struct Builder<'a> {
    file: &'a File<'a>,
    tree: &'a Tree,
    src: &'a [u8],
    symbols: Symbols,
    details: HashMap<ExprId, Details>,
}

impl Builder<'_> {
    /// The symbols of the specs of the declaration `id`: types, then
    /// each name of variables and constants.
    fn general(&mut self, id: Id<GenDecl>) {
        let tree = self.tree;
        let decl = tree.get(id);
        for &spec in tree.list(decl.specs) {
            if let Spec::Type(id) = spec.kind() {
                self.type_spec(id);
            } else if let Spec::Value(id) = spec.kind() {
                self.values(id, decl.tok == Token::Const);
            }
        }
    }

    /// The symbol of the function declaration `id`, unless it is named
    /// `_` or has no place: gopls's `funcSymbol`.
    fn function(&mut self, id: Id<FuncDecl>) {
        let tree = self.tree;
        let decl = tree.get(id);
        let Some((range, selection)) = self.placed(Node::Decl(id.into()), decl.name) else {
            return;
        };
        let mut name = self.name(decl.name);
        let recv = decl.recv.map(|recv| tree.get(recv).list);
        if let Some(&first) = recv.and_then(|list| tree.list(list).first()) {
            let ty = expr_string(tree, self.src, Some(first.ty));
            name = format!("({ty}).{name}");
        }
        let kind = if recv.is_some() {
            Kind::Method
        } else {
            Kind::Function
        };
        let detail = expr_string(tree, self.src, Some(decl.ty.into()));
        let details = Details {
            kind,
            detail,
            children: Vec::new(),
        };
        self.top(name, details, range, selection);
    }

    /// The symbol of the type spec `id`, unless it is named `_` or has
    /// no place: gopls's `typeSymbol`.
    fn type_spec(&mut self, id: Id<TypeSpec>) {
        let spec = self.tree.get(id);
        if let Some((range, selection)) = self.placed(id.into(), spec.name) {
            let details = self.details(spec.ty);
            self.top(self.name(spec.name), details, range, selection);
        }
    }

    /// The symbols of the names of the value spec `id` other than `_`:
    /// gopls's `varSymbol`.
    fn values(&mut self, id: Id<ValueSpec>, constant: bool) {
        let tree = self.tree;
        let spec = tree.get(id);
        for &name in tree.list(spec.names) {
            let Some((range, selection)) = self.placed(Node::Spec(id.into()), name) else {
                continue;
            };
            let kind = if constant {
                Kind::Constant
            } else {
                Kind::Variable
            };
            let details = spec.ty.map_or_else(
                || Details {
                    kind,
                    detail: String::new(),
                    children: Vec::new(),
                },
                |ty| Details {
                    kind,
                    ..self.details(ty)
                },
            );
            self.top(self.name(name), details, range, selection);
        }
    }

    /// The ranges of `node` and of its name `name`, unless the name is
    /// `_` or either range has no place in the file.
    fn placed(&self, node: Node, name: Id<Ident>) -> Option<(Range, Range)> {
        if self.tree.get(name).name(self.src) == b"_" {
            return None;
        }
        Some((self.range(node)?, self.range(Node::Expr(name.into()))?))
    }

    /// The range of `node`: gopls's `NodeRange`.
    fn range(&self, node: Node) -> Option<Range> {
        self.file.range(self.tree.pos(node), self.tree.end(node))
    }

    /// The name of the identifier `id`, as Go's JSON encoder writes it.
    fn name(&self, id: Id<Ident>) -> String {
        lossy(self.tree.get(id).name(self.src)).into_owned()
    }

    /// Adds a symbol of a declaration.
    fn top(&mut self, name: String, details: Details, range: Range, selection: Range) {
        let at = self.push(name, details, Some(range), Some(selection));
        self.symbols.top.push(at);
    }

    /// Adds a symbol and gives its index.
    fn push(
        &mut self,
        name: String,
        details: Details,
        range: Option<Range>,
        selection: Option<Range>,
    ) -> usize {
        let Details {
            kind,
            detail,
            children,
        } = details;
        self.symbols.all.push(Symbol {
            name,
            detail,
            kind,
            range,
            selection,
            children,
        });
        self.symbols.all.len() - 1
    }

    /// What the type `ty` gives a symbol declared with it: gopls's
    /// `typeDetails`. The struct and interface types inside it are read
    /// first, innermost first.
    fn details(&mut self, ty: ExprId) -> Details {
        let mut pending = vec![(ty, false)];
        while let Some((at, ready)) = pending.pop() {
            if self.details.contains_key(&at) || fields_of(self.tree, at).is_none() {
                continue;
            }
            if ready {
                let details = self.composite(at);
                self.details.insert(at, details);
                continue;
            }
            pending.push((at, true));
            let members = fields_of(self.tree, at).unwrap_or_default();
            for field in self.tree.list(self.tree.get(members.list).list) {
                pending.push((field.ty, false));
            }
        }
        self.known(ty)
    }

    /// What `ty` gives a symbol, where any struct or interface type in
    /// it was read.
    fn known(&self, ty: ExprId) -> Details {
        self.details.get(&ty).cloned().unwrap_or_else(|| Details {
            kind: Kind::Class,
            detail: expr_string(self.tree, self.src, Some(ty)),
            children: Vec::new(),
        })
    }

    /// The details of the struct or interface type `ty`, whose field
    /// types were read: gopls's `typeDetails` with `fieldListSymbols`.
    fn composite(&mut self, ty: ExprId) -> Details {
        let tree = self.tree;
        let Members { list, interface } = fields_of(tree, ty).unwrap_or_default();
        let list = tree.get(list).list;
        let mut children = Vec::new();
        for (at, field) in tree.list(list).iter().enumerate() {
            self.field(list.id(at), field, interface, &mut children);
        }
        let (kind, word) = if interface {
            (Kind::Interface, "interface")
        } else {
            (Kind::Struct, "struct")
        };
        let inside = if children.is_empty() { "" } else { "..." };
        Details {
            kind,
            detail: format!("{word}{{{inside}}}"),
            children,
        }
    }

    /// The symbols of one field of a struct or interface type: one for
    /// each name, or one for an embedded type.
    fn field(&mut self, id: Id<Field>, field: &Field, interface: bool, out: &mut Vec<usize>) {
        let Details {
            detail, children, ..
        } = self.known(field.ty);
        let tree = self.tree;
        if field.names.is_empty() {
            let ty = Node::Expr(field.ty);
            let (name, detail, selection) = embedded(tree, field.ty).map_or_else(
                || (detail.clone(), String::new(), ty),
                |ident| (self.name(ident), detail.clone(), Node::Expr(ident.into())),
            );
            let details = Details {
                kind: Kind::Field,
                detail,
                children,
            };
            let (range, selection) = (self.range(ty), self.range(selection));
            out.push(self.push(name, details, range, selection));
            return;
        }
        let kind = if interface { Kind::Method } else { Kind::Field };
        for &name in tree.list(field.names) {
            let details = Details {
                kind,
                detail: detail.clone(),
                children: children.clone(),
            };
            let range = self.range(Node::Field(id));
            let selection = self.range(Node::Expr(name.into()));
            out.push(self.push(self.name(name), details, range, selection));
        }
    }
}

/// The fields of a struct type or the methods of an interface type.
#[derive(Clone, Copy, Debug, Default)]
struct Members {
    /// The list.
    list: Id<FieldList>,
    /// Whether the type is an interface type.
    interface: bool,
}

/// The members of `ty` if it is a struct or interface type.
fn fields_of(tree: &Tree, ty: ExprId) -> Option<Members> {
    if let Expr::StructType(id) = ty.kind() {
        let list = tree.get(id).fields;
        Some(Members {
            list,
            interface: false,
        })
    } else if let Expr::InterfaceType(id) = ty.kind() {
        let list = tree.get(id).methods;
        Some(Members {
            list,
            interface: true,
        })
    } else {
        None
    }
}

/// The name of the type that `ty` embeds, if it names one: gopls's
/// `embeddedIdent`, which sees through a `*`, type arguments and a
/// package name.
fn embedded(tree: &Tree, ty: ExprId) -> Option<Id<Ident>> {
    let mut x = ty;
    if let Expr::Star(star) = x.kind() {
        x = tree.get(star).x;
    }
    if let Expr::Index(index) = x.kind() {
        x = tree.get(index).x;
    } else if let Expr::IndexList(index) = x.kind() {
        x = tree.get(index).x;
    }
    if let Expr::Ident(ident) = x.kind() {
        return Some(ident);
    }
    if let Expr::Selector(selector) = x.kind() {
        let selector = tree.get(selector);
        if let Expr::Ident(_) = selector.x.kind() {
            return Some(selector.sel);
        }
    }
    None
}

#[cfg(test)]
mod tests;
