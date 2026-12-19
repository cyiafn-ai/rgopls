//! The members of a package the file does not import, after its name
//! and a dot, as `strings.TL`: gopls's `unimported` in
//! `completion/unimported.go`.

use gofmt::{Config, Mode, Source, print_bare};
use gosyntax::ast::{ExprId, FuncDecl};
use gosyntax::token::is_exported;

use super::super::File;
use super::super::goimports::assumed_name;
use super::super::stdlib::{self, Kind as StdKind};
use super::super::symbols::Kind as SymbolKind;
use super::builtin::find_func;
use super::candidate::Import;
use super::snippet::{Builder, function_call_snippet};
use super::unimported::{can_use, import_edits};
use super::{Completer, Item, Kind, LabelDetails, Member, Offered, Want};

/// What gopls offers where only the index of the module cache has
/// members of the package.
const CACHED: &str =
    "rgopls: completion of members of packages in the module cache is not built yet";

/// A member to offer, from the view or the standard library: gopls's
/// `symbolInfo`.
struct Found<'s> {
    /// The name.
    name: &'s str,
    /// The kind of its item.
    kind: Kind,
    /// What the item's detail calls it: `func`, `var`, `const` or
    /// `type`.
    called: &'static str,
    /// The parameters and results of a function.
    signature: &'s str,
    /// The package path.
    path: &'s str,
    /// The parameters of a function, as its call snippet names them.
    params: &'s [String],
}

/// Offers the members of the packages named `name` that the file does
/// not import and whose names have the runes of `prefix` in order,
/// from the first place that has any: the packages of the view the
/// package imports, the standard library, the other packages of the
/// view, those a file of the package imports by that name.
pub(super) fn members(c: &mut Completer<'_>, name: &str, prefix: &str) {
    let sources = c.sources;
    let Some(members) = sources.members.as_ref().filter(|m| m.name == name) else {
        c.wants = Some(Want::Members(name.to_owned()));
        return;
    };
    let pattern = gounicode::lower_str(prefix);
    if offer_view(c, &members.ours, (name, &pattern), &members.file)
        || offer_std(c, name, &pattern)
        || offer_view(c, &members.others, (name, &pattern), &members.file)
    {
        return;
    }
    for explicit in &members.explicit {
        if offer_view(c, explicit, (name, &pattern), &members.file) {
            return;
        }
    }
    if members.cached {
        c.refuse(CACHED);
    }
}

/// Offers the exported members of `packages` that match: gopls's
/// `pkgIDmatches` and `scoreList`. Says whether any was offered.
fn offer_view(
    c: &mut Completer<'_>,
    packages: &[Offered],
    (name, pattern): (&str, &str),
    file: &str,
) -> bool {
    let mut items = Vec::new();
    for package in packages {
        if !can_use(file, &package.file) {
            continue;
        }
        for member in &package.members {
            if !useful(&member.name, pattern) {
                continue;
            }
            let called = match member.kind {
                Kind::Function => "func",
                Kind::Variable => "var",
                Kind::Constant => "const",
                Kind::Class
                | Kind::Interface
                | Kind::Struct
                | Kind::Text
                | Kind::Method
                | Kind::Field
                | Kind::Module
                | Kind::Keyword
                | Kind::Snippet => "type",
            };
            let found = Found {
                name: &member.name,
                kind: member.kind,
                called,
                signature: &member.signature,
                path: &package.path,
                params: &member.params,
            };
            items.push(item(c, &found, name));
        }
    }
    score_list(c, items)
}

/// Offers the members of the packages of the standard library named
/// `name` that match and that the file's Go version has: gopls's
/// `stdlibPkgs`, `stdlibMatches` and `scoreList`. Says whether any
/// was offered.
fn offer_std(c: &mut Completer<'_>, name: &str, pattern: &str) -> bool {
    let paths = stdlib::packages().iter().filter(|path| {
        let base = path.rsplit('/').next().unwrap_or(path);
        base == name || without_version(path) == name
    });
    let mut items = Vec::new();
    for &path in paths {
        for symbol in stdlib::symbols_of(path) {
            if !useful(symbol.name, pattern) || !stdlib::at_least(&c.goversion, symbol.minor) {
                continue;
            }
            let (kind, called) = match symbol.kind {
                StdKind::Func => (Kind::Function, "func"),
                StdKind::Const => (Kind::Constant, "const"),
                StdKind::Var => (Kind::Variable, "var"),
                StdKind::Type => (Kind::Class, "type"),
                StdKind::Field | StdKind::Method => continue,
            };
            let params = parse_signature(symbol.signature);
            let found = Found {
                name: symbol.name,
                kind,
                called,
                signature: symbol.signature.strip_prefix("func").unwrap_or_default(),
                path,
                params: &params,
            };
            items.push(item(c, &found, name));
        }
    }
    score_list(c, items)
}

/// The item of `found`, a member of a package the file names `pkg`:
/// gopls's `appendNewItem`.
fn item(c: &mut Completer<'_>, found: &Found<'_>, pkg: &str) -> Item {
    let mut item = Item::plain(
        found.name.to_owned(),
        found.name.to_owned(),
        found.kind,
        0.0,
    );
    item.detail = format!("{} (from \"{}\")", found.called, found.path);
    item.label_details = Some(LabelDetails {
        detail: found.signature.to_owned(),
        description: found.path.to_owned(),
    });
    let name = if *assumed_name(found.path.as_bytes()) == *pkg.as_bytes() {
        String::new()
    } else {
        pkg.to_owned()
    };
    let imp = Import {
        path: found.path.to_owned(),
        name,
    };
    // gopls keeps the item without edits where goimports fails.
    item.import_edits = import_edits(c, &imp).unwrap_or_default();
    if !found.params.is_empty() {
        let mut snip = Builder::default();
        function_call_snippet(c, found.name, &[], found.params, &mut snip);
        item.snippet = Some(snip.finish());
    }
    item
}

/// Adds the items that the prefix matches, each with its score: gopls's
/// `scoreList`. Says whether any was added.
fn score_list(c: &mut Completer<'_>, items: Vec<Item>) -> bool {
    let mut added = false;
    for mut item in items {
        item.score = f64::from(c.matcher.score(&item.label));
        if item.score > 0.0 {
            c.items.push(item);
            added = true;
        }
    }
    added
}

/// Whether the runes of `pattern`, in lower case, are in the lowered
/// `name` in order: gopls's `usefulCompletion`. The pattern `_` of a
/// made-up name matches all.
fn useful(name: &str, pattern: &str) -> bool {
    if pattern == "_" {
        return true;
    }
    let lowered = gounicode::lower_str(name);
    let mut rest = lowered.as_str();
    for ch in pattern.chars() {
        let Some(at) = rest.find(ch) else {
            return false;
        };
        rest = rest.get(at + ch.len_utf8()..).unwrap_or_default();
    }
    true
}

/// The name a package of path `path` is assumed to have where it ends
/// in a major version, as `rand` for `math/rand/v2`: goimports'
/// `WithoutVersion`. Any other path is itself.
fn without_version(path: &str) -> &str {
    let (dir, last) = path.rsplit_once('/').unwrap_or(("", path));
    let versioned = last
        .strip_prefix('v')
        .is_some_and(|number| number.parse::<i64>().is_ok());
    if versioned && !dir.is_empty() {
        dir.rsplit('/').next().unwrap_or(dir)
    } else {
        path
    }
}

/// The parameters of the function type `sig`, as `["s string", "n
/// int"]`: what is between the first parentheses at the top, split at
/// its commas at the top. gopls's `parseSignature`.
fn parse_signature(sig: &str) -> Vec<String> {
    let mut level = 0_i32;
    let mut processing = false;
    let mut last = 0;
    let mut end = None;
    let mut params = Vec::new();
    let mut part = |from: usize, to: usize| {
        params.push(sig.get(from..to).unwrap_or_default().trim().to_owned());
    };
    for (i, byte) in sig.bytes().enumerate() {
        match byte {
            b'[' | b'{' => level += 1,
            b']' | b'}' => level -= 1,
            b'(' => {
                level += 1;
                if level == 1 {
                    processing = true;
                    last = i + 1;
                }
            }
            b')' => {
                level -= 1;
                if level == 0 && processing {
                    end = Some(i);
                    break;
                }
            }
            b',' if level == 1 && processing => {
                part(last, i);
                last = i + 1;
            }
            _ => {}
        }
    }
    let Some(end) = end else {
        return Vec::new();
    };
    if end > last {
        part(last, end);
    }
    params
}

/// The exported members of `file` that completion offers from a
/// package the file does not import.
///
/// They are its exported functions, types, variables and constants, by
/// the symbols of gopls's `symbolizeFile`, each function with the
/// parameters and results of its declaration (gopls's `findFunc`,
/// `funcParams` and `funcSignature`).
#[must_use]
pub fn exported(file: &File) -> Vec<Member> {
    let mut members = Vec::new();
    for symbol in file.workspace_symbols() {
        if !is_exported(&symbol.name) {
            continue;
        }
        let kind = match symbol.kind {
            SymbolKind::Function => Kind::Function,
            SymbolKind::Variable => Kind::Variable,
            SymbolKind::Interface => Kind::Interface,
            SymbolKind::Struct | SymbolKind::Class => Kind::Class,
            SymbolKind::Constant => Kind::Constant,
            SymbolKind::Method | SymbolKind::Field => continue,
        };
        let mut member = Member {
            name: symbol.name.clone(),
            kind,
            params: Vec::new(),
            signature: String::new(),
        };
        if kind == Kind::Function
            && let Some(func) = find_func(file, &symbol.name)
        {
            describe(file, func, &mut member);
        }
        members.push(member);
    }
    members
}

/// Gives `member` the parameters and the signature of the function
/// `func` of `file`, as Go prints them without a file set.
fn describe(file: &File, func: FuncDecl, member: &mut Member) {
    let tree = file.tree();
    let print = |x: ExprId| {
        let config = Config {
            mode: Mode::NONE,
            tabwidth: 0,
            indent: 0,
        };
        let source = Source {
            src: file.src(),
            tree,
            lines: &[],
        };
        print_bare(config, source, x).map_or_else(
            |_too_deep| String::new(),
            |bytes| String::from_utf8_lossy(&bytes).into_owned(),
        )
    };
    let ty = tree.get(func.ty);
    for field in tree.list(tree.get(ty.params).list) {
        let typ = print(field.ty);
        let names = tree.list(field.names);
        if names.is_empty() {
            member.params.push(format!("_ {typ}"));
        }
        for &name in names {
            let name = String::from_utf8_lossy(tree.get(name).name(file.src()));
            member.params.push(format!("{name} {typ}"));
        }
    }
    let signature = print(func.ty.into());
    signature
        .strip_prefix("func")
        .unwrap_or(&signature)
        .clone_into(&mut member.signature);
}

#[cfg(test)]
mod tests {
    use super::super::super::File;
    use super::super::Kind;
    use super::{exported, parse_signature, useful, without_version};

    #[test]
    fn reads_the_exported_members_of_a_file() {
        let src = b"package p\n\nfunc F(int, []string) (bool, error) { return false, nil }\nfunc K(a, b int) {}\n\
            func (T) M() {}\nfunc G[E any](x E) {}\nfunc H() {}\nfunc h() {}\n\
            type T struct{ A int }\ntype I interface{ N() }\ntype U []int\n\
            var V, w int\nconst C = 1\n";
        let got: Vec<_> = exported(&File::parse(src))
            .into_iter()
            .map(|m| (m.name, m.kind, m.params.join(";"), m.signature))
            .collect();
        let want = [
            (
                "F",
                Kind::Function,
                "_ int;_ []string",
                "(int, []string) (bool, error)",
            ),
            ("K", Kind::Function, "a int;b int", "(a, b int)"),
            ("G", Kind::Function, "x E", "[E any](x E)"),
            ("H", Kind::Function, "", "()"),
            ("T", Kind::Class, "", ""),
            ("I", Kind::Interface, "", ""),
            ("U", Kind::Class, "", ""),
            ("V", Kind::Variable, "", ""),
            ("C", Kind::Constant, "", ""),
        ];
        let want: Vec<_> = want
            .into_iter()
            .map(|(n, k, p, s)| (n.to_owned(), k, p.to_owned(), s.to_owned()))
            .collect();
        assert_eq!(got, want);
    }

    /// A signature and the parameters in it.
    type Case<'a> = (&'a str, &'a [&'a str]);

    #[test]
    fn splits_the_parameters_of_a_signature() {
        let cases: [Case<'_>; 5] = [
            (
                "func[M1 ~map[K]V, M2 ~map[K]V, K comparable, V any](dst M1, src M2)",
                &["dst M1", "src M2"],
            ),
            (
                "func[K comparable, V any](seq iter.Seq2[K, V]) map[K]V",
                &["seq iter.Seq2[K, V]"],
            ),
            ("func(args ...any) *Logger", &["args ...any"]),
            (
                "func[M ~map[K]V, K comparable, V any](m M, del func(K, V) bool)",
                &["m M", "del func(K, V) bool"],
            ),
            ("func() time.Time", &[]),
        ];
        for (sig, want) in cases {
            assert_eq!(parse_signature(sig), want, "{sig}");
        }
    }

    #[test]
    fn matches_runes_in_order() {
        assert!(useful("ToLower", "tl"));
        assert!(useful("InvalidUTF8Error", "u"));
        assert!(!useful("ToLower", "lt"));
        assert!(useful("Anything", "_"));
        assert!(useful("Anything", ""));
    }

    #[test]
    fn drops_a_major_version() {
        assert_eq!(without_version("math/rand/v2"), "rand");
        assert_eq!(without_version("v2"), "v2");
        assert_eq!(without_version("net/http"), "net/http");
        assert_eq!(without_version("a/vx"), "a/vx");
    }
}
