//! The tokens of comments: gopls's `tokenVisitor.comment`, its doc
//! links and `godirective`.

use gosyntax::ast::{Comment, Pos};
use gotypes::{Lookup, ObjId, ObjKind, Type, lookup_field_or_method};

use super::idents::object_kind;
use super::{Kind, Mods, Scan};

/// The directives of the Go compiler and of `go/build` that gopls
/// marks: its `godirectives`.
const DIRECTIVES: [&str; 9] = [
    "noescape",
    "uintptrescapes",
    "noinline",
    "norace",
    "nosplit",
    "linkname",
    "build",
    "binary-only-package",
    "embed",
];

/// The schemes of a link that is no doc link: gopls's `isScheme`.
const SCHEMES: [&[u8]; 7] = [
    b"file", b"ftp", b"gopher", b"http", b"https", b"mailto", b"nntp",
];

/// A doc link in a line: where the match ends, after its `]`, and
/// where the name in it starts and ends.
#[derive(Clone, Copy, Debug)]
struct Link {
    /// Just after the `]`.
    end: usize,
    /// Where the name starts.
    name_start: usize,
    /// Where it ends.
    name_end: usize,
}

/// The character at `at` in `line` and its length, with Go's
/// replacement character for a byte that starts no UTF-8 character.
fn char_at(line: &[u8], at: usize) -> Option<(char, usize)> {
    let rest = line.get(at..)?;
    let first = *rest.first()?;
    let width = match first {
        0..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        _ => 4,
    };
    let decoded = rest
        .get(..width)
        .and_then(|bytes| std::str::from_utf8(bytes).ok())
        .and_then(|text| text.chars().next());
    Some(decoded.map_or(('\u{FFFD}', 1), |ch| (ch, width)))
}

/// Where the name `[\pL_][\pL_0-9]*` that starts at `at` ends, if one
/// starts there.
fn word_end(line: &[u8], at: usize) -> Option<usize> {
    let (first, width) = char_at(line, at)?;
    if !(first == '_' || gounicode::is_letter(first)) {
        return None;
    }
    let mut end = at + width;
    while let Some((ch, width)) = char_at(line, end) {
        if !(ch == '_' || ch.is_ascii_digit() || gounicode::is_letter(ch)) {
            break;
        }
        end += width;
    }
    Some(end)
}

/// The doc link that starts at the `[` at `at`, if one does: the
/// pattern `\[\*?([\pL_][\pL_0-9]*(\.[\pL_][\pL_0-9]*){0,2})]`.
fn link_at(line: &[u8], at: usize) -> Option<Link> {
    let mut start = at + 1;
    if line.get(start) == Some(&b'*') {
        start += 1;
    }
    let mut end = word_end(line, start)?;
    for _ in 0..2 {
        if line.get(end) != Some(&b'.') {
            break;
        }
        let Some(next) = word_end(line, end + 1) else {
            break;
        };
        end = next;
    }
    (line.get(end) == Some(&b']')).then_some(Link {
        end: end + 1,
        name_start: start,
        name_end: end,
    })
}

/// The doc links of `line`, leftmost first and apart, but those that
/// a URL with a known scheme follows: gopls's `findDocLinkIndices`.
fn links(line: &[u8]) -> Vec<Link> {
    let mut found = Vec::new();
    let mut at = 0;
    while let Some(open) = line
        .get(at..)
        .and_then(|rest| rest.iter().position(|&b| b == b'['))
    {
        let open = at + open;
        let Some(hit) = link_at(line, open) else {
            at = open + 1;
            continue;
        };
        at = hit.end;
        if !is_url(line.get(hit.end..).unwrap_or_default()) {
            found.push(hit);
        }
    }
    found
}

/// Whether `rest`, after a link, is `:` and a URL with a known scheme.
fn is_url(rest: &[u8]) -> bool {
    let Some(url) = rest.strip_prefix(b":") else {
        return false;
    };
    let url = url.trim_ascii();
    let Some(cut) = url.windows(3).position(|window| window == b"://") else {
        return false;
    };
    url.get(..cut)
        .is_some_and(|scheme| SCHEMES.contains(&scheme))
}

/// Notes the tokens of the comments that are in the part.
pub(super) fn comments(scan: &mut Scan<'_>) {
    let tree = scan.tree();
    let comments: Vec<Comment> = tree.all::<Comment>().to_vec();
    for comment in comments {
        let text = comment.text(scan.file.src()).into_owned();
        let end = comment
            .slash
            .plus(u32::try_from(text.len()).unwrap_or(u32::MAX));
        if end <= scan.start || comment.slash >= scan.end {
            continue;
        }
        if text.starts_with(b"//go:") {
            directive(scan, comment.slash, &text);
        } else {
            plain(scan, comment.slash, &text);
        }
    }
}

/// Notes the tokens of the comment `text` at `pos`, with a token
/// for each name of a doc link that names something.
fn plain(scan: &mut Scan<'_>, pos: Pos, text: &[u8]) {
    let mut pos = pos;
    for line in text.split(|&byte| byte == b'\n') {
        let mut last = 0;
        for link in links(line) {
            let name = line.get(link.name_start..link.name_end).unwrap_or_default();
            let objects = linked(scan, &String::from_utf8_lossy(name));
            if objects.is_empty() {
                continue;
            }
            if last < link.name_start {
                scan.token(
                    at(pos, last),
                    link.name_start - last,
                    Kind::Comment,
                    Mods::NONE,
                );
            }
            named(scan, at(pos, link.name_start), name, objects);
            last = link.name_end;
        }
        if last != text.len() {
            let len = line.len().saturating_sub(last);
            scan.token(at(pos, last), len, Kind::Comment, Mods::NONE);
        }
        pos = at(pos, line.len() + 1);
    }
}

/// Notes the tokens of the name `name` of a doc link at `pos`, whose
/// parts name `objects`: each part by what it names, each dot as a
/// comment.
fn named(scan: &mut Scan<'_>, pos: Pos, name: &[u8], objects: Vec<ObjId>) {
    let mut offset = 0;
    let parts = name.split(|&byte| byte == b'.');
    for (index, (obj, part)) in objects.into_iter().zip(parts).enumerate() {
        if index > 0 {
            scan.token(at(pos, offset), 1, Kind::Comment, Mods::NONE);
            offset += 1;
        }
        if let Some((kind, mods)) = object_kind(scan.typed.store, obj, Mods::NONE) {
            scan.token(at(pos, offset), part.len(), kind, mods);
        }
        offset += part.len();
    }
}

/// The objects that each part of the name of a doc link names, or
/// none where one of them names nothing: the `lookupObjects` of
/// gopls's `tokenVisitor.comment`.
fn linked(scan: &Scan<'_>, name: &str) -> Vec<ObjId> {
    let store = scan.typed.store;
    let mut objects = Vec::new();
    let Some(mut scope) = store.packages.get(scan.typed.pkg).map(|pkg| pkg.scope) else {
        return objects;
    };
    let mut name = name;
    if let Some((pkg, suffix)) = name.split_once('.')
        && let Some(Some(obj)) = scan.imports.by_name.get(pkg)
        && let Some(ObjKind::PkgName { imported }) =
            store.objects.get(*obj).map(|object| object.kind)
        && let Some(imported) = store.packages.get(imported)
    {
        objects.push(*obj);
        scope = imported.scope;
        name = suffix;
    }
    let lookup = |name: &str| {
        let name = store.names.find(name)?;
        store.scopes.lookup(scope, name)
    };
    if let Some((recv, method)) = name.split_once('.') {
        let Some(obj) = lookup(recv) else {
            return Vec::new();
        };
        let object = store.objects.get(obj);
        let typ = object.filter(|object| matches!(object.kind, ObjKind::TypeName));
        let typ = typ.and_then(|object| object.typ);
        let Some(typ) = typ.filter(|&typ| matches!(store.types.get(typ), Type::Named(_))) else {
            return Vec::new();
        };
        objects.push(obj);
        let wanted = (Some(scan.typed.pkg), method);
        let Lookup::Found { obj: found, .. } = lookup_field_or_method(store, typ, true, wanted)
        else {
            return Vec::new();
        };
        objects.push(found);
        return objects;
    }
    let Some(obj) = lookup(name) else {
        return Vec::new();
    };
    let Some(object) = store.objects.get(obj) else {
        return Vec::new();
    };
    let package = matches!(object.kind, ObjKind::PkgName { .. });
    if !package && !store.names.is_exported(object.name) {
        return Vec::new();
    }
    objects.push(obj);
    objects
}

/// Notes the tokens of the comment `text` at `pos`, which starts
/// with `//go:`: gopls's `godirective`.
fn directive(scan: &mut Scan<'_>, pos: Pos, text: &[u8]) {
    let space = text.iter().position(|&byte| byte == b' ');
    let (directive, args) = space.map_or((text, &b""[..]), |space| {
        (
            text.get(..space).unwrap_or_default(),
            text.get(space + 1..).unwrap_or_default(),
        )
    });
    let kind = directive.get("//go:".len()..).unwrap_or_default();
    if !DIRECTIVES.iter().any(|known| known.as_bytes() == kind) {
        scan.token(pos, text.len(), Kind::Comment, Mods::NONE);
        return;
    }
    scan.token(pos, 2, Kind::Comment, Mods::NONE);
    scan.token(at(pos, 2), directive.len() - 2, Kind::Namespace, Mods::NONE);
    if !args.is_empty() {
        scan.token(
            at(pos, directive.len() + 1),
            args.len(),
            Kind::Comment,
            Mods::NONE,
        );
    }
}

/// The position `bytes` after `pos`.
fn at(pos: Pos, bytes: usize) -> Pos {
    pos.plus(u32::try_from(bytes).unwrap_or(u32::MAX))
}
