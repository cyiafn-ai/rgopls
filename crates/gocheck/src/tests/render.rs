//! The answer of the checker as the recorder under `tools/gofixtures`
//! writes Go's.

use goconstant::{Kind, Value};
use gosyntax::ast::{Expr, ExprId, Node, Pos, Tree, children};
use gosyntax::parser::{Mode, Parsed, parse_file};
use gotypes::{ObjId, ObjKind, Qualifier, Scope, ScopeId, Selection, Store, VarKind};
use gotypes::{expr_string, name, names, object_string, selection_string, type_string};

use super::ring::names_ring;
use super::sets::type_sets;
use crate::source::Files;
use crate::{Checked, Config, Declared, Error, FileInfo, Source, Unchecked, check};

/// The files of a package after the parser, named as the recorder
/// names them.
pub(super) struct Parsing {
    /// The texts.
    pub texts: Vec<Vec<u8>>,
    /// What the parser made of each.
    pub parsed: Vec<Parsed>,
}

impl Parsing {
    /// Parses `texts` as gopls parses a file.
    pub(super) fn of(texts: Vec<Vec<u8>>) -> Self {
        let mode = Mode::ALL_ERRORS | Mode::PARSE_COMMENTS;
        let parsed = texts.iter().map(|text| parse_file(text, mode)).collect();
        Self { texts, parsed }
    }

    /// The name of the file `at`: `a.go`, `b.go` and so on.
    fn name(at: usize) -> &'static str {
        const NAMES: [&str; 8] = [
            "a.go", "b.go", "c.go", "d.go", "e.go", "f.go", "g.go", "h.go",
        ];
        NAMES.get(at).copied().unwrap_or("z.go")
    }

    /// The files as the checker takes them.
    pub(super) fn sources(&self) -> Vec<Source<'_>> {
        let files = self.texts.iter().zip(&self.parsed).enumerate();
        files
            .map(|(at, (src, parsed))| Source {
                name: Self::name(at),
                src,
                parsed,
            })
            .collect()
    }
}

/// A constant as the number of its kind and its exact text.
fn value_text(value: &Value) -> String {
    let kind = match value.kind() {
        Kind::Unknown => 0,
        Kind::Bool => 1,
        Kind::String => 2,
        Kind::Int => 3,
        Kind::Float => 4,
        Kind::Complex => 5,
    };
    format!("{kind}:{}", value.exact_string())
}

/// What Go records for the identifier `x`: the object it declares, or
/// with `uses` the one it refers to. A name that declares no object is
/// recorded too.
fn declared(info: &FileInfo, x: ExprId, uses: bool) -> Option<Declared> {
    let Expr::Ident(id) = x.kind() else {
        return None;
    };
    if uses {
        info.use_of(id).map(Declared::Object)
    } else {
        info.def(id)
    }
}

/// What the expression `x` selects, if it is a selector that was
/// checked.
fn selection(info: &FileInfo, x: ExprId) -> Option<&Selection> {
    let Expr::Selector(id) = x.kind() else {
        return None;
    };
    info.selection(id)
}

/// What is needed to write an answer.
pub(super) struct Writer<'a> {
    /// The store the package is in.
    pub(super) store: &'a Store,
    /// The files.
    sources: &'a [Source<'a>],
    /// Their positions.
    files: Files<'a>,
    /// The result of the check.
    checked: &'a Checked,
}

impl Writer<'_> {
    /// A position as the letter of its file and the offset in it.
    pub(super) fn at(&self, pos: Pos) -> String {
        if !pos.is_valid() {
            return "-".to_owned();
        }
        let Some((file, offset)) = self.files.locate(pos) else {
            return format!("+{}", pos.offset() + 1);
        };
        let letter = Parsing::name(file).chars().next().unwrap_or('?');
        format!("{letter}{offset}")
    }

    /// Each file: its number, what is recorded for it and its tree.
    pub(super) fn each_file(&self) -> impl Iterator<Item = (usize, &FileInfo, &Tree)> {
        let files = self.checked.files.iter().zip(self.sources).enumerate();
        files.map(|(file, (info, source))| (file, info, &source.parsed.tree))
    }

    /// A position of the tree of `file`.
    pub(super) fn in_file(&self, file: usize, pos: Pos) -> String {
        self.at(self.files.lift(file, pos))
    }

    /// The scope `scope` by what it belongs to, and a scope inside a
    /// file by where it starts and ends.
    fn scope(&self, scope: Option<ScopeId>) -> String {
        let package = self.store.packages.get(self.checked.pkg);
        let files = &self.checked.files;
        let Some(scope) = scope else {
            return "none".to_owned();
        };
        if scope == self.store.universe.scope {
            "universe".to_owned()
        } else if package.is_some_and(|package| package.scope == scope) {
            "package".to_owned()
        } else if let Some(file) = files.iter().position(|file| file.scope() == Some(scope)) {
            let letter = Parsing::name(file).chars().next().unwrap_or('?');
            format!("file {letter}")
        } else {
            let extent = self.store.scopes.get(scope);
            let extent = extent.map_or([Pos::NONE; 2], |scope| [scope.pos(), scope.end()]);
            format!("scope {}..{}", self.at(extent[0]), self.at(extent[1]))
        }
    }

    /// The scopes inside `scope`, each after the one it is in: where
    /// it is, whether it is the scope of a function, and its names,
    /// each with the place from which it is seen.
    fn inner(&self, scope: ScopeId, lines: &mut Vec<String>) {
        let store = self.store;
        for child in store.scopes.children(scope) {
            let seen = |obj| {
                let from = store
                    .objects
                    .get(obj)
                    .map_or(Pos::NONE, |obj| obj.scope_pos);
                (name(store, obj), self.at(from))
            };
            let mut names: Vec<(&str, String)> = store.scopes.objects(child).map(seen).collect();
            names.sort_unstable();
            let names: Vec<String> = names
                .iter()
                .map(|(name, at)| format!("{name}@{at}"))
                .collect();
            lines.push(format!(
                "{} func={} children={} {}",
                self.scope(Some(child)),
                store.scopes.get(child).is_some_and(Scope::is_func),
                store.scopes.children(child).count(),
                names.join(",")
            ));
            self.inner(child, lines);
        }
    }

    /// The objects that are declared without a name, with the field
    /// that declares each, and the scope of each function type.
    fn implicits(&self) -> String {
        let mut lines = Vec::new();
        for (file, info, tree) in self.each_file() {
            let found = |node| {
                let found = self.unnamed(info, node).into_iter().flatten();
                found.map(move |found| (node, found))
            };
            for (node, found) in self.nodes(file).into_iter().flat_map(found) {
                let pos = self.in_file(file, tree.pos(node));
                let end = self.in_file(file, tree.end(node));
                lines.push(format!("{pos}:{end} {found}"));
            }
        }
        lines.join("\n")
    }

    /// What the node `node` declares without a name: the object of a
    /// field, or the variable of a clause of a type switch, and then
    /// the scope of a statement or of a function type.
    fn unnamed(&self, info: &FileInfo, node: Node) -> [Option<String>; 2] {
        let object = |obj: Option<ObjId>| obj.map(|obj| self.object(Some(obj)));
        let scope = |scope: Option<ScopeId>| scope.map(|scope| self.scope(Some(scope)));
        match node {
            Node::Field(field) => [object(info.implicit(field)), None],
            Node::Stmt(stmt) => [object(info.clause_var(stmt)), scope(info.stmt_scope(stmt))],
            Node::Expr(x) => {
                let Expr::FuncType(func) = x.kind() else {
                    return [None, None];
                };
                [None, scope(info.func_scope(func))]
            }
            Node::Spec(_)
            | Node::Decl(_)
            | Node::FieldList(_)
            | Node::Comment(_)
            | Node::CommentGroup(_)
            | Node::File => [None, None],
        }
    }

    /// What each selector expression selects: Go's text of the
    /// selection, the object, the way to it and whether a pointer
    /// was followed.
    fn selections(&self) -> String {
        let mut lines = Vec::new();
        for (file, info, tree) in self.each_file() {
            let selected = |x| Some((x, selection(info, x)?));
            lines.extend(self.exprs(file).filter_map(selected).map(|(x, found)| {
                let text = selection_string(self.store, found, Qualifier::Path);
                let index = found.index.as_slice().iter().map(ToString::to_string);
                format!(
                    "{}:{} {} -> {} index=[{}] indirect={}",
                    self.in_file(file, tree.pos(x)),
                    self.in_file(file, tree.end(x)),
                    text.unwrap_or_default(),
                    self.object(Some(found.obj)),
                    index.collect::<Vec<String>>().join(" "),
                    found.indirect
                )
            }));
        }
        lines.join("\n")
    }

    /// An object: its text, where it is declared, the scope that holds
    /// it and the value of a constant.
    fn object(&self, obj: Option<ObjId>) -> String {
        let Some((obj, object)) = obj.and_then(|obj| Some((obj, self.store.objects.get(obj)?)))
        else {
            return "nil".to_owned();
        };
        let mut text = format!(
            "{} @{} in {}",
            object_string(self.store, obj, Qualifier::Path),
            self.at(object.pos),
            self.scope(object.parent)
        );
        if let Some(value) = self.store.objects.value(obj) {
            text.push_str(" =");
            text.push_str(&value_text(value));
        }
        if let ObjKind::Var { kind, embedded, .. } = object.kind {
            text.push_str(match kind {
                VarKind::Package => " kind=1",
                VarKind::Local => " kind=2",
                VarKind::Recv => " kind=3",
                VarKind::Param => " kind=4",
                VarKind::Result => " kind=5",
                VarKind::Field => " kind=6",
            });
            if embedded {
                text.push_str(" embedded");
            }
        }
        text
    }

    /// The errors, in the order they were reported.
    fn errors(&self) -> String {
        let line = |error: &Error| {
            format!(
                "{} [{} {}] {}{} {}",
                self.at(error.pos),
                self.at(error.start),
                self.at(error.end),
                error.code.number(),
                if error.soft { " soft" } else { "" },
                error.msg
            )
        };
        let lines: Vec<String> = self.checked.errors.iter().map(line).collect();
        lines.join("\n")
    }

    /// Every node of the file `file`, in the order of Go's `Inspect`.
    fn nodes(&self, file: usize) -> Vec<Node> {
        let Some(source) = self.sources.get(file) else {
            return Vec::new();
        };
        let (mut todo, mut seen, mut inner) = (vec![Node::File], Vec::new(), Vec::new());
        while let Some(node) = todo.pop() {
            seen.push(node);
            inner.clear();
            children(&source.parsed.tree, node, &mut inner);
            todo.extend(inner.iter().rev());
        }
        seen
    }

    /// The expressions of the file `file`, in the order of Go's
    /// `Inspect`.
    pub(super) fn exprs(&self, file: usize) -> impl Iterator<Item = ExprId> {
        let expr = |node| {
            if let Node::Expr(x) = node {
                Some(x)
            } else {
                None
            }
        };
        self.nodes(file).into_iter().filter_map(expr)
    }

    /// The mode, the type and the value recorded for each expression.
    fn types(&self) -> String {
        let mut lines = Vec::new();
        for (file, info, tree) in self.each_file() {
            let found = self.exprs(file).filter_map(|x| Some((x, info.type_of(x)?)));
            lines.extend(found.map(|(x, found)| {
                format!(
                    "{}:{} {} {} {}",
                    self.in_file(file, tree.pos(x)),
                    self.in_file(file, tree.end(x)),
                    found.mode.number(),
                    type_string(self.store, Some(found.typ), Qualifier::Path),
                    found.value.map_or_else(|| "-".to_owned(), value_text)
                )
            }));
        }
        lines.join("\n")
    }

    /// The objects that the identifiers declare, or with `uses` the
    /// ones they refer to.
    fn idents(&self, uses: bool) -> String {
        let mut lines = Vec::new();
        for (file, info, tree) in self.each_file() {
            // Go gives a file that the parser gave up on a name
            // without a position, and the checker records it.
            if tree.file().name.is_none() && info.scope().is_some() && !uses {
                lines.push("- nil".to_owned());
            }
            let found = self
                .exprs(file)
                .filter_map(|x| Some((x, declared(info, x, uses)?)));
            lines.extend(found.map(|(x, obj)| {
                format!(
                    "{} {}",
                    self.in_file(file, tree.pos(x)),
                    self.object(obj.object())
                )
            }));
        }
        lines.join("\n")
    }

    /// The objects of the package, the scopes of the files with the
    /// scopes inside them, and the order of the values of the
    /// variables.
    fn scopes(&self) -> Option<String> {
        let store = self.store;
        let package = store.packages.get(self.checked.pkg)?;
        let mut lines = vec![format!(
            "{} complete={} children={}",
            store.names.get(package.name),
            package.complete,
            store.scopes.children(package.scope).count()
        )];
        for name in names(store, package.scope) {
            let name = store.names.find(name)?;
            lines.push(self.object(store.scopes.lookup(package.scope, name)));
        }
        for (file, info) in self.checked.files.iter().enumerate() {
            let letter = Parsing::name(file).chars().next()?;
            let Some(id) = info.scope() else {
                lines.push(format!("{letter} none"));
                continue;
            };
            let scope = store.scopes.get(id)?;
            lines.push(format!(
                "{letter} {}..{} children={} {} version={}",
                self.at(scope.pos()),
                self.at(scope.end()),
                store.scopes.children(id).count(),
                names(store, id).join(","),
                info.version()
            ));
            self.inner(id, &mut lines);
        }
        for step in self.checked.init_order.iter() {
            let lhs: Vec<String> = step.lhs.iter().map(|&obj| self.object(Some(obj))).collect();
            let source = self.sources.get(step.file)?;
            let tree = &source.parsed.tree;
            lines.push(format!(
                "init {} = {} {}",
                lhs.join(", "),
                self.in_file(step.file, tree.pos(step.rhs)),
                expr_string(tree, source.src, Some(step.rhs))
            ));
        }
        Some(lines.join("\n"))
    }
}

/// The parts of the answer for the package of `texts` at the Go
/// version `version`, or `unbuilt`, or `endless` for a package that
/// the recorder does not show Go, or `overflow` for one that is
/// declined for its depth, where Go's stack overflows: what the
/// recorder calls a record `check`.
pub(super) fn answer(version: &str, texts: Vec<Vec<u8>>) -> Result<[String; 8], String> {
    let parsing = Parsing::of(texts);
    let sources = parsing.sources();
    let mut store = Store::new();
    let conf = Config {
        go_version: version,
        ..Config::default()
    };
    let checked = check(&mut store, &conf, "p", &sources);
    if names_ring(&sources) {
        return Err("endless".to_owned());
    }
    let checked = checked.map_err(|why| match why {
        Unchecked::Deep => "overflow".to_owned(),
        Unchecked::Syntax | Unchecked::Full => "unbuilt".to_owned(),
    })?;
    if checked.stuck {
        return Err("panic".to_owned());
    }
    let writer = Writer {
        store: &store,
        sources: &sources,
        files: Files::new(&sources),
        checked: &checked,
    };
    let scopes = writer.scopes().unwrap_or_default();
    Ok([
        writer.errors(),
        writer.types(),
        writer.idents(false),
        writer.idents(true),
        scopes,
        writer.implicits(),
        type_sets(&writer),
        writer.selections(),
    ])
}
