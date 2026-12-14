//! The hover of a package: of the name in the package clause, of an
//! import, and of a name that stands for an imported package. gopls's
//! `hoverPackageName` and `hoverPackageRef`.

use std::sync::Arc;

use gocheck::FileInfo;
use gosyntax::ast::ImportSpec;
use gosyntax::literal::{quote, unquote_bytes};
use gotypes::{ObjId, ObjKind};
use protocol::Range;

use super::name::{Belongs, doc_text};
use super::{File, Hover, Told, Types, Unbuilt};

/// What the server knows of a package that a hover shows.
#[derive(Debug)]
pub struct Listed {
    /// The name of the package.
    pub name: String,
    /// The first of its files for the compiler that has a doc comment
    /// on its package clause.
    pub documented: Option<Arc<File>>,
    /// Whether it is a package built for a test.
    pub for_test: bool,
    /// Its module.
    pub module: Belongs,
}

/// What the server knows of the package of the hovered file.
#[derive(Debug)]
pub struct Own {
    /// What it knows of any package.
    pub listed: Listed,
    /// The path of the package, unless it is made of files named on
    /// a command line.
    pub path: Option<String>,
    /// The path of its module, if it has one.
    pub module: Option<String>,
}

/// What gopls shows of the package `listed`: its name and doc comment.
fn told(listed: &Listed) -> Result<Told, Unbuilt> {
    let documentation = match &listed.documented {
        Some(file) => doc_text(file, file.tree().file().doc)?,
        None => String::new(),
    };
    Ok(Told {
        signature: format!("package {}", listed.name),
        synopsis: String::from_utf8_lossy(&doccomment::synopsis(documentation.as_bytes()))
            .into_owned(),
        documentation,
        ..Told::default()
    })
}

/// The lines gopls lists below the documentation of the package of the
/// hovered file: its path, its module and the Go version the file is
/// checked for.
fn attributes(own: &Own, info: &FileInfo, package_version: &str) -> String {
    let mut attrs: Vec<(&str, String)> = Vec::new();
    if let Some(path) = &own.path {
        attrs.push(("Package path", path.clone()));
    }
    if let Some(module) = &own.module {
        attrs.push(("Module", module.clone()));
    }
    let version = info.version();
    if !version.is_empty() {
        let title = if version == package_version {
            "Language version"
        } else {
            "Language version (current file)"
        };
        attrs.push((title, gover::version::lang(version).into_owned()));
    }
    let lines: Vec<String> = attrs
        .into_iter()
        .map(|(title, value)| format!(" - {title}: {value}"))
        .collect();
    lines.join("\n")
}

/// The hover of the name of the package clause of `file`, at `range`:
/// gopls's `hoverPackageName`.
pub fn clause(info: &FileInfo, types: Types<'_>, range: Range) -> Hover {
    let own = types.sources.own();
    let store = types.store;
    let package_version = store
        .packages
        .get(types.pkg)
        .map_or("", |package| store.names.get(package.go_version));
    match told(&own.listed) {
        Ok(told) => {
            let footer = attributes(&own, info, package_version);
            Hover::Told(range, Box::new(Told { footer, ..told }))
        }
        Err(unbuilt) => Hover::Unbuilt(unbuilt),
    }
}

/// The hover of the import `spec` of `file`: gopls's
/// `hoverPackageRef` for its path, with the range of the path.
pub fn import(file: &File, types: Types<'_>, spec: &ImportSpec) -> Hover {
    let tree = file.tree();
    let path = tree.get(spec.path);
    let Some(range) = file.range(path.pos, path.end) else {
        return Hover::Unbuilt(Unbuilt::Unplaced);
    };
    // gopls looks up the empty path for a path it cannot unquote.
    let value = path.value(file.src());
    let unquoted = unquote_bytes(&value).unwrap_or_default();
    let unquoted = String::from_utf8_lossy(&unquoted);
    let Some(listed) = types.sources.imported(&unquoted) else {
        return Hover::Failed(format!("no package data for import {}", quote(&unquoted)).into());
    };
    match told(&listed) {
        Ok(told) => Hover::Told(range, Box::new(told)),
        Err(unbuilt) => Hover::Unbuilt(unbuilt),
    }
}

/// The hover of a name at `range` that stands for the imported package
/// `obj`, with a link to the documentation of that package.
pub fn named(types: Types<'_>, range: Range, obj: ObjId) -> Hover {
    let store = types.store;
    let Some(object) = store.objects.get(obj) else {
        return Hover::Nothing;
    };
    let ObjKind::PkgName { imported } = object.kind else {
        return Hover::Nothing;
    };
    let path = gotypes::path(store, imported);
    let Some(listed) = types.sources.imported(path) else {
        return Hover::Failed(format!("no package data for {}", types.sources.here()).into());
    };
    let link_path = if listed.for_test || types.sources.private(path) {
        String::new()
    } else if let Belongs::Versioned(module, resolved) = &listed.module {
        path.replacen(module.as_str(), resolved, 1)
    } else {
        path.to_owned()
    };
    match told(&listed) {
        Ok(told) => Hover::Told(
            range,
            Box::new(Told {
                symbol_name: store.names.get(object.name).to_owned(),
                link_path,
                ..told
            }),
        ),
        Err(unbuilt) => Hover::Unbuilt(unbuilt),
    }
}
