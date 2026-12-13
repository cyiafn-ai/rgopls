# crates/rgopls/src/golang/hover

What an editor shows for a selection in a Go file: gopls's
`internal/golang/hover.go`, as far as it is built. The parent
`CLAUDE.md` has the proof and the break account, `../../serve/CLAUDE.md`
the rules as the request sees them.

- `mod.rs` is `of`: the order gopls looks at a selection in (package
  name, directives and doc links, imports, then the innermost node),
  the hover of a `return`, the literals that say what they are, and
  `Unbuilt`, what gopls shows that is not built.
- `decl.rs` is the doc comment of a declaration: gopls's
  `findDeclInfo` and `chooseDocComment`, the comment of the
  specification, of its declaration, or the one ending on the line
  above an assignment.
- `expr.rs` is the hover of an expression that is no name and no
  constant: its kind in the words of x/tools' `NodeDescription`, and
  its type as the file would write it, with the names its imports
  give.
- `name.rs` is the hover of a name with an object: a variable (its
  `ObjectString`, doc comment, synopsis and pkg.go.dev link, with the
  receiver gopls finds in the enclosing selector) and the variable of
  a type-switch case. `Sources` is what it asks of the server: the
  file that declares an object, whether it is a test variant, its
  module, and whether `GOPRIVATE` matches a path.
- `told.rs` is `Told`, gopls's `hoverResult`, and `Told::text`,
  gopls's `formatHover`: the text for each `hoverKind`, with the
  documentation as Markdown where the editor reads it.

`Told` has the texts gopls fills for expressions and variables. An
expression has no signature, so `SingleLine` and `NoDocumentation`
show an empty text for it with its range, as in gopls. A variable has
a signature, documentation and a link: `Told::text` writes the
sections of `formatHover` with a rule between them in Markdown.

Refused by name in `name.rs`: names that are not variables, fields,
a receiver reached through embedded fields (gopls's
`searchForEnclosing` walks the path), doc comments that may hold a
doc link (gopls appends link definitions), and exported package-level
names of the standard library (gopls adds the "Added in" footer).
