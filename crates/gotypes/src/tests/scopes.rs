//! Runs a program of scopes as the recorder's `scopes` does.

use gosyntax::ast::Pos;

use crate::{
    Basic, ObjId, Object, ScopeId, Store, VarKind, innermost, insert, lookup_parent, name, names,
    new_package, new_scope,
};

/// The position that Go numbers `number`: zero is no position.
const fn go_pos(number: u32) -> Pos {
    Pos::NONE.plus(number)
}

/// The scopes and the objects that a program has made.
struct Made {
    /// Where they are.
    store: Store,
    /// The scopes: the universe, the scope of the package, and the rest.
    scopes: Vec<ScopeId>,
    /// The objects.
    objects: Vec<ObjId>,
}

impl Made {
    /// The number of `scope` in the program, or `-` for none.
    fn index(&self, scope: Option<ScopeId>) -> String {
        let at = scope.and_then(|scope| self.scopes.iter().position(|&other| other == scope));
        at.map_or_else(|| "-".to_owned(), |at| at.to_string())
    }

    /// The number of `obj` in the program, or -1 as Go's `slices.Index`
    /// has it.
    fn object(&self, obj: Option<ObjId>) -> String {
        let at = obj.and_then(|obj| self.objects.iter().position(|&other| other == obj));
        at.map_or_else(|| "-1".to_owned(), |at| at.to_string())
    }

    /// Runs `scope`, `ins` or `again`. The answer is what the word says,
    /// which is nothing for `scope`.
    fn change(&mut self, parts: &[&str]) -> Option<String> {
        let number = |at: usize| parts.get(at)?.parse::<u32>().ok();
        let scope = *self.scopes.get(usize::try_from(number(1)?).ok()?)?;
        match *parts.first()? {
            "scope" => {
                let extent = [go_pos(number(2)?), go_pos(number(3)?)];
                let made = new_scope(&mut self.store, Some(scope), extent);
                self.scopes.push(made);
                Some(String::new())
            }
            "ins" => {
                let pkg = self
                    .store
                    .packages
                    .len()
                    .checked_sub(1)
                    .and_then(crate::PkgId::at);
                let text = self.store.names.intern(parts.get(2)?);
                let pos = go_pos(number(3)?);
                let mut object = Object::var(VarKind::Package, pos, pkg, text);
                object.typ = Some(Basic::Int.id());
                object.scope_pos = pos;
                let obj = self.store.objects.push(object);
                self.objects.push(obj);
                Some(insert(&mut self.store, scope, obj).is_none().to_string())
            }
            _ => {
                let obj = *self.objects.get(usize::try_from(number(2)?).ok()?)?;
                Some(insert(&mut self.store, scope, obj).is_none().to_string())
            }
        }
    }

    /// Runs a word that asks something.
    fn ask(&self, parts: &[&str]) -> Option<String> {
        let store = &self.store;
        let number = |at: usize| parts.get(at)?.parse::<u32>().ok();
        let word = *parts.first()?;
        if word == "parent" {
            let obj = *self.objects.get(usize::try_from(number(1)?).ok()?)?;
            return Some(self.index(store.objects.get(obj)?.parent));
        }
        let scope = *self.scopes.get(usize::try_from(number(1)?).ok()?)?;
        let named = |at: usize| store.names.find(parts.get(at)?);
        Some(match word {
            "look" => self.object(named(2).and_then(|name| store.scopes.lookup(scope, name))),
            "lp" => {
                let pos = go_pos(number(3)?);
                let found = named(2).and_then(|name| lookup_parent(store, scope, name, pos));
                let (within, obj) = found.unzip();
                let shown = match obj {
                    None => "-".to_owned(),
                    Some(obj) if self.objects.contains(&obj) => self.object(Some(obj)),
                    Some(obj) => name(store, obj).to_owned(),
                };
                format!("{}/{shown}", self.index(within))
            }
            "inner" => self.index(innermost(store, scope, go_pos(number(2)?))),
            "has" => store.scopes.contains(scope, go_pos(number(2)?)).to_string(),
            "names" => {
                let all = names(store, scope);
                format!("{} [{}]", store.scopes.len(scope), all.join(" "))
            }
            "kids" => {
                let kids: Vec<String> = store
                    .scopes
                    .children(scope)
                    .map(|kid| self.index(Some(kid)))
                    .collect();
                format!("[{}]", kids.join(","))
            }
            _ => return None,
        })
    }
}

/// The answers of the words of `program`, or `panic`.
pub fn answer(program: &str) -> String {
    let mut store = Store::new();
    let pkg = new_package(&mut store, "example.com/a", "a");
    let scopes = store.packages.get(pkg).map(|pkg| pkg.scope);
    let mut made = Made {
        scopes: [Some(store.universe.scope), scopes]
            .into_iter()
            .flatten()
            .collect(),
        store,
        objects: Vec::new(),
    };
    let mut out = Vec::new();
    for word in program.split(' ') {
        let parts: Vec<&str> = word.split(':').collect();
        let said = if matches!(parts.first(), Some(&("scope" | "ins" | "again"))) {
            made.change(&parts)
        } else {
            made.ask(&parts)
        };
        match said {
            Some(said) if said.is_empty() => {}
            Some(said) => out.push(said),
            None => return "panic".to_owned(),
        }
    }
    out.join(" ")
}
