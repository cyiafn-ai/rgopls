//! The search below the candidates for more of them, such as fields of
//! variables and results of functions: gopls's `deep_completion.go`.

use gotypes::{ObjKind, Type};

use super::Completer;
use super::candidate::{Candidate, Mod, Obj};
use super::candidate::{
    exported, imported_by, in_universe, is_embedded, is_pkg_name, is_type_name, name_of, pkg_of,
    real, type_of_obj,
};
use super::collect::{methods_and_fields, package_members};
use super::format::item;
use super::lexical::literal;
use super::matching::matching_candidate;
use super::types::signature_of;

/// How many candidates below others may get an item at most: gopls's
/// `MaxDeepCompletions`.
const MAX_DEEP: usize = 3;

/// The score a candidate starts with: gopls's `stdScore`.
pub const STD_SCORE: f64 = 1.0;

/// The score of a candidate that fits very well: gopls's `highScore`.
pub const HIGH_SCORE: f64 = 10.0;

/// The state of the search: gopls's `deepCompletionState`.
#[derive(Debug, Default)]
pub struct Deep {
    /// Whether the search goes below the first candidates.
    enabled: bool,
    /// The candidates of the depth being looked at.
    this: Vec<Candidate>,
    /// The candidates of the next depth.
    next: Vec<Candidate>,
    /// The best scores of the candidates below others so far.
    high: [f64; MAX_DEEP],
}

impl Deep {
    /// A search that goes below the first candidates where `enabled`.
    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            ..Self::default()
        }
    }

    /// Adds a candidate to the next depth.
    pub fn enqueue(&mut self, cand: Candidate) {
        self.next.push(cand);
    }

    /// Whether `score` is among the best of the candidates below
    /// others so far, which it then joins: gopls's `isHighScore`.
    pub fn is_high_score(&mut self, score: f64) -> bool {
        let last = self.high.len() - 1;
        for i in 0..self.high.len() {
            let deep = self.high.get(i).copied().unwrap_or_default();
            if score <= deep {
                continue;
            }
            if deep != 0.0 && i != last {
                self.high.copy_within(i..last, i + 1);
            }
            if let Some(slot) = self.high.get_mut(i) {
                *slot = score;
            }
            return true;
        }
        false
    }
}

/// How much the way to `cand` lowers its score, as a part of it:
/// gopls's `scorePenalty`.
fn score_penalty(c: &Completer<'_>, cand: &Candidate) -> f64 {
    let mut penalty = 0.0;
    for &obj in &cand.path {
        penalty += 1.0;
        if !exported(c, obj) {
            penalty -= 0.1;
        }
        if type_of_obj(c, obj)
            .and_then(|typ| signature_of(c.store, typ))
            .is_some()
        {
            penalty += 0.1;
        }
    }
    penalty / 10.0
}

/// Looks at the candidates found so far and, depth by depth, at
/// what is below them: gopls's `deepSearch`. There is no deadline,
/// so `min_depth` changes nothing.
pub(super) fn deep_search(c: &mut Completer<'_>) {
    while !c.deep.next.is_empty() {
        c.deep.this = std::mem::take(&mut c.deep.next);
        let this = std::mem::take(&mut c.deep.this);
        for cand in this {
            search_below(c, cand);
        }
    }
}

/// Adds `cand` and plans the search below it.
fn search_below(c: &mut Completer<'_>, mut cand: Candidate) {
    let obj = cand.obj;
    if cand.path.is_empty() && !c.seen.insert(obj) {
        return;
    }
    if pkg_of(c, obj).is_some_and(|pkg| pkg != c.pkg && !exported(c, obj)) {
        return;
    }
    let typ = type_of_obj(c, obj);
    if c.inference.type_name.wanted
        && typ.is_some()
        && !is_type_name(c, obj)
        && !is_pkg_name(c, obj)
    {
        return;
    }
    if cand.path.contains(&obj) {
        return;
    }
    let below = cand.clone();
    add_candidate(c, &mut cand);
    if !c.deep.enabled || is_type_name(c, obj) || is_embedded(c, obj) {
        return;
    }
    let Some(typ) = typ else {
        return;
    };
    let mut path = below.path.clone();
    path.push(obj);
    if let Some(sig) = signature_of(c.store, typ)
        && c.store.types.vars(sig.params).is_empty()
        && let [result] = c.store.types.vars(sig.results)
        && let Some(result) = c.store.objects.get(*result).and_then(|o| o.typ)
    {
        let mask = below.invoke_mask | (1 << below.path.len());
        for mut found in methods_and_fields(c, result, false) {
            found.invoke_mask = mask;
            found.path.clone_from(&path);
            c.deep.enqueue(found);
        }
    }
    let found = match imported_by(c, obj) {
        Some(pkg) => package_members(c, pkg),
        None => methods_and_fields(c, typ, below.addressable),
    };
    for mut found in found {
        found.invoke_mask = below.invoke_mask;
        found.path.clone_from(&path);
        c.deep.enqueue(found);
    }
}

/// Scores `cand` and adds its item where it gets one: gopls's
/// `addCandidate`.
pub(super) fn add_candidate(c: &mut Completer<'_>, cand: &mut Candidate) {
    let obj = cand.obj;
    if name_of(c, obj) == "_" {
        return;
    }
    if matching_candidate(c, cand) {
        cand.score *= HIGH_SCORE;
        let penalty = penalty(c, cand);
        if penalty > 0.0 {
            cand.score *= 1.0 - penalty;
        }
    } else if is_type_name(c, obj)
        && let Some(typ) = type_of_obj(c, obj)
        && has_no_type_params(c, typ)
    {
        literal(c, typ);
    }
    if cand.has_mod(Mod::Invoke)
        && let Some(sig) = type_of_obj(c, obj).and_then(|typ| signature_of(c.store, typ))
        && sig.recv.is_some()
    {
        cand.score *= 0.9;
    }
    if !exported(c, obj) && !in_universe(c, obj) {
        cand.score *= 1.1;
    }
    if cand.has_mod(Mod::Index) {
        cand.score *= 0.9;
    }
    let penalty = score_penalty(c, cand);
    let lowered = cand.score * penalty;
    cand.score -= lowered;
    if cand.score < 0.0 {
        cand.score = 0.0;
    }
    cand.name = deep_name(c, cand);
    if let Some(item) = item(c, cand) {
        c.items.push(item);
    }
}

/// Whether `typ` is a named type or alias without type parameters:
/// gopls's `NamedOrAlias` with `TypeParams().Len() == 0`.
pub(super) fn has_no_type_params(c: &Completer<'_>, typ: gotypes::TypeId) -> bool {
    matches!(c.store.types.get(typ), Type::Named(_) | Type::Alias(_))
        && gotypes::type_params(c.store, typ).is_empty()
}

/// The name of `cand` with the way to it, as `a.b().c`: gopls's
/// `deepCandName`.
fn deep_name(c: &Completer<'_>, cand: &Candidate) -> String {
    let mut name = String::new();
    for (i, &obj) in cand.path.iter().enumerate() {
        name.push_str(name_of(c, obj));
        if let Some(object) = real(c, obj)
            && matches!(object.kind, ObjKind::Func { .. })
            && let Some(sig) = object.typ.and_then(|typ| signature_of(c.store, typ))
        {
            push_type_param_names(c, &mut name, sig.tparams);
        }
        if cand.invoke_mask & (1 << i) != 0 {
            name.push_str("()");
        }
        name.push('.');
    }
    name.push_str(name_of(c, cand.obj));
    name
}

/// Appends the names of the type parameters `tparams` in brackets,
/// and nothing for none: gopls's `FormatTypeParams`.
pub(super) fn push_type_param_names(
    c: &Completer<'_>,
    out: &mut String,
    tparams: gotypes::List<gotypes::TypeId>,
) {
    let tparams = tparams.of(&c.store.types.pools().types);
    if tparams.is_empty() {
        return;
    }
    out.push('[');
    for (i, &tparam) in tparams.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        if let Type::TypeParam(param) = c.store.types.get(tparam) {
            out.push_str(gotypes::name(c.store, param.obj));
        }
    }
    out.push(']');
}

/// How much an expected penalty lowers the score of `cand`:
/// gopls's `penalty`.
fn penalty(c: &Completer<'_>, cand: &Candidate) -> f64 {
    c.inference
        .penalized
        .iter()
        .find(|p| chain_matches(c, cand, &p.chain))
        .map_or(0.0, |p| p.penalty)
}

/// Whether the objects of `chain` are those of the selector before
/// the place, then the way to `cand`, then `cand`: gopls's
/// `objChainMatches`.
fn chain_matches(c: &Completer<'_>, cand: &Candidate, chain: &[Obj]) -> bool {
    let before = &c.inference.obj_chain;
    chain.len() == before.len() + cand.path.len() + 1
        && chain.last() == Some(&cand.obj)
        && chain.starts_with(before)
        && chain.get(before.len()..chain.len() - 1) == Some(&*cand.path)
}
