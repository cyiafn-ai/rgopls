//! `textDocument/definition`: gopls's `internal/server/definition.go`,
//! and what its `golang.Definition` reads besides the file asked
//! about: the files of an imported package, of the package itself,
//! of the built-ins and of assembly, and the file that declares an
//! object.

use std::io::Write;

use gosyntax::literal::quote;
use gotypes::{ObjId, ObjKind, Object};
use jsonrpc::{Reply, ResponseError};
use lsptypes::Value;
use protocol::{Mapper, Range};

use super::checking::{self, Held};
use super::diagnostics::write_range;
use super::lookup::{self, Asked, Read, UNPLACED};
use super::server::Server;
use super::view::View;
use crate::golang::File;
use crate::golang::definition::builtin::{self, Lost};
use crate::golang::definition::{self, Header, Target, Unbuilt};
use crate::kind::Kind;
use crate::metadata::Package;

/// What rgopls answers for an assembly file, whose definitions gopls
/// finds with its own reading of assembly.
const ASSEMBLY: &str = "rgopls: definitions in assembly files are not built yet";

/// What rgopls answers for a template file, whose definitions gopls
/// finds with its own parser of templates.
const TEMPLATE: &str = "rgopls: definitions in template files are not built yet";

/// What rgopls answers for a file whose text gopls changes ten times
/// and then logs.
const STUCK: &str = "rgopls: definitions in a file that gopls changes ten times are not built yet";

/// What rgopls answers on a `//go:linkname` line, where gopls looks
/// for the linked name in the packages of the view.
const LINKNAME: &str = "rgopls: definitions of linkname directives are not built yet";

/// What rgopls answers on a `//go:embed` line, where gopls looks for
/// a file that the pattern matches.
const EMBED: &str = "rgopls: definitions of embed directives are not built yet";

/// What rgopls answers in a comment with a square bracket, where
/// gopls looks for a doc link.
const DOC_LINK: &str = "rgopls: definitions of doc links in comments are not built yet";

/// What rgopls answers where a file of the package to go to has a
/// package clause the parser gives up on. gopls then answers with
/// positions of its own file set, which differ from run to run.
const CLAUSE: &str = "rgopls: definitions in a file without a package clause are not built yet";

/// What rgopls answers for a built-in in a view that did not load
/// the package `builtin`: gopls names the folder as the editor does,
/// which the view does not keep.
const NO_BUILTIN: &str =
    "rgopls: definitions of built-ins without the package builtin are not built yet";

/// What rgopls answers where gopls dies: for the method of `error`
/// when the file of the built-ins does not declare it as the first
/// element of the interface `error`.
const FATAL: &str = "rgopls: gopls dies of a builtin file without the method of error";

/// What rgopls answers for an object whose place gopls reports as a
/// bug or with positions of its own file set: one without a file,
/// one that ends past its file, and a built-in that is neither of
/// the universe nor the method of `error`.
const ODD: &str = "rgopls: definitions of objects without a place in a file are not built yet";

/// A part of a file.
#[derive(Debug, PartialEq, Eq)]
struct Location {
    uri: String,
    range: Range,
}

/// The header of a Go file with the text it was read from.
type Headed = (Header, Vec<u8>);

/// The places a request finds, or what it says instead.
type Found = Result<Vec<Location>, ResponseError<'static>>;

/// The error `text`, as the answer of a request.
fn failed<T, S: Into<String>>(text: S) -> Result<T, ResponseError<'static>> {
    Err(ResponseError::new(0, text.into()))
}

/// The file `uri` is in the view and the package that a request asks
/// about, with the session that reads their files.
struct Seek<'a, W> {
    server: &'a Server<W>,
    view: &'a View,
    package: &'a Package,
    /// The file asked about, as the editor names it.
    uri: &'a str,
}

impl<W: Write + Send> Seek<'_, W> {
    /// The part from `start` up to `end` of the file `uri`, whose
    /// text is `text`: gopls's `Mapper.OffsetLocation`.
    fn part(&self, uri: &str, text: &[u8], start: usize, end: usize) -> Found {
        let open = self.server.session.overlay(uri);
        let range = open.map_or_else(
            || Mapper::new(text).offset_range(start, end),
            |open| Mapper::with_lines(text, open.lines()).offset_range(start, end),
        );
        match range {
            Ok(range) => Ok(vec![Location {
                uri: uri.to_owned(),
                range,
            }]),
            Err(error) => failed(error.to_string()),
        }
    }

    /// The header of the Go file `uri` with its text, or nothing for
    /// a file that cannot be read.
    ///
    /// # Errors
    ///
    /// [`CLAUSE`] for a file whose package clause is broken.
    fn header(&self, uri: &str) -> Result<Option<Headed>, ResponseError<'static>> {
        let Ok(text) = self.server.session.text(uri) else {
            return Ok(None);
        };
        let header = definition::header(&text);
        header.map_or_else(
            || failed(CLAUSE),
            |header| Ok(Some((header, text.into_owned()))),
        )
    }

    /// The files of the package that the package imports as `path`,
    /// each from its `package` to the end of its imports: the second
    /// half of gopls's `importDefinition`.
    fn imported(&self, path: &str) -> Found {
        let imports = self.package.deps_by_imp_path.iter();
        let import = imports.clone().find(|import| import.path.as_str() == path);
        let Some(id) = import.and_then(|import| import.to.as_ref()) else {
            return failed(format!("failed to resolve import {}", quote(path)));
        };
        let quoted = quote(id.as_str());
        let Some(package) = self.view.packages.graph.package(id.as_str()) else {
            return failed(format!("missing information for package {quoted}"));
        };
        let mut found = Vec::new();
        for uri in &package.compiled_go_files {
            if let Some((header, text)) = self.header(uri.as_str())? {
                found.extend(self.part(uri.as_str(), &text, header.package, header.end)?);
            }
        }
        if found.is_empty() {
            return failed(format!("package {quoted} has no readable files"));
        }
        Ok(found)
    }

    /// The name in the package clause of the first file of the
    /// package that documents it, or else of the file asked about.
    fn clause(&self) -> Found {
        for uri in &self.package.compiled_go_files {
            if let Ok(Some((header, text))) = self.header(uri.as_str())
                && header.documented
            {
                return self.part(uri.as_str(), &text, header.name.0, header.name.1);
            }
        }
        match self.header(self.uri)? {
            Some((header, text)) => self.part(self.uri, &text, header.name.0, header.name.1),
            None => failed(CLAUSE),
        }
    }

    /// Where the file `uri`, which stands for Go's built-ins,
    /// declares `name`, or the first method of the interface `name`
    /// with `method`.
    fn declared(&self, uri: &str, name: &str, method: bool) -> Found {
        let place = |file: &File<'_>| builtin::place(file, name, method);
        let range = match lookup::parse_go(self.server, uri, place) {
            Read::Go(Ok(range)) => range,
            Read::Go(Err(Lost::Undeclared)) => {
                return failed(format!("internal error: no object for {name}"));
            }
            Read::Go(Err(Lost::Fatal)) => return failed(FATAL),
            Read::Go(Err(Lost::Unplaced)) => return failed(UNPLACED),
            Read::Other(_) => return failed(ODD),
            Read::Unread(error) => return failed(error),
        };
        Ok(vec![Location {
            uri: uri.to_owned(),
            range,
        }])
    }

    /// Where the built-in `object` is declared in the files that
    /// stand for Go's `unsafe.go` and `builtin.go`: gopls's
    /// `builtinDecl`.
    fn builtin(&self, object: &Object) -> Found {
        let store = self.view.typed.store();
        let name = store.names.get(object.name);
        if object.pkg == Some(store.universe.unsafe_pkg) {
            let mut listed = self.view.packages.graph.for_package_path("unsafe");
            let Some(package) = listed.next() else {
                return failed("no metadata for package 'unsafe'");
            };
            let Some(uri) = package.go_files.first() else {
                return failed("no files for package 'unsafe'");
            };
            return self.declared(uri.as_str(), name, false);
        }
        let Some(uri) = self.view.packages.builtin.as_deref() else {
            return failed(NO_BUILTIN);
        };
        if object.parent == Some(store.universe.scope) {
            self.declared(uri, name, false)
        } else if name == "Error" {
            self.declared(uri, "error", true)
        } else {
            failed(ODD)
        }
    }

    /// Where the object `object` is declared: gopls's
    /// `ObjectLocation`. The name is looked for in the text of its
    /// file as it is now, at the offset it had when the file was
    /// checked.
    fn object(&self, object: ObjId) -> Found {
        let store = self.view.typed.store();
        let Some(object) = store.objects.get(object) else {
            return failed(ODD);
        };
        if !object.pos.is_valid() {
            return self.builtin(object);
        }
        // The name of an import that is the name of its package is
        // taken to be unwritten, and the quoted path stands for it.
        let unwritten = if let ObjKind::PkgName { imported } = object.kind {
            let imported = store.packages.get(imported);
            imported.filter(|imported| imported.name == object.name)
        } else {
            None
        };
        let quoted = unwritten.map(|imported| store.names.get(imported.path).len() + 2);
        let len = quoted.unwrap_or_else(|| store.names.get(object.name).len());
        let Some(placed) = self.view.typed.place(object.pos) else {
            return failed(ODD);
        };
        // gopls takes the position after the end of the file for the
        // end.
        let end = placed.offset + len;
        if end > placed.size + 1 {
            return failed(ODD);
        }
        let uri = placed.uri.as_str();
        match self.server.session.text(uri) {
            Ok(text) => self.part(uri, &text, placed.offset, end.min(placed.size)),
            Err(error) => failed(error),
        }
    }

    /// Where the assembly files of the package define the function
    /// `name`: gopls's `nonGoDefinition`.
    fn assembly(&self, name: &str) -> Found {
        for uri in &self.package.asm_files {
            let Ok(text) = self.server.session.text(uri.as_str()) else {
                continue;
            };
            if let Some((start, end)) = definition::in_assembly(&text, name) {
                return self.part(uri.as_str(), &text, start, end);
            }
        }
        failed(format!("can't find non-Go definition of {name}"))
    }

    /// The places that `target` stands for.
    fn places(&self, target: Target) -> Found {
        match target {
            Target::Import(path) => self.imported(&path),
            Target::Package => self.clause(),
            Target::Here(range) => Ok(vec![Location {
                uri: self.uri.to_owned(),
                range,
            }]),
            Target::Object(object) => self.object(object),
            Target::Assembly(name) => self.assembly(&name),
            Target::Nothing => Ok(Vec::new()),
            Target::Failed(text) => failed(text),
            Target::Unbuilt(Unbuilt::Linkname) => failed(LINKNAME),
            Target::Unbuilt(Unbuilt::Embed) => failed(EMBED),
            Target::Unbuilt(Unbuilt::DocLink) => failed(DOC_LINK),
            Target::Unbuilt(Unbuilt::Unplaced) => failed(UNPLACED),
        }
    }
}

/// Where the selection in a Go file that `asked` names leads, after
/// the package of the file is checked.
fn in_go<W: Write + Send>(server: &mut Server<W>, asked: Asked<'_>) -> Found {
    let Asked { selection, uri, .. } = asked;
    let held: Held = match checking::package_of(server, asked.view, uri)? {
        Ok(held) => held,
        Err(error) => return failed(error),
    };
    let server = &*server;
    let Some((view, info)) = server.views.get(asked.view).zip(held.info()) else {
        return failed(checking::UNCHECKED);
    };
    let target = |file: &File<'_>| {
        let target = definition::of(file, info, view.typed.store(), selection);
        (!file.stuck()).then_some(target)
    };
    let target = match lookup::parse_go(server, uri, target) {
        Read::Go(Some(Ok(target))) => target,
        Read::Go(Some(Err(error))) => return failed(error.to_string()),
        Read::Go(None) => return failed(STUCK),
        Read::Other(_) => return Ok(Vec::new()),
        Read::Unread(error) => return failed(error),
    };
    let seek = Seek {
        server,
        view,
        package: held.package(),
        uri,
    };
    seek.places(target)
}

/// The places that the selection `params` name in their file leads
/// to, as JSON: the declaration of the object there, the files of an
/// imported package, the package clause, the results of the function
/// around a `return`, or where a `goto`, `break` or `continue` goes.
/// Without any the answer is `null`.
///
/// # Errors
///
/// gopls's for a session without a view for the file, a file of
/// another kind or without a package, a position outside the file
/// and a target that cannot be found, and where definitions are not
/// built: in assembly and template files, on directives and doc
/// links, and in a package whose types are not checked here.
pub fn locations<W: Write + Send>(server: &mut Server<W>, params: Option<Value<'_, '_>>) -> Reply {
    let asked = lookup::place(server, params)?;
    match asked.kind {
        Some(Kind::Go) => in_go(server, asked).map(|found| written(&found)),
        Some(Kind::Asm) => failed(ASSEMBLY),
        Some(Kind::Tmpl) => failed(TEMPLATE),
        kind => {
            let name = Kind::name(kind);
            failed(format!("can't find definitions for file type {name}"))
        }
    }
}

/// `found` as the JSON of gopls's `[]protocol.Location`, which is
/// `null` without any.
fn written(found: &[Location]) -> String {
    let mut out = String::new();
    for (at, one) in found.iter().enumerate() {
        out.push_str(if at == 0 { "[{\"uri\":" } else { ",{\"uri\":" });
        json::write_str(&mut out, &one.uri);
        out.push_str(",\"range\":");
        write_range(&mut out, one.range);
        out.push('}');
    }
    if !found.is_empty() {
        out.push(']');
    }
    out
}
