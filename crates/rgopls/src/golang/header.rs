//! The header of a Go file: what gopls reads of a file in its header
//! mode, the package clause and the imports, for answers that need
//! no more of a file than that.

use gosyntax::ast::{ImportSpec, Node, Tree};
use gosyntax::literal::unquote_bytes;
use gosyntax::parser::{Mode, Parsed, parse_file};
use protocol::{Mapper, Range};

/// The package clause and the imports of a Go file, by their offsets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Header {
    /// Whether a comment documents the package.
    pub documented: bool,
    /// Where the `package` keyword is.
    pub package: usize,
    /// Where the name of the package starts and ends.
    pub name: (usize, usize),
    /// Where the last import declaration ends, or the name without
    /// one: the end of Go's `File` when the parser stops there.
    pub end: usize,
}

/// One import of a Go file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Import {
    /// Where the import starts, at its name if it has one, and where
    /// its path ends: Go's `ImportSpec.Pos` and `End`.
    pub span: (usize, usize),
    /// Where its path starts and ends, quotes included.
    pub path_span: (usize, usize),
    /// Whether it has a name of its own.
    pub named: bool,
    /// The path, which is empty where it is no string Go can read:
    /// gopls's `UnquoteImportPath`.
    pub path: String,
}

/// The Go file `src` as gopls parses it in its header mode. gopls
/// mends nothing a header can hold, so the text is read as it is.
fn parsed(src: &[u8]) -> Parsed {
    let mode = Mode::IMPORTS_ONLY | Mode::PARSE_COMMENTS | Mode::ALL_ERRORS;
    parse_file(src, mode)
}

/// The header of the tree `tree`, or nothing for a file whose
/// package clause the parser gives up on.
fn of(tree: &Tree) -> Option<Header> {
    let file = tree.file();
    let name = tree.get(file.name?);
    let last = tree.list(file.decls).last();
    let end = last.map_or_else(|| name.end(), |&decl| tree.end(Node::Decl(decl)));
    Some(Header {
        documented: file.doc.is_some(),
        package: file.package_pos.offset(),
        name: (name.pos.offset(), name.end().offset()),
        end: end.offset(),
    })
}

/// The header of the Go file `src`, or nothing for a file whose
/// package clause the parser gives up on.
#[must_use]
pub fn header(src: &[u8]) -> Option<Header> {
    of(&parsed(src).tree)
}

/// The header of the Go file `src` with its imports in the order of
/// the text: Go's `File.Imports`. A file whose package clause the
/// parser gives up on has neither: the parser stops there.
#[must_use]
pub fn imports(src: &[u8]) -> (Option<Header>, Vec<Import>) {
    let parsed = parsed(src);
    let tree = &parsed.tree;
    let import = |spec: &ImportSpec| {
        let start = spec
            .name
            .map_or_else(|| tree.get(spec.path).pos, |name| tree.get(name).pos);
        let path = tree.get(spec.path);
        let value = path.value(src);
        let written = unquote_bytes(&value).unwrap_or_default();
        Import {
            span: (start.offset(), path.end.offset()),
            path_span: (path.pos.offset(), path.end.offset()),
            named: spec.name.is_some(),
            path: String::from_utf8_lossy(&written).into_owned(),
        }
    };
    let imports = tree.all::<ImportSpec>().iter().map(import).collect();
    (of(tree), imports)
}

/// Whether the selection `selection` of the Go file `src`, whose
/// places `mapper` names, is in the name of its package clause, ends
/// included: gopls's `parsePackageNameDecl`.
///
/// A file whose package clause the parser gives up on has Go's empty
/// name at no position, which holds what gopls makes of a selection
/// that is not in the file: no position either. So such a file names
/// its package exactly where the selection is outside it.
#[must_use]
pub fn names_package(src: &[u8], mapper: &Mapper<'_>, selection: Range) -> bool {
    let selected = mapper.range_offsets(selection).ok();
    match (header(src), selected) {
        (Some(header), Some((start, end))) => header.name.0 <= start && end <= header.name.1,
        (None, None) => true,
        (Some(_), None) | (None, Some(_)) => false,
    }
}

#[cfg(test)]
mod tests {
    //! What no recorded session shows of the header of a Go file.

    use protocol::{Mapper, Position, Range};

    use super::{Header, Import, header, imports, names_package};

    #[test]
    fn a_header_ends_with_the_name_or_the_last_leading_import() {
        let bare = Header {
            documented: false,
            package: 0,
            name: (8, 9),
            end: 9,
        };
        assert_eq!(header(b"package p\n\nfunc F() {\n"), Some(bare));
        // A comment above the clause documents the package, one after a
        // blank line does not.
        let documented = Header {
            documented: true,
            package: 8,
            name: (16, 17),
            end: 17,
        };
        assert_eq!(header(b"// Doc.\npackage p\n"), Some(documented));
        let apart = header(b"// Not.\n\npackage p\n").unwrap();
        assert!(!apart.documented);
        // The end is that of the last import declaration before any
        // other: its parenthesis, or its last path.
        let listed =
            header(b"package p\n\nimport (\n\t\"a\"\n)\n\nvar X int\n\nimport \"b\"\n").unwrap();
        assert_eq!((listed.package, listed.name, listed.end), (0, (8, 9), 26));
        let single = header(b"package p; import \"a\"; import b \"c\"\nfunc F( {").unwrap();
        assert_eq!(single.end, 35);
    }

    #[test]
    fn a_file_without_a_package_clause_has_no_header() {
        for text in [
            "",
            "func F() {}\n",
            "package\n",
            "package 1\n",
            "package p q\n",
        ] {
            assert_eq!(header(text.as_bytes()), None, "{text:?}");
        }
    }

    #[test]
    fn the_imports_are_those_of_the_text_in_its_order() {
        let text = "package p\n\nimport (\n\t\"a\"\n\tb \"c/d\"\n\t_ `e`\n)\n\nimport . \"f\"\n";
        let (header, found) = imports(text.as_bytes());
        assert_eq!(header.map(|header| header.end), Some(56));
        let import = |start, from, end, path: &str| Import {
            span: (start, end),
            path_span: (from, end),
            named: start != from,
            path: path.to_owned(),
        };
        // An import starts at its name, if it has one.
        let wanted = [
            import(21, 21, 24, "a"),
            import(26, 28, 33, "c/d"),
            import(35, 37, 40, "e"),
            import(51, 53, 56, "f"),
        ];
        assert_eq!(found, wanted);
        // A path that is no string of Go is empty, and a file
        // without a package clause has no imports.
        let (_, odd) = imports(b"package p\n\nimport \"a\\q\"\nimport 'b'\n");
        let paths: Vec<&str> = odd.iter().map(|import| import.path.as_str()).collect();
        assert_eq!(paths, ["", ""]);
        assert_eq!(imports(b"import \"a\"\n"), (None, Vec::new()));
    }

    #[test]
    fn a_selection_names_the_package_within_the_name_ends_included() {
        let text = b"package main; import \"a\"\n";
        let mapper = Mapper::new(text);
        let at = |line, start: u32, end: u32| Range {
            start: Position {
                line,
                character: start,
            },
            end: Position {
                line,
                character: end,
            },
        };
        for (start, end, named) in [
            (8, 8, true),
            (8, 12, true),
            (12, 12, true),
            (10, 11, true),
            (7, 8, false),
            (7, 7, false),
            (0, 0, false),
            (8, 13, false),
        ] {
            assert_eq!(
                names_package(text, &mapper, at(0, start, end)),
                named,
                "{start} {end}"
            );
        }
        assert!(!names_package(text, &mapper, at(0, 21, 21)));
        // A selection outside the file is in no name.
        assert!(!names_package(text, &mapper, at(9, 0, 0)));
        // A file without a name holds exactly such a selection.
        let broken = b"package\n";
        let mapper = Mapper::new(broken);
        assert!(names_package(broken, &mapper, at(9, 0, 0)));
        assert!(!names_package(broken, &mapper, at(0, 0, 0)));
        assert!(!names_package(broken, &mapper, at(0, 7, 7)));
    }
}
