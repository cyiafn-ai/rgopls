//! What the modifiers of a candidate write around it: `&`, `*` and
//! `<-` before it, a call, a slice, `...` or an index after it, as
//! gopls's `item` writes them.

use gotypes::{Signature, TypeId};

use super::candidate::{Candidate, Mod};
use super::format::func_text;
use super::snippet::{Builder, function_call_snippet};
use super::types::signature_of;
use super::{Completer, Switches};

/// gopls leaves out the type parameters it can infer from a call.
const GENERIC_CALL: &str = "rgopls: completion of calls of generic functions is not built yet";

/// What the modifiers `mods` write before the candidate.
pub(super) fn mods_prefix(mods: &[Mod]) -> String {
    let mut prefix = String::new();
    for m in mods {
        let before = match m {
            Mod::Reference => "&",
            Mod::Dereference => "*",
            Mod::ChanRead => "<-",
            Mod::SliceType
            | Mod::ArrayType(_)
            | Mod::Invoke
            | Mod::TakeSlice
            | Mod::TakeDotDotDot
            | Mod::Index => continue,
        };
        prefix.insert_str(0, before);
    }
    prefix
}

/// What the modifiers of `cand`, whose type is `typ`, write after it:
/// the call, written into the snippet with the detail of the function
/// called, then a slice or `...`. An index goes into the snippet alone.
pub(super) fn mods_suffix(
    c: &mut Completer<'_>,
    cand: &Candidate,
    typ: Option<TypeId>,
    snip: &mut Builder,
    detail: &mut String,
) -> String {
    let mut suffix = String::new();
    let mut func_type = typ;
    for m in &cand.mods {
        match m {
            Mod::Invoke => {
                if let Some(sig) = func_type.and_then(|t| signature_of(c.store, t)) {
                    invoke(c, sig, snip, detail, &mut func_type);
                }
                if !c.opts.has(Switches::SNIPPETS) {
                    break;
                }
            }
            Mod::TakeSlice => suffix.push_str("[:]"),
            Mod::TakeDotDotDot => suffix.push_str("..."),
            Mod::Index => {
                snip.text("[");
                snip.placeholder("");
                snip.text("]");
            }
            Mod::Reference
            | Mod::Dereference
            | Mod::ChanRead
            | Mod::SliceType
            | Mod::ArrayType(_) => {}
        }
    }
    suffix
}

/// Writes the call of a function of signature `sig` into `snip` and its
/// type into `detail`, and makes `func_type` the type of its result
/// where it has one result.
fn invoke(
    c: &mut Completer<'_>,
    sig: Signature,
    snip: &mut Builder,
    detail: &mut String,
    func_type: &mut Option<TypeId>,
) {
    let text = func_text(c, sig);
    if !sig.tparams.is_empty() {
        c.refuse(GENERIC_CALL);
    }
    function_call_snippet(c, "", &[], &text.params, snip);
    if let [result] = c.store.types.vars(sig.results) {
        *func_type = c.store.objects.get(*result).and_then(|o| o.typ);
    }
    *detail = format!("func{}", text.format());
}
