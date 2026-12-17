# crates/rgopls/src/golang/hover

What an editor shows for a selection in a Go file: gopls's
`internal/golang/hover.go`, as far as it is built. The parent
`CLAUDE.md` has the proof and the break account, `../../serve/CLAUDE.md`
the rules as the request sees them.

- `mod.rs` is `of`: the order gopls looks at a selection in (package
  name, directives and doc links, imports, then the innermost node),
  the hover of a `return`, the literals that say what they are, and
  `Unbuilt`, what gopls shows that is not built.
- `builtin.rs` is the hover of a built-in, gopls's `hoverBuiltin`:
  the declaration of its name in the file that stands for
  `builtin.go` or `unsafe.go`, printed without its doc comment with
  the made-up types written as common ones, that doc comment, and a
  link to `builtin`; the method of `error` as Go's `Object.String`
  alone. `in_file` is a name of the file of the built-ins itself,
  which gopls looks up in the universe by its text.
- `decl.rs` is the doc comment of a declaration: gopls's
  `findDeclInfo` and `chooseDocComment`, the comment of the
  specification, of its declaration, or the one ending on the line
  above an assignment.
- `field.rs` is what the hover of a field adds: the embedded
  fields a selection goes through (x/tools'
  `ImplicitFieldSelections`), the type its link names, its tag, and
  the fields of the struct around its declaration.
- `expr.rs` is the hover of an expression that is no name and no
  constant: its kind in the words of x/tools' `NodeDescription`
  (`enclosing::description`), and
  its type as the file would write it, with the names its imports
  give.
- `name.rs` is the hover of a name with an object: a variable, a
  field, a function or method, a constant, a label or a type (its signature,
  which at a use of a generic function is that of the instance the
  checker records there with the generic one in a comment,
  doc comment, synopsis and pkg.go.dev link, with the receiver gopls
  finds in the declaring type, the receiver of a method or the
  enclosing selector) and the variable of a type-switch case. `Sources` is what it asks of the server: the
  file that declares an object, whether it is a test variant, its
  module, whether `GOPRIVATE` matches a path, the file of a
  built-in, and the packages of the hovered file and of its imports.
- `signature.rs` is gopls's `objectString`: a function with the name
  of its receiver and a space after it, a constant with its value and,
  where it differs, the expression that declares it, printed with the
  lines of its file, and a duration of package `time` as a duration.
- `size.rs` is the size, waste, size class and offset gopls shows
  at the declaration of a field or a type (`computeSizeOffsetInfo`, `sizeClass`, with
  Go 1.27's size classes), and x/tools' `typeparams.Free`, without
  the terms of an interface: no type that has a size holds one.
- `typename.rs` is what the hover of a type adds: its declaration
  printed as `format.Node` prints the spec without its comments
  (gopls's `typeDeclContent`) with the size spliced into its first
  line, the promoted fields as gopls's `promotedFields` finds them in
  a table of Go's tab writer, the methods of x/tools'
  `IntuitiveMethodSet` that the package sees, and the declaration
  of the defined type an alias names (`findRhsTypeDecl`).
- `package.rs` is the hover of a package, gopls's
  `hoverPackageName` and `hoverPackageRef`: `package name` and the
  doc comment of the first file of the package that has one, with
  the path, module and Go version of the hovered file below it for
  the package clause, the range of the path for an import, and a
  link to the imported package for a name that stands for one.
- `typecase.rs` is the hover of a `case` or `default` of a type
  switch, gopls's `hoverTypeCase`: the defined types of the package of
  the switched interface (or pointers to them) and nil that reach the
  clause and no clause before it, as gopls lists them without
  packages; a pointer is told apart without a pointer type in the
  store (`gotypes::pointer_implements`).
- `constant.rs` is the hover of an expression that is no name and has
  a value, gopls's `hoverConstantExpr`: Go's short text of the value,
  or for a literal the character it stands for, its decimal value
  when written to another base, or the escape sequence of a string at
  the selection, with the code point and the name of the character
  (`gounicode::name`).
- `told.rs` is `Told`, gopls's `hoverResult`, and `Told::text`,
  gopls's `formatHover`: the text for each `hoverKind`, with the
  documentation as Markdown where the editor reads it.

`Told` has the texts gopls fills for expressions and names. An
expression has no signature, so `SingleLine` and `NoDocumentation`
show an empty text for it with its range, as in gopls. A variable has
a signature, documentation and a link: `Told::text` writes the
sections of `formatHover` with a rule between them in Markdown.

A type also has its declaration, promoted fields and methods, which
`Told::text` shows in place of the signature and after the doc
comment; the JSON of `Structured` leaves them out, as gopls's
unexported fields are.

A package has no one line: gopls leaves `SingleLine` empty for it.
gopls finds the package of a name by its package path among the
imports by path, which differ only for a vendored package.

A case of a type switch that has no type, an invalid one or a type
parameter is refused (`Unbuilt::TypeCase`): gopls fails on the first
two and asks a type parameter for its terms, which is not built.

Refused by name in `name.rs` and `package.rs`: doc comments that may hold a doc link (gopls appends link
definitions), and exported package-level names, fields and methods of
the standard library (gopls adds the "Added in" footer). gopls knows the standard library
by a list of its package paths; rgopls takes a package outside every
module whose path has no dot for one, so it also refuses such a
package of GOPATH mode, where gopls answers.
