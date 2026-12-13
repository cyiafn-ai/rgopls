//! The references to a package by its name: gopls's
//! `packageReferences` (`internal/golang/references.go`).

use std::io::Write;
use std::sync::Arc;

use jsonrpc::ResponseError;

use super::diagnose;
use super::location::{self, Location, failed};
use super::lookup;
use super::orphans;
use super::packages::Packages;
use super::references::{Found, Reference, unchecked};
use super::server::Server;
use crate::golang::header;
use crate::metadata::{Package, Uri};

/// The package asked about, if any, and the one whose files declare
/// its name.
type About = (Option<Arc<Package>>, Arc<Package>);

/// The package that a question about the package of the file `uri`
/// is about, if any, and the package whose files declare its name:
/// the first and the last of the packages of the file. For a test
/// file of a package made for a test the first is the package under
/// test, and for the test outside a package there is none.
fn asked_about(packages: &Packages, uri: &str) -> Result<About, ResponseError<'static>> {
    let mut uri = uri;
    loop {
        let variants = packages.variants(uri);
        let (Some(&first), Some(&last)) = (variants.first(), variants.last()) else {
            return failed(format!("found no package containing {uri}"));
        };
        if first.for_test.as_str().is_empty() || !uri.ends_with("_test.go") {
            return Ok((Some(Arc::clone(first)), Arc::clone(last)));
        }
        // The package under test is the one of a file of this one
        // that is no test file.
        let mut files = first.compiled_go_files.iter().map(Uri::as_str);
        match files.find(|file| !file.ends_with("_test.go")) {
            Some(file) => uri = file,
            None => return Ok((None, Arc::clone(last))),
        }
    }
}

/// The references to the package of the file `uri` in the view at
/// `place`: gopls's `packageReferences`. The imports of the package
/// in the files of the user's own packages that import it, and the
/// name in the package clause of each file of the package with its
/// test files. For a test file of a package the imports are those of
/// the package under test, and for the test outside a package there
/// are none.
pub fn of_package<W: Write + Send>(server: &mut Server<W>, place: usize, uri: &str) -> Found {
    orphans::seek(server, place, uri);
    let packages = &server.views.get(place).ok_or_else(unchecked)?.packages;
    let (narrowest, widest) = asked_about(packages, uri)?;
    if narrowest.is_some() {
        // gopls asks for the packages that a change made stale
        // before it looks for those that import one.
        diagnose::await_loaded(server, place);
    }
    let server = &*server;
    let packages = &server.views.get(place).ok_or_else(unchecked)?.packages;
    let mut found = Vec::new();
    let importers = narrowest.iter().flat_map(|narrowest| {
        let importers = packages.graph.imported_by(narrowest.id.as_str());
        let own = importers.filter(|importer| packages.works_on(&importer.id));
        own.map(move |importer| (importer, &narrowest.id))
    });
    for (importer, imported) in importers {
        let leads = |path: &str| {
            let mut listed = importer.deps_by_imp_path.iter();
            let import = listed.find(|import| import.path.as_str() == path);
            import.and_then(|import| import.to.as_ref()) == Some(imported)
        };
        for file in &importer.compiled_go_files {
            let imports = lookup::with_text(server, file.as_str(), |text, lines| {
                let mapper = location::mapper(text, lines);
                let (_, imports) = header::imports(text);
                let spans = imports.iter().filter(|import| leads(&import.path));
                let part = |(start, end)| Location::of(file.as_str(), &mapper, start, end);
                spans
                    .map(|import| part(import.span))
                    .collect::<Result<Vec<_>, _>>()
            });
            let uses = imports.or_else(failed)??.into_iter();
            found.extend(uses.map(|location| Reference {
                declaration: false,
                location,
            }));
        }
    }
    for file in &widest.compiled_go_files {
        let name = lookup::with_text(server, file.as_str(), |text, lines| {
            let (start, end) = header::header(text)?.name;
            Some(Location::of(
                file.as_str(),
                &location::mapper(text, lines),
                start,
                end,
            ))
        });
        if let Some(location) = name.or_else(failed)?.transpose()? {
            found.push(Reference {
                declaration: true,
                location,
            });
        }
    }
    Ok(found)
}
