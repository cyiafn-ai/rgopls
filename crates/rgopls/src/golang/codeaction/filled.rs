//! The fix of fill struct: x/tools' `fillstruct.SuggestedFix` with
//! its `populateMissingFields`, the struct literal at a place with a
//! value for each field it lacks, printed as gofmt prints it.

use std::collections::HashMap;

use gofmt::{Config, FormatError, print_commented};
use gosyntax::ast::{Comment, CommentGroup, CompositeLit, Expr, ExprId, Id, Node, Pos, Tree};
use gosyntax::literal::quote;
use gotypes::{
    Lookup, ObjId, ObjKind, Qualifier, TypeId, lookup_field_or_method, lookup_selection,
    type_string,
};

use super::super::File;
use super::super::commentmap::CommentMap;
use super::super::find;
use super::super::objects::type_of;
use super::fill::{
    Unkeyed, deref, fields_of, fillable, implicit, key_name, literal, promotes, struct_of,
};
use super::fixes::{Edit, Fixed};
use super::lines::indent_of;
use super::matching::matching;
use super::zero::Speller;
use super::{Typed, Unbuilt};

/// What fills a literal: gopls's error, or what the fix cannot build.
type Failure = Result<String, Unbuilt>;

/// The name and the value of each field the fix adds.
type Fields = Vec<(String, String)>;

/// The fix of the struct literal at the start of `span` in `file`.
///
/// # Errors
///
/// [`Unbuilt`] for a literal of a type parameter, or one the printer
/// cannot print.
pub(super) fn filled(file: &File, typed: Typed<'_>, span: (Pos, Pos)) -> Result<Fixed, Unbuilt> {
    match fill(file, typed, span.0) {
        Ok(edit) => Ok(Fixed::Edits(vec![edit])),
        Err(Ok(words)) => Ok(Fixed::Failed(words)),
        Err(Err(unbuilt)) => Err(unbuilt),
    }
}

/// The edit that fills the literal around `pos`.
fn fill(file: &File, typed: Typed<'_>, pos: Pos) -> Result<Edit, Failure> {
    let tree = file.tree();
    let path = find::innermost(tree, file.src().len(), pos, pos);
    if path.is_empty() {
        return Err(Ok("no enclosing ast.Node".to_owned()));
    }
    let lit = path.iter().rev().find_map(|&node| literal(node));
    let new = missing(file, typed, lit, pos)?;
    let lit = lit.ok_or_else(|| Ok("no composite literal".to_owned()))?;
    if new.is_empty() {
        return Err(Ok("no elements to fill".to_owned()));
    }
    let Expr::CompositeLit(at) = lit.kind() else {
        return Err(Ok("no composite literal".to_owned()));
    };
    let at = tree.get(at);
    let text = literal_text(file, lit, tree.list(at.elts), &new).map_err(Err)?;
    let formatted = gofmt::source(text.as_bytes()).map_err(|error| match error {
        FormatError::Syntax(words) => Ok(words),
        FormatError::TooDeep => Err(Unbuilt("a literal the printer cannot print")),
    })?;
    let indented = indent(
        &String::from_utf8_lossy(&formatted),
        &indent_of(file, at.lbrace),
    );
    let brace = indented.find('{').unwrap_or_default();
    Ok(Edit {
        start: at.lbrace,
        end: at.rbrace.plus(1),
        new: indented.get(brace..).unwrap_or_default().to_owned(),
    })
}

/// The text gopls formats for the literal `lit` with the elements
/// `elts` and the new ones `new`: each element with its comments,
/// after the comments of the literal before it.
fn literal_text(
    file: &File,
    lit: ExprId,
    elts: &[ExprId],
    new: &[(String, String)],
) -> Result<String, Unbuilt> {
    let tree = file.tree();
    let map = CommentMap::new(file);
    let comments = map.filter(tree, Node::Expr(lit));
    let mut comments = comments.iter().peekable();
    let group_pos = |group: Id<CommentGroup>| first_slash(tree, group);
    let mut text = String::from("_{\n");
    for &elt in elts {
        let (start, end) = (tree.pos(Node::Expr(elt)), tree.end(Node::Expr(elt)));
        while let Some(&&group) = comments.peek() {
            if group_pos(group) >= start {
                break;
            }
            for &comment in tree.list(tree.get(group).list) {
                text.push_str(&comment_text(file, comment));
                text.push('\n');
            }
            comments.next();
        }
        let own = map.filter(tree, Node::Expr(elt));
        let groups: Vec<CommentGroup> = own.iter().map(|&group| tree.get(group)).collect();
        let printed = print_commented(Config::GOFMT, file.source(), elt, &groups);
        let printed = printed.map_err(|_deep| Unbuilt("a literal the printer cannot print"))?;
        text.push_str(&String::from_utf8_lossy(&printed));
        text.push(',');
        while comments.next_if(|&&group| group_pos(group) < end).is_some() {}
        let after = groups.iter().flat_map(|group| tree.list(group.list));
        for &comment in after.filter(|comment| comment.slash >= end) {
            text.push_str(&comment_text(file, comment));
            text.push('\n');
            comments.next();
        }
        text.push('\n');
    }
    for (name, value) in new {
        text.push_str(name);
        text.push_str(": ");
        text.push_str(value);
        text.push_str(",\n");
    }
    text.push('}');
    Ok(text)
}

/// Where the first comment of `group` starts.
fn first_slash(tree: &Tree, group: Id<CommentGroup>) -> Pos {
    let list = tree.list(tree.get(group).list);
    list.first().map_or(Pos::NONE, |first| first.slash)
}

/// The text of `comment` as Go's `Comment.Text` has it: without
/// carriage returns.
fn comment_text(file: &File, comment: Comment) -> String {
    let raw = file
        .src()
        .get(comment.slash.offset()..comment.end.offset())
        .unwrap_or_default();
    let raw: Vec<u8> = raw.iter().copied().filter(|&byte| byte != b'\r').collect();
    String::from_utf8_lossy(&raw).into_owned()
}

/// x/tools' `indent`: each line of `text` but the first after
/// `indent`, without empty lines.
fn indent(text: &str, indent: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let mut out = String::with_capacity(text.len());
    for (at, line) in lines.iter().enumerate() {
        if line.is_empty() {
            continue;
        }
        if at != 0 {
            out.push_str(indent);
        }
        out.push_str(line);
        if at + 1 < lines.len() {
            out.push('\n');
        }
    }
    out
}

/// gopls's `populateMissingFields`: the name and value of each field
/// the literal `lit` lacks, in the order of the struct.
fn missing(
    file: &File,
    typed: Typed<'_>,
    lit: Option<ExprId>,
    pos: Pos,
) -> Result<Fields, Failure> {
    let store = typed.store;
    let typ = lit.and_then(|lit| type_of(typed.info, store, lit));
    let typ = typ.ok_or_else(|| Ok("no composite literal".to_owned()))?;
    let typ = deref(store, typ).map_err(Err)?;
    let Some(strukt) = struct_of(store, typ) else {
        let name = type_string(store, Some(typ), Qualifier::Called(typed.pkg));
        return Err(Ok(format!("{name} is not a (pointer to) struct type")));
    };
    let struct_type = gotypes::under(store, typ).unwrap_or(typ);
    let Some(Expr::CompositeLit(at)) = lit.map(ExprId::kind) else {
        return Err(Ok("no composite literal".to_owned()));
    };
    let explicit = named(file, typed, struct_type, at)?;
    let mut fields = Vec::new();
    add_fields(typed, strukt, &explicit, &mut fields);
    values(file, typed, struct_type, &fields, pos)
}

/// The fields the literal `at` names, true, and the embedded fields
/// its keys go through, false.
fn named(
    file: &File,
    typed: Typed<'_>,
    struct_type: TypeId,
    at: Id<CompositeLit>,
) -> Result<HashMap<ObjId, bool>, Failure> {
    let store = typed.store;
    let tree = file.tree();
    let promoted = promotes(typed.info.version());
    let mut explicit: HashMap<ObjId, bool> = HashMap::new();
    for &elt in tree.list(tree.get(at).elts) {
        let key = key_name(tree, elt).map_err(|Unkeyed| {
            Ok("cannot fill struct literal containing unkeyed elements".to_owned())
        })?;
        let Some(key) = key else {
            continue;
        };
        let name = String::from_utf8_lossy(tree.get(key).name(file.src()));
        let Some(seln) = lookup_selection(store, struct_type, true, (Some(typed.pkg), &name))
        else {
            continue;
        };
        if seln.index.as_slice().len() > 1 && !promoted {
            continue;
        }
        let is_var = store
            .objects
            .get(seln.obj)
            .is_some_and(|object| matches!(object.kind, ObjKind::Var { .. }));
        if !is_var {
            continue;
        }
        let both = |field: ObjId| {
            let name = store
                .objects
                .get(field)
                .map_or("", |object| store.names.get(object.name));
            Ok(format!(
                "cannot fill both {} and its subfields",
                quote(name)
            ))
        };
        if explicit.get(&seln.obj) == Some(&false) {
            return Err(both(seln.obj));
        }
        explicit.insert(seln.obj, true);
        for (field, _) in implicit(store, &seln) {
            if explicit.get(&field) == Some(&true) {
                return Err(both(field));
            }
            explicit.insert(field, false);
        }
    }
    Ok(explicit)
}

/// The name and value of each of `fields` of the struct `struct_type`
/// at `pos`: a name in scope whose name fits, else a zero value.
fn values(
    file: &File,
    typed: Typed<'_>,
    struct_type: TypeId,
    fields: &[ObjId],
    pos: Pos,
) -> Result<Fields, Failure> {
    let store = typed.store;
    let wanted: Vec<TypeId> = fields
        .iter()
        .filter_map(|&field| store.objects.get(field)?.typ)
        .collect();
    let matches = matching(file, typed, &wanted, pos);
    let renamed = file.renamed();
    let speller = Speller {
        store,
        pkg: typed.pkg,
        renamed: &renamed,
    };
    let mut new = Vec::new();
    for &field in fields {
        let Some(object) = store.objects.get(field) else {
            continue;
        };
        let name = store.names.get(object.name);
        let found = lookup_field_or_method(store, struct_type, true, (Some(typed.pkg), name));
        if !matches!(found, Lookup::Found { obj, .. } if obj == field) {
            return Err(Ok(format!("field {name} shadowed")));
        }
        let Some(typ) = object.typ else {
            continue;
        };
        let names = matches.iter().find(|(have, _)| *have == typ);
        let names: Vec<&str> = names.map_or_else(Vec::new, |(_, names)| {
            names.iter().map(String::as_str).collect()
        });
        let best = gofuzzy::best_match(name, &names);
        let mut value = String::new();
        if !best.is_empty() {
            value.push_str(best);
        } else if !speller.value(&mut value, typ) {
            continue;
        }
        new.push((name.to_owned(), value));
    }
    Ok(new)
}

/// Appends the fields of `strukt` that the package can fill and the
/// literal does not name, going into each embedded field whose own
/// fields it names.
fn add_fields(
    typed: Typed<'_>,
    strukt: gotypes::Struct,
    explicit: &HashMap<ObjId, bool>,
    out: &mut Vec<ObjId>,
) {
    let store = typed.store;
    let mut ahead = vec![(strukt, 0)];
    while let Some((strukt, at)) = ahead.pop() {
        let fields = fields_of(store, strukt);
        let Some(&field) = fields.get(at) else {
            continue;
        };
        ahead.push((strukt, at + 1));
        if !fillable(store, typed.pkg, field) {
            continue;
        }
        match explicit.get(&field) {
            None => out.push(field),
            Some(true) => {}
            Some(false) => {
                let inner = store.objects.get(field).and_then(|object| object.typ);
                let inner = inner.and_then(|typ| deref(store, typ).ok());
                if let Some(inner) = inner.and_then(|typ| struct_of(store, typ)) {
                    ahead.push((inner, 0));
                }
            }
        }
    }
}
