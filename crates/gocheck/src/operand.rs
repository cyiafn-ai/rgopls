//! What an expression is once it is checked: Go's `operand`.

use goconstant::{Value, make_unknown};
use gosyntax::ast::{ExprId, Pos};
use gotypes::{
    Basic, Builtin, Type, TypeId, expr_string, has_empty_type_set, is_typed, is_valid, type_string,
    unalias, write_expr, write_type,
};

use crate::ask::under;
use crate::checker::Checker;

/// What kind of thing an operand is: Go's `operandMode`, with Go's
/// numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Mode {
    /// The operand is invalid.
    #[default]
    Invalid,
    /// No value: the result of a call of a function without results.
    NoValue,
    /// A built-in function.
    Builtin,
    /// A type.
    TypeExpr,
    /// A constant. Its type is a basic type.
    Constant,
    /// A variable that has an address.
    Variable,
    /// An index expression of a map.
    MapIndex,
    /// A computed value.
    Value,
    /// The nil value. Only Go's compiler has this mode.
    NilValue,
    /// A value that can be used with a second, boolean result.
    CommaOk,
    /// A value whose second result is an error.
    CommaErr,
    /// A cgo function.
    CgoFunc,
}

impl Mode {
    /// Go's number of the mode and what Go calls it in a message.
    const fn described(self) -> (u8, &'static str) {
        match self {
            Self::Invalid => (0, "invalid operand"),
            Self::NoValue => (1, "no value"),
            Self::Builtin => (2, "built-in"),
            Self::TypeExpr => (3, "type"),
            Self::Constant => (4, "constant"),
            Self::Variable => (5, "variable"),
            Self::MapIndex => (6, "map index expression"),
            Self::Value => (7, "value"),
            Self::NilValue => (8, "nil"),
            Self::CommaOk => (9, "comma, ok expression"),
            Self::CommaErr => (10, "comma, error expression"),
            Self::CgoFunc => (11, "cgo function"),
        }
    }

    /// Go's number of the mode.
    #[must_use]
    pub const fn number(self) -> u8 {
        self.described().0
    }

    /// What Go calls the mode in a message.
    #[must_use]
    pub const fn text(self) -> &'static str {
        self.described().1
    }

    /// Whether an operand of the mode has a type that a message
    /// names.
    const fn is_typed_value(self) -> bool {
        !matches!(
            self,
            Self::Invalid | Self::NoValue | Self::Builtin | Self::TypeExpr
        )
    }
}

/// An expression after it is checked: Go's `operand`.
#[derive(Clone, Debug)]
pub struct Operand {
    /// What the operand is.
    pub mode: Mode,
    /// The expression, once it is known.
    pub expr: Option<ExprId>,
    /// The type. The invalid type where Go has none.
    pub typ: TypeId,
    /// The value of a constant, and the unknown value otherwise.
    pub val: Value,
    /// Which built-in function it is.
    pub id: Option<Builtin>,
    /// The name that Go gives an operand that stands for one of the
    /// values of an expression, instead of an expression, and the
    /// place of that expression. None for every other operand.
    pub stand_in: Option<(StandIn, Pos)>,
}

/// An operand that stands for one of the values of an expression with
/// more than one: Go's `multiExpr` gives it a name of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StandIn {
    /// The second value of a map index, a receive or an assertion,
    /// which says whether the first is there.
    OkValue,
    /// The value with this number, from 1, of a call.
    Result(usize),
}

impl StandIn {
    /// The name, as Go's `nth` writes the number of a result.
    pub fn text(self) -> String {
        match self {
            Self::OkValue => OK_VALUE.to_owned(),
            Self::Result(n) => {
                let ext = match n {
                    1 => "st",
                    2 => "nd",
                    3 => "rd",
                    _ => "th",
                };
                format!("{n}{ext} function result")
            }
        }
    }
}

impl Operand {
    /// An invalid operand: Go's zero operand.
    pub const fn new() -> Self {
        Self {
            mode: Mode::Invalid,
            expr: None,
            typ: Basic::Invalid.id(),
            val: make_unknown(),
            id: None,
            stand_in: None,
        }
    }

    /// Whether the operand is not invalid.
    pub fn is_valid(&self) -> bool {
        self.mode != Mode::Invalid
    }

    /// Makes the operand invalid.
    pub const fn invalidate(&mut self) {
        self.mode = Mode::Invalid;
    }

    /// Whether the operand is `nil`: Go's `isNil` for `go/types`,
    /// where nil is a value of the untyped nil type.
    pub fn is_nil(&self) -> bool {
        self.mode == Mode::Value && self.typ == Basic::UntypedNil.id()
    }

    /// Whether the operand is a constant.
    pub fn is_const(&self) -> bool {
        self.mode == Mode::Constant
    }
}

/// The name that Go gives the second value of an expression that
/// says whether the first is there.
const OK_VALUE: &str = "ok value of (comma, ok) expression";

/// What Go calls a type by the kind of its underlying type, and
/// nothing for a basic type: Go's `compositeKind`.
pub const fn composite_kind(node: Type) -> &'static str {
    match node {
        Type::Basic(_) | Type::Named(_) | Type::Alias(_) | Type::TypeParam(_) => "",
        Type::Array(_) => "array",
        Type::Slice(_) => "slice",
        Type::Struct(_) => "struct",
        Type::Pointer(_) => "pointer",
        Type::Signature(_) => "func",
        Type::Interface(_) => "interface",
        Type::Map(_) => "map",
        Type::Chan(_) => "chan",
        Type::Tuple(_) => "tuple",
        Type::Union(_) => "union",
    }
}

/// The text of the type `typ` in a message of this package.
pub fn type_text(check: &Checker<'_>, typ: TypeId) -> String {
    type_string(check.store, Some(typ), check.qualifier())
}

/// What stands for a byte of the source that is no UTF-8 in a text
/// for a message, until the message is reported: Go counts such
/// bytes when it strips a message (`report`), and then the editor
/// gets U+FFFD for each. The character is none that text is written
/// with, and a source that has it all the same loses it in a message
/// of a package that also has such a byte.
pub const NOT_UTF8: char = '\u{FDD0}';

/// The text of the expression `x` of the file that is checked:
/// Go's `ExprString`, with [`NOT_UTF8`] for a byte that is no UTF-8.
pub fn expr_text(check: &Checker<'_>, x: Option<ExprId>) -> String {
    let source = check.env.source;
    let text = expr_string(&source.parsed.tree, source.src, x);
    // The first byte of U+FFFD, which nearly no text has.
    if !text.as_bytes().contains(&0xEF) {
        return text;
    }
    let mut raw = Vec::with_capacity(text.len());
    write_expr(&mut raw, &source.parsed.tree, source.src, x);
    source_text(check, &raw)
}

/// The bytes `raw` of the source as text for a message, with
/// [`NOT_UTF8`] for a byte that is no UTF-8.
pub fn source_text(check: &Checker<'_>, raw: &[u8]) -> String {
    let mut text = String::with_capacity(raw.len());
    for chunk in raw.utf8_chunks() {
        text.push_str(chunk.valid());
        text.extend(chunk.invalid().iter().map(|_| NOT_UTF8));
        check
            .not_utf8
            .set(check.not_utf8.get() || !chunk.invalid().is_empty());
    }
    text
}

/// The kind of the underlying type of `typ`: Go's `compositeKind`.
pub fn kind_of(check: &mut Checker<'_>, typ: TypeId) -> &'static str {
    let under = under(check.store, typ);
    under.map_or("", |under| composite_kind(check.store.types.get(under)))
}

/// The expression of the operand `x` as written, or the name that
/// stands in for it: what Go prints of `x.expr`.
pub fn written(check: &Checker<'_>, x: &Operand) -> String {
    match (x.expr, x.stand_in) {
        (None, Some((stand_in, _))) => stand_in.text(),
        (expr, _) => expr_text(check, expr),
    }
}

/// What a message says of the operand `x`: Go's `operandString`.
///
/// The expression comes first and the rest follows in parentheses:
/// the mode, the value of a constant unless the expression says
/// it, and the type.
pub fn operand_text(check: &mut Checker<'_>, x: &Operand) -> String {
    if x.is_nil() {
        return "nil".to_owned();
    }
    let expr = match (x.expr, x.mode) {
        (Some(_), _) => expr_text(check, x.expr),
        (None, _) if let Some((stand_in, _)) = x.stand_in => stand_in.text(),
        (None, Mode::Builtin) => x.id.map_or("", Builtin::name).to_owned(),
        (None, Mode::TypeExpr) => type_text(check, x.typ),
        (None, Mode::Constant) => x.val.to_string(),
        (None, _) => String::new(),
    };
    let mut out = String::with_capacity(expr.len() + 48);
    if !expr.is_empty() {
        out.push_str(&expr);
        out.push_str(" (");
    }
    let untyped = x.mode.is_typed_value() && !is_typed(check.store, x.typ);
    if untyped && let Type::Basic(basic) = check.store.types.get(x.typ) {
        out.push_str(basic.name());
        out.push(' ');
    }
    out.push_str(x.mode.text());
    if x.is_const() {
        let val = x.val.to_string();
        if !says(check, x, &expr, &val) {
            out.push(' ');
            out.push_str(&val);
        }
    }
    if x.mode.is_typed_value() && !untyped {
        write_typed(check, &mut out, x.typ);
    }
    if !expr.is_empty() {
        out.push(')');
    }
    out
}

/// Whether the text `expr` of the operand `x` is the text `val` of
/// its value byte for byte. A message shows a byte that is no
/// UTF-8 as U+FFFD, and Go compares before that.
fn says(check: &Checker<'_>, x: &Operand, expr: &str, val: &str) -> bool {
    if expr != val {
        return false;
    }
    let mut raw = Vec::with_capacity(expr.len());
    let source = check.env.source;
    if x.expr.is_some() {
        write_expr(&mut raw, &source.parsed.tree, source.src, x.expr);
    }
    x.expr.is_none() || raw == val.as_bytes()
}

/// Appends what Go says of the type of an operand: `of type` and
/// the type, with the kind of a named type before it and the
/// constraint of a type parameter after it, or that the type is
/// invalid, which an alias can be. No value has a generic type, so
/// Go's word for that is not built.
fn write_typed(check: &mut Checker<'_>, out: &mut String, typ: TypeId) {
    if !is_valid(check.store, typ) {
        out.push_str(" with invalid type");
        return;
    }
    out.push_str(" of ");
    let param = if let Type::TypeParam(param) = check.store.types.get(unalias(check.store, typ)) {
        Some(param)
    } else {
        None
    };
    let named = matches!(check.store.types.get(typ), Type::Alias(_) | Type::Named(_));
    if named && param.is_none() {
        let kind = kind_of(check, typ);
        let basic = under(check.store, typ);
        let basic = basic.map(|under| check.store.types.get(under));
        let what = match basic {
            Some(Type::Basic(basic)) => basic.name(),
            Some(_) | None => kind,
        };
        out.push_str(what);
        out.push(' ');
    }
    out.push_str("type ");
    write_type(check.store, out, Some(typ), check.qualifier());
    if param.is_some() {
        out.push_str(" constrained by ");
        write_type(
            check.store,
            out,
            param.and_then(|param| param.bound),
            check.qualifier(),
        );
        if has_empty_type_set(check.store, typ) {
            out.push_str(" with empty type set");
        }
    }
}
