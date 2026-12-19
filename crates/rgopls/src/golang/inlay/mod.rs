//! The inlay hints of a Go file: gopls's `golang.InlayHint` and its
//! hint functions, in `internal/golang/inlay_hint.go`.

mod calls;
mod literals;
mod values;

use std::collections::HashSet;

use gocheck::FileInfo;
use gosyntax::ast::{Decl, Expr, ExprId, Node, Pos, Spec, SpecId, Stmt, StmtId, Tree};
use gosyntax::token::Token;
use gotypes::{PkgId, Spelling, Store, Type, TypeId, common_under, type_string, under};
use protocol::{Position, Range};

use super::find::{innermost, inspect};
use super::{File, objects};

/// A kind of hint that the setting `hints` turns on: gopls's
/// `settings.InlayHint`, in the order of its `allInlayHints`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Which {
    /// `assignVariableTypes`: the types of declared variables.
    AssignVariableTypes,
    /// `constantValues`: the values of constants.
    ConstantValues,
    /// `parameterNames`: the parameters that arguments are for.
    ParameterNames,
    /// `rangeVariableTypes`: the types of the variables of a range.
    RangeVariableTypes,
    /// `compositeLiteralTypes`: the types of literals that leave them
    /// out.
    CompositeLiteralTypes,
    /// `compositeLiteralFields`: the fields of struct literals.
    CompositeLiteralFields,
    /// `functionTypeParameters`: inferred type arguments.
    FunctionTypeParameters,
    /// `ignoredError`: calls whose error is dropped.
    IgnoredError,
}

impl Which {
    /// Every kind, in gopls's order.
    pub const ALL: [Self; 8] = [
        Self::AssignVariableTypes,
        Self::ConstantValues,
        Self::ParameterNames,
        Self::RangeVariableTypes,
        Self::CompositeLiteralTypes,
        Self::CompositeLiteralFields,
        Self::FunctionTypeParameters,
        Self::IgnoredError,
    ];

    /// The kind that the setting's key `name` turns on, which must be
    /// spelt exactly.
    #[must_use]
    pub fn of_setting(name: &str) -> Option<Self> {
        Some(match name {
            "assignVariableTypes" => Self::AssignVariableTypes,
            "constantValues" => Self::ConstantValues,
            "parameterNames" => Self::ParameterNames,
            "rangeVariableTypes" => Self::RangeVariableTypes,
            "compositeLiteralTypes" => Self::CompositeLiteralTypes,
            "compositeLiteralFields" => Self::CompositeLiteralFields,
            "functionTypeParameters" => Self::FunctionTypeParameters,
            "ignoredError" => Self::IgnoredError,
            _ => return None,
        })
    }

    /// Where this kind is among [`Self::ALL`].
    fn index(self) -> usize {
        Self::ALL
            .iter()
            .position(|&which| which == self)
            .unwrap_or(0)
    }
}

/// What a hint shows: LSP's `InlayHintKind`, or none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shows {
    /// No kind.
    Nothing,
    /// A type: kind 1.
    Type,
    /// A parameter: kind 2.
    Parameter,
}

/// One inlay hint: LSP's `InlayHint` with one part to its label.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Hint {
    /// Where it shows.
    pub position: Position,
    /// Its label, cut as gopls cuts it.
    pub label: String,
    /// The tooltip of the label.
    pub tooltip: Option<String>,
    /// Its kind.
    pub shows: Shows,
    /// The edits that make it part of the text.
    pub edits: Vec<(Range, String)>,
    /// Whether a space goes before it.
    pub pad_left: bool,
    /// Whether a space goes after it.
    pub pad_right: bool,
}

impl Hint {
    /// The hint `label` at `position` of the kind `shows`, padded on
    /// the left and the right as `pad` says.
    fn new(position: Position, label: &str, shows: Shows, pad: (bool, bool)) -> Self {
        Self {
            position,
            label: cut(label),
            tooltip: None,
            shows,
            edits: Vec::new(),
            pad_left: pad.0,
            pad_right: pad.1,
        }
    }
}

/// What the hints of a file read of its checked package.
#[derive(Clone, Copy, Debug)]
pub struct Typed<'a> {
    /// What the checker found in the file.
    pub info: &'a FileInfo,
    /// The types and objects.
    pub store: &'a Store,
    /// The package of the file.
    pub pkg: PkgId,
}

/// The walk over a file that finds its hints.
struct Walk<'a> {
    /// The file.
    file: &'a File,
    /// Its types.
    typed: Typed<'a>,
    /// The imports of the file that it names: x/tools'
    /// `FileQualifier`.
    renamed: Vec<(String, String)>,
    /// The specs of the `var` declarations met.
    vars: HashSet<SpecId>,
    /// Whether each kind is turned on, by [`Which::index`].
    on: [bool; 8],
    /// The hints found of each kind, by [`Which::index`].
    found: [Vec<Hint>; 8],
}

impl<'a> Walk<'a> {
    /// The tree of the file.
    const fn tree(&self) -> &'a Tree {
        self.file.tree()
    }

    /// Where `pos` is as an editor names it, or nothing where gopls's
    /// `PosPosition` fails.
    fn position(&self, pos: Pos) -> Option<Position> {
        self.file.range(pos, pos).map(|range| range.start)
    }

    /// The text of `typ` as the file writes it.
    fn type_text(&self, typ: TypeId) -> String {
        let spelling = Spelling::file(self.typed.pkg, &self.renamed);
        type_string(self.typed.store, Some(typ), spelling)
    }

    /// The type of `x`: Go's `Info.TypeOf`.
    fn type_of(&self, x: ExprId) -> Option<TypeId> {
        objects::type_of(self.typed.info, self.typed.store, x)
    }

    /// The core type of `typ`, as x/tools' `typeparams.CoreType` gives
    /// it: the underlying type of a type that is no interface, the one
    /// that every type of the type set of a type parameter has, and
    /// none for an interface.
    fn core(&self, typ: TypeId) -> Option<TypeId> {
        let store = self.typed.store;
        let below = under(store, typ)?;
        if !matches!(store.types.get(below), Type::Interface(_)) {
            return Some(below);
        }
        let parameter = matches!(store.types.get(typ), Type::TypeParam(_));
        parameter.then(|| common_under(store, typ).ok()).flatten()
    }

    /// Adds `hint` to those of the kind `which`.
    fn add(&mut self, which: Which, hint: Hint) {
        if let Some(found) = self.found.get_mut(which.index()) {
            found.push(hint);
        }
    }

    /// Notes the specs of `node` when it declares variables, for the
    /// specs that the walk meets below it.
    fn vars_of(&mut self, node: Node) {
        if let Node::Decl(decl) = node
            && let Decl::Gen(gen_decl) = decl.kind()
        {
            let gen_decl = self.tree().get(gen_decl);
            if gen_decl.tok == Token::Var {
                self.vars.extend(self.tree().list(gen_decl.specs));
            }
        }
    }

    /// Whether the kind `which` is turned on.
    fn is_on(&self, which: Which) -> bool {
        self.on.get(which.index()).copied().unwrap_or(false)
    }

    /// Finds the hints of `node`, and says that the nodes below it are
    /// looked at.
    fn node(&mut self, node: Node) -> bool {
        match node {
            Node::Expr(x) => self.expr(x),
            Node::Stmt(stmt) => self.stmt(stmt),
            Node::Decl(decl) => {
                self.vars_of(node);
                if let Decl::Gen(gen_decl) = decl.kind()
                    && self.is_on(Which::ConstantValues)
                    && self.tree().get(gen_decl).tok == Token::Const
                {
                    values::constant_values(self, self.tree().get(gen_decl).specs);
                }
            }
            Node::Spec(spec) => {
                if let Spec::Value(value) = spec.kind()
                    && self.is_on(Which::AssignVariableTypes)
                    && self.vars.contains(&spec)
                {
                    values::spec_types(self, value);
                }
            }
            Node::Field(_)
            | Node::FieldList(_)
            | Node::File
            | Node::Comment(_)
            | Node::CommentGroup(_) => {}
        }
        true
    }

    /// The hints of the expression `x`: of calls and literals.
    fn expr(&mut self, x: ExprId) {
        if let Expr::Call(call) = x.kind() {
            if self.is_on(Which::ParameterNames) {
                calls::parameter_names(self, call);
            }
            if self.is_on(Which::FunctionTypeParameters) {
                calls::type_arguments(self, call);
            }
        } else if let Expr::CompositeLit(lit) = x.kind() {
            if self.is_on(Which::CompositeLiteralTypes) {
                literals::literal_type(self, x, lit);
            }
            if self.is_on(Which::CompositeLiteralFields) {
                literals::literal_fields(self, x, lit);
            }
        }
    }

    /// The hints of the statement `stmt`: of a call whose error is
    /// dropped, a short variable declaration and a range.
    fn stmt(&mut self, stmt: StmtId) {
        if let Stmt::Expr(stmt) = stmt.kind() {
            if self.is_on(Which::IgnoredError) {
                calls::ignored_error(self, stmt);
            }
        } else if let Stmt::Assign(assign) = stmt.kind() {
            if self.is_on(Which::AssignVariableTypes) {
                values::defined_types(self, assign);
            }
        } else if let Stmt::Range(range) = stmt.kind()
            && self.is_on(Which::RangeVariableTypes)
        {
            let range = self.tree().get(range);
            values::variable_type(self, Which::RangeVariableTypes, range.key);
            values::variable_type(self, Which::RangeVariableTypes, range.value);
        }
    }
}

/// The hints of the kinds `enabled` in the part of `file` from
/// `span.0` up to `span.1`.
///
/// They are those below the innermost node that holds the part, each
/// kind in the order of a walk of the tree, the kinds in the order of
/// [`Which::ALL`]. gopls takes the kinds in the order of a Go map.
#[must_use]
pub fn hints(file: &File, typed: Typed<'_>, enabled: &[Which], span: (Pos, Pos)) -> Vec<Hint> {
    let tree = file.tree();
    let path = innermost(tree, file.src().len(), span.0, span.1);
    let Some(&root) = path.last() else {
        return Vec::new();
    };
    let mut on = [false; 8];
    for which in enabled {
        if let Some(slot) = on.get_mut(which.index()) {
            *slot = true;
        }
    }
    let mut walk = Walk {
        file,
        typed,
        renamed: file.renamed(),
        vars: HashSet::new(),
        on,
        found: Default::default(),
    };
    // A spec the walk starts at is of its declaration, which the walk
    // does not see: gopls asks the cursor's parent.
    if let [.., parent @ Node::Decl(_), Node::Spec(_)] = path.as_slice() {
        walk.vars_of(*parent);
    }
    inspect(tree, root, |node| walk.node(node));
    walk.found.into_iter().flatten().collect()
}

/// `label`, cut to 28 bytes and an ellipsis when it is longer than 31:
/// gopls's `labelPart`. A character that the cut splits becomes one
/// replacement character for each of its bytes, as Go writes it in
/// JSON.
fn cut(label: &str) -> String {
    const MOST: usize = 28;
    if label.len() <= MOST + 3 {
        return label.to_owned();
    }
    let bytes = label.as_bytes().get(..MOST).unwrap_or_default();
    let valid = std::str::from_utf8(bytes).map_or_else(|error| error.valid_up_to(), str::len);
    let mut out = label.get(..valid).unwrap_or_default().to_owned();
    for _ in valid..MOST {
        out.push(char::REPLACEMENT_CHARACTER);
    }
    out.push_str("...");
    out
}
