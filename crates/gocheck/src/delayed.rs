//! The checks that wait until every declaration is checked: what Go
//! passes to `later`, and `processDelayed`.

use gosyntax::ast::{BlockStmt, ExprId, Id, Pos};
use gotypes::{Basic, List, ObjId, Type, TypeId, deref, is_type_param, settle_type_set, settled};

use crate::ask::{comparable, type_set, under};
use crate::checker::Checker;
use crate::code::Code;
use crate::decl::valid_type_decl;
use crate::funcs::check_field_uniqueness;
use crate::instances::{SigInstance, check_instance, check_sig_instance};
use crate::operand::type_text;
use crate::recv::valid_recv;
use crate::report::{error, soft_error, span};
use crate::stmt::func_body;
use crate::typesets::{overlap, resume, settle};
use crate::union::check_terms;

/// A check that waits until every declaration is checked.
#[derive(Clone, Copy, Debug)]
pub enum Delayed {
    /// Whether `typ`, written as `expr` in `file`, can be the type of
    /// a variable.
    VarType {
        /// The file of `expr`.
        file: usize,
        /// The type as written.
        expr: ExprId,
        /// The type.
        typ: TypeId,
    },
    /// That the type which the object declares by `spec` in `file` is
    /// not inside itself in a way no value could be, Go's
    /// `validType`, and is no constraint of another package before
    /// go1.18.
    ValidType {
        /// The type name.
        obj: ObjId,
        /// The file of `spec`.
        file: usize,
        /// The type as the declaration writes it, unless the
        /// declaration has a version error.
        rhs: Option<ExprId>,
    },
    /// Whether the keys of a map type can be compared.
    MapKey {
        /// The file of `expr`.
        file: usize,
        /// The type of the keys as written.
        expr: ExprId,
        /// The type of the keys.
        key: TypeId,
    },
    /// Whether `typ`, written as `expr` in `file`, can be the type of
    /// an embedded field.
    Embedded {
        /// The file of `expr`.
        file: usize,
        /// The type as written.
        expr: ExprId,
        /// The type.
        typ: TypeId,
    },
    /// The type set of `interface`, an interface type written in
    /// `file`, unless something asked for it before.
    TypeSet {
        /// The file of the type.
        file: usize,
        /// The interface type.
        interface: TypeId,
    },
    /// Whether the terms of `union`, written as `expr` in `file`, can
    /// be terms and share no type.
    Terms {
        /// The file of `expr`.
        file: usize,
        /// The union as written.
        expr: ExprId,
        /// The union.
        union: TypeId,
    },
    /// Whether the first of `methods`, which an element at `at`
    /// brought into a type set that had the second from `other_at`,
    /// is the same method. `file` is what the checker was in when the
    /// type set was computed.
    Overlap {
        /// The file whose Go version decides.
        file: usize,
        /// Where the element is written.
        at: Pos,
        /// The method and the one of its id before it.
        methods: (ObjId, ObjId),
        /// Where the type set had that one from.
        other_at: Pos,
    },
    /// Whether the receiver `recv` of a method, whose base type is
    /// written as `base` in `file`, may have methods.
    ValidRecv {
        /// The file of `base`.
        file: usize,
        /// The base type as written.
        base: ExprId,
        /// The receiver.
        recv: ObjId,
    },
    /// Whether a field of the struct under the defined type has the
    /// name of one of its methods.
    FieldUniqueness(TypeId),
    /// Whether the instance `made`, which `expr` writes in `file`
    /// with the type arguments `targs`, has as many of them as its
    /// generic type has type parameters, each satisfying its
    /// constraint.
    Instance {
        /// The file of `expr`.
        file: usize,
        /// The index expression.
        expr: ExprId,
        /// The type arguments as they are written there.
        targs: List<TypeId>,
        /// The instance.
        made: TypeId,
    },
    /// Whether each of the type arguments `targs` of an instance of
    /// the generic function type `generic`, made at `pos` in `file`,
    /// satisfies its constraint. `index` is the index expression that
    /// writes the first of them, if any.
    Signature {
        /// The file of the instance.
        file: usize,
        /// The instance.
        inst: SigInstance,
    },
    /// The body `body` of a function or a function literal, in
    /// `file`: what Go's `funcBody` takes.
    FuncBody {
        /// The file of the body.
        file: usize,
        /// The body.
        body: Id<BlockStmt>,
        /// The signature of the function.
        sig: TypeId,
        /// The declaration that what the body refers to counts for.
        decl: Option<usize>,
        /// What `iota` is in the body, inside a constant declaration.
        iota: Option<i64>,
    },
}

/// Puts `action` off until every declaration is checked: Go's
/// `later`.
pub fn later(check: &mut Checker<'_>, action: Delayed) {
    settle(check);
    check.delayed.push(action);
}

/// Runs the checks that were put off since there were `top` of
/// them, and forgets them: Go's `processDelayed`. A statement runs
/// what it put off when it ends, and the package what is left when
/// every declaration is checked. What the checker was in the middle
/// of is the same afterwards.
pub fn process_delayed(check: &mut Checker<'_>, top: usize) {
    if check.delayed.len() <= top {
        return;
    }
    let outer = check.env.clone();
    let mut next = top;
    loop {
        settle(check);
        let Some(&action) = check.delayed.get(next) else {
            break;
        };
        next += 1;
        run(check, action);
    }
    check.delayed.truncate(top);
    resume(check, outer);
}

/// Reports the type `key` of the keys of a map, written at `expr`,
/// when its values cannot be compared.
fn check_map_key(check: &mut Checker<'_>, expr: ExprId, key: TypeId) {
    if comparable(check.store, key) {
        return;
    }
    let why = if is_type_param(check.store, key) {
        " (missing comparable constraint)"
    } else {
        ""
    };
    let msg = format!("invalid map key type {}{why}", type_text(check, key));
    error(check, span(check, expr), Code::IncomparableMapKey, msg);
}

/// Runs the check `action` that was put off.
fn run(check: &mut Checker<'_>, action: Delayed) {
    match action {
        Delayed::VarType { file, expr, typ } => {
            check.enter(file);
            check_var_type(check, expr, typ);
        }
        Delayed::ValidType { obj, file, rhs } => valid_type_decl(check, obj, file, rhs),
        Delayed::MapKey { file, expr, key } => {
            check.enter(file);
            check_map_key(check, expr, key);
        }
        Delayed::Embedded { file, expr, typ } => {
            check.enter(file);
            check_embedded(check, expr, typ);
        }
        Delayed::TypeSet { file, interface } => {
            check.enter(file);
            // A type parameter in a term may have no interface as
            // its constraint yet.
            settled(check.store, |store| settle_type_set(store, interface));
        }
        Delayed::Terms { file, expr, union } => {
            check.enter(file);
            check_terms(check, expr, union);
        }
        Delayed::Overlap {
            file,
            at,
            methods,
            other_at,
        } => {
            check.enter(file);
            overlap(check, at, methods, other_at);
        }
        Delayed::ValidRecv { file, base, recv } => {
            check.enter(file);
            valid_recv(check, span(check, base), recv);
        }
        Delayed::FieldUniqueness(named) => check_field_uniqueness(check, named),
        Delayed::Instance {
            file,
            expr,
            targs,
            made,
        } => {
            check.enter(file);
            check_instance(check, expr, targs, made);
        }
        Delayed::Signature { file, inst } => {
            check.enter(file);
            check_sig_instance(check, inst);
        }
        Delayed::FuncBody {
            file,
            body,
            sig,
            decl,
            iota,
        } => {
            check.enter(file);
            func_body(check, body, sig, (decl, iota));
        }
    }
}

/// Reports an interface that only a constraint can be where it is
/// the type of a variable: what Go's `validVarType` does later.
fn check_var_type(check: &mut Checker<'_>, expr: ExprId, typ: TypeId) {
    let Some(under) = under(check.store, typ) else {
        return;
    };
    let Type::Interface(_) = check.store.types.get(under) else {
        return;
    };
    let Some(set) = type_set(check.store, under) else {
        return;
    };
    if set.is_method_set() {
        return;
    }
    let why = if set.comparable {
        "interface is (or embeds) comparable"
    } else {
        "interface contains type constraints"
    };
    let msg = format!(
        "cannot use type {} outside a type constraint: {why}",
        type_text(check, typ)
    );
    soft_error(
        check,
        span(check, expr),
        Code::MisplacedConstraintIface,
        msg,
    );
}

/// Reports a pointer, or a pointer to an interface, as the type of
/// an embedded field: what Go's `structType` does later, when the
/// type under the field's type can be asked for.
fn check_embedded(check: &mut Checker<'_>, expr: ExprId, typ: TypeId) {
    let (base, pointer) = deref(check.store, typ);
    let under = under(check.store, base);
    let under = under.map(|under| check.store.types.get(under));
    let mut code = Code::InvalidPtrEmbed;
    let msg = match under {
        Some(Type::Basic(Basic::UnsafePointer)) => "embedded field type cannot be unsafe.Pointer",
        Some(Type::Pointer(_)) => "embedded field type cannot be a pointer",
        // Go's code for a type parameter is another one, because the
        // rule may be dropped one day.
        Some(Type::Interface(_)) if is_type_param(check.store, base) => {
            code = Code::MisplacedTypeParam;
            "embedded field type cannot be a (pointer to a) type parameter"
        }
        Some(Type::Interface(_)) if pointer => {
            "embedded field type cannot be a pointer to an interface"
        }
        Some(_) | None => return,
    };
    error(check, span(check, expr), code, msg.to_owned());
}
