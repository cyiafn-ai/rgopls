//! What the hover of a type name shows beside its signature: its
//! declaration as gopls prints it with `format.Node`, the fields its
//! embedded fields promote, the methods of its intuitive method set,
//! and for an alias of a defined type the declaration of that type.

use gofmt::{Config, Mode, print_type_spec};
use gosyntax::ast::{Expr, Id, Spec, SpecId, TypeSpec};
use gotypes::{
    ObjId, ObjKind, PkgId, Spelling, Store, Type, TypeId, is_interface, is_type_param,
    lookup_field_or_method, method_set, method_string, pointer_method_set, type_string,
};
use tabwriter::{Flags, Layout, Writer};

use super::super::references::origin;
use super::decl::{self, Declared};
use super::signature::Place;
use super::{File, Types, Unbuilt};

/// What gopls shows of a type name that is no type parameter.
#[derive(Debug, Default)]
pub struct Shown {
    /// The declaration, with the size at its declaration at the end
    /// of its first line, and the declaration of the defined type an
    /// alias stands for after a blank line.
    pub decl: String,
    /// What the hover tells in place of a signature: the declaration
    /// without that of the defined type, and the methods.
    pub signature: String,
    /// The methods, one on each line.
    pub methods: String,
    /// The table of promoted fields, or nothing.
    pub promoted: String,
}

/// gopls's `typeDeclContent`: `type` and the spec `declared` holds,
/// printed as `format.Node` does without its comments, and the spec.
/// A declaration as gopls prints it, and its spec.
type Printed = (String, Id<TypeSpec>);

fn declaration(file: &File, declared: Declared) -> Result<Printed, Unbuilt> {
    // gopls fails where no spec declares the name, which a type
    // checked from a file of its own never meets.
    let Some(Spec::Type(spec)) = declared.spec.map(SpecId::kind) else {
        return Err(Unbuilt::Unplaced);
    };
    let config = Config {
        mode: Mode::USE_SPACES
            .with(Mode::TAB_INDENT)
            .with(Mode::NORMALIZE_NUMBERS),
        tabwidth: 8,
        indent: 0,
    };
    let printed =
        print_type_spec(config, file.source(), spec).map_err(|_too_deep| Unbuilt::Deep)?;
    let text = String::from_utf8_lossy(&printed);
    Ok((format!("type {text}"), spec))
}

/// The names of the methods that the interface type of `spec` names
/// one to a line: gopls shows them in the declaration already.
fn explicit(file: &File, spec: Id<TypeSpec>) -> Vec<&[u8]> {
    let (tree, src) = (file.tree(), file.src());
    let Expr::InterfaceType(iface) = tree.get(spec).ty.kind() else {
        return Vec::new();
    };
    let methods = tree.get(tree.get(iface).methods).list;
    tree.list(methods)
        .iter()
        .filter_map(|method| match tree.list(method.names) {
            &[name] => Some(tree.get(name).name(src)),
            _ => None,
        })
        .collect()
}

/// Whether the package `pkg` sees `obj`: gopls's `accessibleTo`.
fn accessible(store: &Store, obj: ObjId, pkg: PkgId) -> bool {
    store
        .objects
        .get(obj)
        .is_some_and(|object| store.names.is_exported(object.name) || object.pkg == Some(pkg))
}

/// The methods of x/tools' `IntuitiveMethodSet` of `typ`: those of a
/// pointer to it, unless it is an interface or a pointer to a type
/// that is none. The method of the type itself that gopls puts in the
/// place of one of the pointer is the same function.
fn intuitive(store: &Store, typ: TypeId) -> Vec<ObjId> {
    let pointer_to_concrete = matches!(
        store.types.get(gotypes::unalias(store, typ)),
        Type::Pointer(elem) if !is_interface(store, elem)
    );
    let set = if is_interface(store, typ) || pointer_to_concrete {
        method_set(store, typ)
    } else {
        pointer_method_set(store, typ)
    };
    set.selections()
        .iter()
        .map(|selection| selection.obj)
        .collect()
}

/// The methods gopls lists for the type `typ` declared by `spec`,
/// one to a line.
fn methods(
    types: Types<'_>,
    typ: TypeId,
    (file, spec): (&File, Id<TypeSpec>),
    spelling: Spelling<'_>,
) -> String {
    let store = types.store;
    let skipped = explicit(file, spec);
    let listed = intuitive(store, typ).into_iter().filter(|&method| {
        let name = store
            .objects
            .get(method)
            .map(|object| store.names.get(object.name));
        accessible(store, method, types.pkg)
            && !name.is_some_and(|name| skipped.contains(&name.as_bytes()))
    });
    let lines: Vec<String> = listed
        .map(|method| method_string(store, method, spelling))
        .collect();
    lines.join("\n")
}

/// The struct type `typ` is or points to, through an alias: x/tools'
/// `Unpointer` and then the underlying type.
fn struct_fields(store: &Store, typ: TypeId) -> Vec<ObjId> {
    let typ = if let Type::Pointer(elem) = store.types.get(gotypes::unalias(store, typ)) {
        elem
    } else {
        typ
    };
    if let Some(Type::Struct(strukt)) =
        gotypes::under(store, typ).map(|under| store.types.get(under))
    {
        strukt.fields.of(&store.types.pools().objs).to_vec()
    } else {
        Vec::new()
    }
}

/// A field gopls lists as promoted, and the embedded fields it is
/// promoted through.
type Promoted = (ObjId, Vec<ObjId>);

/// Walks the fields of `typ` below the embedded fields `stack`,
/// collecting those that `wanted` keeps: gopls's `promotedFields`.
fn visit<F: FnMut(ObjId, &[ObjId])>(
    store: &Store,
    typ: TypeId,
    stack: &mut Vec<ObjId>,
    found: &mut F,
) {
    for field in struct_fields(store, typ) {
        let Some(object) = store.objects.get(field) else {
            continue;
        };
        if object.is_embedded() {
            // An embedded field met again on the way ends a cycle.
            let met = stack
                .iter()
                .any(|&seen| origin(store, seen) == origin(store, field));
            if met {
                continue;
            }
            if let Some(below) = object.typ {
                stack.push(field);
                visit(store, below, stack, found);
                stack.pop();
            }
        }
        if !stack.is_empty() {
            found(field, stack);
        }
    }
}

/// The table gopls shows of the fields that embedded fields of `typ`
/// promote and that the package sees, or nothing.
fn promoted(types: Types<'_>, typ: TypeId, spelling: Spelling<'_>) -> String {
    let store = types.store;
    let mut fields: Vec<Promoted> = Vec::new();
    let mut keep = |field: ObjId, stack: &[ObjId]| {
        let Some(object) = store.objects.get(field) else {
            return;
        };
        let name = store.names.get(object.name);
        // The field is promoted and nothing at a smaller depth hides it.
        let shown = matches!(
            lookup_field_or_method(store, typ, true, (object.pkg, name)),
            gotypes::Lookup::Found { obj, index, .. } if obj == field && index.as_slice().len() > 1
        );
        if shown && accessible(store, field, types.pkg) {
            fields.push((field, stack.to_vec()));
        }
    };
    visit(store, typ, &mut Vec::new(), &mut keep);
    if fields.is_empty() {
        return String::new();
    }
    let name = |field: ObjId| {
        store
            .objects
            .get(field)
            .map_or("", |object| store.names.get(object.name))
    };
    let layout = Layout {
        minwidth: 0,
        tabwidth: 8,
        padding: 1,
        padchar: b' ',
        flags: Flags::NONE,
    };
    let mut table = Writer::new(b"// Embedded fields:\n".to_vec(), layout);
    for (field, stack) in fields {
        let typ = store.objects.get(field).and_then(|object| object.typ);
        let path: Vec<&str> = stack.into_iter().map(name).collect();
        let line = format!(
            "{}\t{}\t// through {}\t\n",
            name(field),
            type_string(store, typ, spelling),
            path.join(".")
        );
        table.write(line.as_bytes());
    }
    table.flush();
    let mut out = table.into_output();
    out.push(b'\n');
    String::from_utf8_lossy(&out).into_owned()
}

/// The declaration of the defined type that the alias `typ` stands for
/// on its right, as gopls's `findRhsTypeDecl` gives it: nothing for any
/// other type, or where the declaration cannot be read.
fn aliased(types: Types<'_>, typ: TypeId) -> String {
    let store = types.store;
    let Type::Alias(at) = store.types.get(typ) else {
        return String::new();
    };
    let rhs = store.types.alias(at).and_then(|alias| alias.rhs);
    let Some(Type::Named(named)) = rhs.map(|rhs| store.types.get(rhs)) else {
        return String::new();
    };
    let Some(declaring) = store
        .types
        .named(named)
        .and_then(|named| types.sources.declaring(named.obj))
    else {
        return String::new();
    };
    let declared = decl::declared(&declaring.file, declaring.pos);
    declaration(&declaring.file, declared).map_or_else(|_| String::new(), |(text, _)| text)
}

/// What gopls shows of the type name `obj` declared at `place`, with
/// `size` at its declaration, or none for a type parameter and any
/// object that is no type name.
pub fn shown(
    types: Types<'_>,
    obj: ObjId,
    place: Place<'_>,
    spelling: Spelling<'_>,
    size: &str,
) -> Result<Option<Shown>, Unbuilt> {
    let store = types.store;
    let typ = store
        .objects
        .get(obj)
        .filter(|object| matches!(object.kind, ObjKind::TypeName))
        .and_then(|object| object.typ);
    let Some(typ) = typ.filter(|&typ| !is_type_param(store, typ)) else {
        return Ok(None);
    };
    let (mut decl, spec) = declaration(place.file, place.declared)?;
    if !size.is_empty() {
        let line_end = decl.find('\n').unwrap_or(decl.len());
        decl.insert_str(line_end, &format!(" // {size}"));
    }
    let methods = methods(types, typ, (place.file, spec), spelling);
    let signature = format!("{decl}\n{methods}");
    let rhs = aliased(types, typ);
    if !rhs.is_empty() {
        decl.push_str("\n\n");
        decl.push_str(&rhs);
    }
    Ok(Some(Shown {
        decl,
        signature,
        methods,
        promoted: promoted(types, typ, spelling),
    }))
}
