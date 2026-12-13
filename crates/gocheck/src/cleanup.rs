//! What the checker does with the types it made once every
//! declaration is checked: Go's `cleanup` and the `cleanup` of each
//! kind of type.

use gotypes::{
    Places, Store, Type, TypeId, settle_bound, settle_declared, settle_type_set, settled,
};

use crate::checker::Checker;
use crate::typesets::settle;

/// Lets go of the instance `typ`, if it is one: Go's checker forgets
/// it, and what expands it from here on has no checker. `false` for
/// a type that is no instance.
fn let_go(store: &mut Store, typ: TypeId) -> bool {
    let inst = store.types.defined(typ).and_then(|named| named.inst);
    let instance = inst.and_then(|inst| store.instances.get_mut(inst));
    instance.is_some_and(|instance| {
        instance.live = false;
        true
    })
}

/// Finds what every type of the declarations stands for, which the
/// declarations left open until it was asked, and lets go of what
/// was made for the checker: Go's `cleanup`. The list grows while
/// it is walked.
///
/// A type parameter gets the interface of its constraint, a declared
/// type what it stands for, and an interface its type set, after
/// which it has no places for its elements any more. An instance is
/// only let go: what expands it from here on has no checker.
pub fn cleanup(check: &mut Checker<'_>) {
    let mut at = 0;
    while let Some(typ) = check.store.instances.cleaner(at) {
        at += 1;
        match check.store.types.get(typ) {
            Type::TypeParam(_) => drop(settle_bound(check.store, typ)),
            Type::Interface(interface) => {
                settled(check.store, |store| settle_type_set(store, typ));
                if let Some(interface) = check.store.types.interface_mut(interface) {
                    interface.places = Places::Absent;
                }
            }
            Type::Named(_) if let_go(check.store, typ) => {}
            Type::Named(_) | Type::Alias(_) => settle_declared(check.store, typ),
            Type::Basic(_)
            | Type::Array(_)
            | Type::Slice(_)
            | Type::Pointer(_)
            | Type::Tuple(_)
            | Type::Struct(_)
            | Type::Union(_)
            | Type::Signature(_)
            | Type::Map(_)
            | Type::Chan(_) => {}
        }
        settle(check);
    }
}
