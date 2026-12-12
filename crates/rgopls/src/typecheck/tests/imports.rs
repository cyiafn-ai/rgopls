//! Tests of the words gopls has for an import that stands for no
//! package, and of the imports it refuses.

use super::{World, package};
use crate::metadata::{Graph, Id, Import, ImportPath, Package};
use crate::typecheck::{Request, Typed};
use crate::views::ViewType;

/// What is said of the package `id` of `graph` in a view of the kind
/// `kind`.
fn said(kind: ViewType, graph: &Graph, world: &World, id: &str) -> Vec<String> {
    let request = Request {
        graph,
        kind,
        release: 27,
        related: false,
    };
    let found = Typed::default().diagnose(request, world, &[&Id::from(id)]);
    let findings = found.into_iter().next().flatten().unwrap();
    findings
        .iter()
        .map(|finding| finding.message.clone())
        .collect()
}

/// An import that the `go` command found no package for is worded
/// as gopls words it for the kind of view.
#[test]
fn an_import_without_a_package_is_worded_as_gopls_words_it() {
    let module = "no required module provides package \"x/y\"";
    let unnamed = "current file is not included in a workspace module";
    let cases = [
        (ViewType::GoMod, "m/p", module),
        (ViewType::GoWork, "m/p", module),
        (ViewType::GoMod, "command-line-arguments", unnamed),
        (
            ViewType::AdHoc,
            "m/p",
            "cannot find package \"x/y\" in GOROOT",
        ),
        (
            ViewType::Gopath,
            "m/p",
            "cannot find package \"x/y\" in GOROOT or GOPATH",
        ),
        (
            ViewType::GoPackagesDriver,
            "m/p",
            "go/packages driver could not load \"x/y\"",
        ),
    ];
    for (kind, id, why) in cases {
        let mut world = World::default();
        world.write("file:///p.go", "package p\n\nimport _ \"x/y\"\n");
        let mut lacking = Package::plain(id, "", &["file:///p.go"]);
        lacking.name = "p".into();
        lacking.deps_by_imp_path = vec![Import {
            path: ImportPath::from("x/y"),
            to: None,
        }];
        let graph = Graph::default().with(vec![lacking]);
        let want = format!("could not import x/y ({why})");
        assert_eq!(said(kind, &graph, &world, id), [want], "{kind:?} {id}");
    }
}

/// An import of a package that is internal to another tree is
/// refused, and one the `go` command said nothing of is called
/// missing metadata.
#[test]
fn an_import_of_a_package_internal_to_another_tree_is_refused() {
    let mut world = World::default();
    world.write("file:///p.go", "package p\n\nimport _ \"far/internal/x\"\n");
    world.write("file:///x.go", "package x\n");
    world.write("file:///q.go", "package q\n\nimport _ \"x/y\"\n");
    let deep = "far/internal/x/internal/x";
    world.write(
        "file:///deep.go",
        &format!("package deep\n\nimport _ \"{deep}\"\n"),
    );
    let named = "command-line-arguments";
    let graph = Graph::default().with(vec![
        package("far/internal/x", "file:///x.go", &[]),
        package(deep, "file:///x.go", &[]),
        package("m/p", "file:///p.go", &["far/internal/x"]),
        package("far/p", "file:///p.go", &["far/internal/x"]),
        package("far/deep", "file:///deep.go", &[deep]),
        Package {
            name: "p".into(),
            ..package(named, "file:///p.go", &["far/internal/x"])
        },
        package("m/q", "file:///q.go", &[]),
    ]);
    let refused = |path: &str| {
        format!("could not import {path} (invalid use of internal package \"{path}\")")
    };
    let said = |kind, id| said(kind, &graph, &world, id);
    assert_eq!(said(ViewType::GoMod, "m/p"), [refused("far/internal/x")]);
    assert_eq!(said(ViewType::GoPackagesDriver, "m/p"), [""; 0]);
    assert_eq!(said(ViewType::GoMod, "far/p"), [""; 0]);
    // The tree is what stands before the last `/internal/`.
    assert_eq!(said(ViewType::GoMod, "far/deep"), [refused(deep)]);
    // A package made of files named on the command line may import
    // any.
    assert_eq!(said(ViewType::GoMod, named), [""; 0]);
    let unlisted = "could not import x/y (missing metadata for import of \"x/y\")";
    assert_eq!(said(ViewType::GoMod, "m/q"), [unlisted]);
}
