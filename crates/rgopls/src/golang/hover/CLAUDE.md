# crates/rgopls/src/golang/hover

What an editor shows for a selection in a Go file: gopls's
`internal/golang/hover.go`, as far as it is built. The parent
`CLAUDE.md` has the proof and the break account, `../../serve/CLAUDE.md`
the rules as the request sees them.

- `mod.rs` is `of`: the order gopls looks at a selection in (package
  name, directives and doc links, imports, then the innermost node),
  the hover of a `return`, the literals that say what they are, and
  `Unbuilt`, what gopls shows that is not built.
- `expr.rs` is the hover of an expression that is no name and no
  constant: its kind in the words of x/tools' `NodeDescription`, and
  its type as the file would write it, with the names its imports
  give.
- `told.rs` is `Told`, gopls's `hoverResult`, and `Told::text`,
  gopls's `formatHover`: the text for each `hoverKind`, with the
  documentation as Markdown where the editor reads it.

`Told` has the four texts gopls fills so far. An expression has no
signature, so `SingleLine` and `NoDocumentation` show an empty text
for it with its range, as in gopls. What goes between a signature
and documentation is written and has no caller yet: the hover of a
name is the first with both.
