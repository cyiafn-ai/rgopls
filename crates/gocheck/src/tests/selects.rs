//! What no record shows of selectors: the function types that a
//! method value and a method expression get.

use gotypes::{Lookup, Name, ObjKind, Object, Store, Type, VarKind, lookup_field_or_method};

use super::deep::checked;
use super::shapes::{function, variable};
use crate::Checked;

/// An interface with a method, a method value `v` and a method
/// expression `e` of it.
const SRC: &str = "package p\n\ntype I interface { m(x int) }\nvar i I\nvar v = i.m\nvar e = I.m\n";

#[test]
fn a_method_value_is_the_method_without_its_receiver() {
    let reads = checked(SRC, |store, checked| {
        let value = function(store, checked, "v")?;
        let params = store.types.vars(value.params).len();
        Some((value.recv, value.scope.is_some(), params))
    });
    assert_eq!(reads, Ok(Some((None, true, 1))));
}

/// The receiver of the method `m` of the type of the variable `i`.
fn receiver<'a>(store: &'a Store, checked: &Checked) -> Option<&'a Object> {
    let typ = store.objects.get(variable(store, checked, "i")?)?.typ?;
    let wanted = (Some(checked.pkg), "m");
    let Lookup::Found { obj, .. } = lookup_field_or_method(store, typ, false, wanted) else {
        return None;
    };
    let Type::Signature(at) = store.types.get(store.objects.get(obj)?.typ?) else {
        return None;
    };
    store.objects.get(store.types.signature(at).recv?)
}

#[test]
fn a_method_expression_takes_the_receiver_as_a_parameter_of_its_own() {
    let reads = checked(SRC, |store, checked| {
        let expr = function(store, checked, "e")?;
        let value = function(store, checked, "v")?;
        let [first, second] = store.types.vars(expr.params) else {
            return None;
        };
        let rest = store.types.vars(value.params).first();
        let first = store.objects.get(*first)?;
        let recv = receiver(store, checked)?;
        let is_param = matches!(
            first.kind,
            ObjKind::Var {
                kind: VarKind::Param,
                ..
            }
        );
        let at = (first.pkg == Some(checked.pkg), first.pos == recv.pos);
        let named = (first.name == Name::BLANK, is_param);
        let valid = recv.pos.is_valid() && rest == Some(second);
        Some((expr.recv, expr.scope, at, named, valid))
    });
    let all = (true, true);
    assert_eq!(reads, Ok(Some((None, None, all, all, true))));
}
