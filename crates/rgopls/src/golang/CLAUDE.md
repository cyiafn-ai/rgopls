# crates/rgopls/src/golang

What gopls answers about the text of one Go file: its package
`internal/golang`, a question at a time. Nothing here knows a session
or a view: `../serve` finds the file of a request and what the editor
can do, and asks here. An answer that needs types is handed what
`gocheck` found in the file and the store of its types.

- `mod.rs` names the parts.
- `file.rs` is `File`, a Go file as an answer reads it, gopls's
  `parsego.File`: the text as given, the text gopls ends with, the
  tree after its repair,
  the errors of the first parse, and the places of the text as an
  editor names them. `File::parsed` is the tree with the scanner's
  tables, as the type checker reads a file, and `File::displaced`
  says that a line directive puts the first syntax error into a file
  of another name. A `File` owns its text and borrows nothing, so
  the server keeps one behind an `Arc` for the check and for every
  answer about the same text (`serve::session`).
- `mend/` is gopls's repair of a file with syntax errors, which
  `File` always runs.
- `folding.rs` is `ranges`, the folding ranges of a file: gopls's
  `golang.FoldingRange`.
- `enclosing.rs` is `path`, the nodes that enclose a part of a file,
  innermost first: `astutil.PathEnclosingInterval` of x/tools, which
  many answers of gopls start from, and `description`, x/tools'
  `NodeDescription` of an expression.
- `selection.rs` is `ranges`, the selection ranges at one position:
  the ranges of the nodes of `path` there, as gopls's
  `server.SelectionRange` makes them.
- `symbols/` is the document symbols of a file: gopls's
  `golang.DocumentSymbols`.
- `inlay/` is the inlay hints of a file: gopls's `golang.InlayHint`.
- `wsymbol/` is the workspace symbols of a file and how a query
  ranks them: gopls's `cache/symbols` and `golang.WorkspaceSymbols`.
- `find.rs` is `innermost`, the nodes from the file down to the
  innermost one that holds a part of the text: `Cursor.FindByPos` of
  x/tools, and `select`, x/tools' `astutil.Select`, which gopls's newer answers start from. It differs from
  `enclosing::path` in that tokens are no children and comments are.
  `inspect` there is Go's `ast.Inspect`, and `function` the type and
  body of a node that is a function.
- `objects.rs` is `at`, the objects at the innermost node of
  such a path with the node that names them, gopls's `objectsAt`,
  `object_of`, Go's `Info.ObjectOf`, `type_of`, Go's `Info.TypeOf`,
  `switched`, the parts of `switch v := x.(type)`, `shift`, where
  the positions of a file stand in the store's row, and the pointer
  steps of x/tools: `unpointer` (`Unpointer`, through aliases only)
  and `deref` (`Deref`, through the underlying type).
- `implementers.rs` is `implementers`, the defined types of a package
  that implement an interface by value or by pointer, which the hover
  of a type-switch case and fill switch list, and `by_name`, the
  objects of a package scope in the order of their names.
- `header.rs` is what gopls reads of a file in its header mode:
  `header`, the package clause, `imports`, the imports with it, and
  `names_package`, whether a selection is in the name of the package
  clause (gopls's `parsePackageNameDecl`).
- `definition/` is where a selection leads: gopls's
  `golang.Definition` as far as the file and its types say, and what
  it reads of the texts of other files.
- `typedef.rs` is `of`, what the type of a selection names: gopls's
  `golang.TypeDefinition` as far as the file and its types say, and
  `type_names`, gopls's `typeToObjects`, which hovers share.
- `implementation/` is the implementations of what a selection
  names: gopls's `golang.Implementation` and its index of method sets,
  as far as one file and the store say.
- `hover/` is what an editor shows for a selection: gopls's
  `golang.Hover` as far as it is built, which is the order gopls
  looks at a selection in, the hover of a `return`, of an
  expression that is no name and no constant and of a variable, a
  field, a function, a constant, a label, a type, a built-in, a
  package, a case of a type switch or a constant expression, the
  selections without
  one, and `Told::text`, gopls's `formatHover`. Everything else
  gopls shows is an `Unbuilt`.
- `objectpath/` is the name of an object within its package, by
  which gopls finds its uses in other packages: `objectpath.For` of
  x/tools.
- `references/` is the references to what a selection names:
  gopls's `golang.References` as far as one file and its types say.
- `rename/` is renaming: gopls's `golang.PrepareRename` and
  `golang.Rename` as far as one checked package says.
- `codeaction/` is the code actions of a part of a file: which of
  gopls's producers apply and what they offer.
- `fmtstr.rs` is `parse`, the directives of a format string with the
  arguments they format: `internal/fmtstr` of x/tools, as far as the
  highlights and semantic tokens need it; `formatted`, gopls's
  `formatStringAndIndex`; and `place`, Go's
  `astutil.PosInStringLiteral`.
- `semtok/` is the semantic tokens of a file: gopls's
  `golang.SemanticTokens` after it has the package.
- `highlight/` is the highlights for a selection: gopls's
  `golang.Highlight` after it has the package.
- `completion/` is what an editor may insert at a place: gopls's
  `internal/golang/completion`, as far as it is built.
- `goimports/` is the import edits of goimports that gopls asks for:
  the part of a file before its declarations (`importPrefix`), what
  `ApplyFixes` makes of it with one import added, as edits; and the
  helpers the code action of imports shares with it.
- `assign.rs` is what Go lets a value of one type stand for: implicit
  conversions, `convertible`, `assignable` and `implements` as
  gopls's helpers ask them, shared by completion and the
  `satisfy` pass of renaming.
- `stdlib/` is the Go release that brought each symbol of the
  standard library, x/tools' `internal/stdlib` manifest, and
  `too_new`, the symbols a module's Go version does not have yet.
- `tests.rs` compares `folding::ranges` with gopls on the records of
  `folding.tsv`, and with `RGOPLS_FOLDING=FILE` on those that
  `record.sh folding` wrote; `path` with Go on `enclosing.tsv` and
  `RGOPLS_ENCLOSING=FILE` (`record.sh enclosing`); and
  `selection::ranges` with gopls on `selection.tsv` and
  `RGOPLS_SELECTION=FILE` (`record.sh selection`). It has the unit
  test of `File`.
- `folding.tsv` is 86 Go files written by hand and 300 short files of
  gopls's source after random edits, each with what gopls folds in
  it. `record.sh seeds` writes it. A record is the text and two lines:
  the ranges for an editor that folds any text, and those for one
  that folds whole lines only. A range is
  `startLine:startCharacter-endLine:endCharacter`, with `c` after it
  for a comment and `i` for imports.

- `enclosing.tsv` is the same files, syntax errors or not, each with
  ten parts to ask about and the path Go finds for each, and two
  short broken files with every part of them. A record is the parts,
  each `start:end` as Go positions of a file of base 1, then the
  text; the answer is a line for each part: `exact` or `inexact`,
  then each node of the path as its Go type and its `Pos` and `End`.
- `highlight.tsv` is nine Go files written by hand that are asked
  about at every byte, the files of `folding.tsv` by hand and those
  of `enclosing.tsv`, 30 files of calls with made-up format strings
  asked at every byte, and 200 short files of gopls's source after
  random edits, each a package of its own that can import nothing. A
  record is the selections, each
  `startLine:startCharacter-endLine:endCharacter`, then the text; the
  answer is a line for each selection: the highlights in the order of
  the text, each a range, `=` and `Text`, `Read` or `Write`, or
  `error` and gopls's words. `highlight/tests.rs` reads it.
- `selection.tsv` is the same files, syntax errors or not, each with
  seven positions and gopls's answer for each: the ranges from the
  innermost out, or `error` and gopls's words. `error unplaced` is
  gopls's error for a node of the repaired tree that has no place in
  the file, whose words hold a number that changes between runs.

## What gopls does, and this copies

- A file with a syntax error has no folding ranges. gopls repairs
  such a file for other answers and still gives none here. Selection
  ranges are those of the repaired tree.
- A range is the text between two brackets, from after the opening
  one up to the closing one: a block, the arguments of a call, the
  elements of a composite literal, a field list (parameters, results,
  type parameters, the fields of a struct, the methods of an
  interface) and a declaration in parentheses, whose kind is
  `imports` for imports. A clause of a `switch` or a `select` folds
  from after its colon to its end. A raw string folds whole, quotes
  and all. Brackets with nothing between them fold nothing.
- For an editor that folds whole lines only (`lineFoldingOnly`) the
  range between brackets ends where the line before the closing
  bracket ends, and a range on one line is left out. gopls still
  answers with characters.
- A group of comments on more than one line folds from the end of the
  first line of its first comment to the end of the group, with the
  kind `comment`.
- The ranges are sorted by where they start, with Go's sort, which is
  not stable. Two ranges start at one place where a raw string
  follows an opening bracket, a colon of a clause or the parenthesis
  of an import declaration. gopls's list has the comments first and
  then the nodes in the order of Go's `ast.Inspect`, and the answer
  has two such ranges in the order Go's sort leaves them in.
- gopls counts lines in the text alone (`PositionFor(pos, false)`):
  a `//line` comment changes nothing.
- Go takes the carriage returns out of the text of a comment, and
  `Comment.End` is the start plus the length of that text. gopls
  measures the first line of a comment in that text too. So a
  comment with carriage returns folds from and to places that are
  too early by as many bytes. An end of a line that has a carriage
  return before its line feed is named before the carriage return.

- `PathEnclosingInterval` treats tokens as children of their nodes
  that never end a path: a part on a keyword or a bracket ends the
  path at the node of the token, exactly. A part between two
  children ends it inexactly at the node. The `]` of an array type is
  placed after its element type, as Go places it. `ILLEGAL`, the
  token of a `range` without a key, is a token seven bytes long at no
  position. A function declaration lists its own children, without
  its comment, and puts its type in the path in front of a field list
  other than the receiver.
- The children are sorted by where they start with Go's sort, which
  only matters for nodes without places in a broken tree.
- A selection range is a node's `Pos` to its `End`, so a position in
  blanks next to a node is in its range only when the node encloses
  it, as Go decides.

- `objects::at`: the `*` of `*T` counts as `T`; the name `v` of
  `switch v := x.(type)`, in the guard or in any clause, is the
  variables of all the clauses that have one, in their order; and
  the path of an import is the package name the import declares.

- `FindByPos` takes the innermost node whose `Pos` and `End` hold
  the part, both ends included, in the order of `ast.Inspect`, and
  the file counts from its first byte to its last. A node after one
  that starts past the part is not looked at. A comment group and a
  comment are nodes there.

## Decisions

- `ranges` walks the tree from the file down and does not read the
  arenas of the tree: the parser leaves nodes there that no node
  holds, such as the call it first read `P(C)` as in
  `type T[P (C)] struct{}`.
- gopls's checks for a missing bracket, for brackets beside each
  other and for brackets on one line are not written out. Each of
  them ends in a range that is empty, or that ends before it starts,
  or in a place that is none, and `Span::placed` gives no range for
  those. Deliberate breaks showed the checks to change no answer.
- The sort is `gosort::sort_by_key`: Go's steps only where two ranges
  start at one place. `path` sorts the children of a node with
  `gosort::sort_by`, Go's steps always, since they are few.
- `path` goes down the tree in a loop where Go recurses: a tree can
  be 100,000 nodes deep.
- `File::parse` makes its own table of line starts for the places.
  The server keeps one for every open file, and `File::with_lines`
  borrows that one, unless the repair added text.
- `tests.rs` asks `enclosing::path` about a tree that was not
  repaired, since the recorder asks Go's parser alone.

## Differences from gopls

None that an answer shows. `mend/CLAUDE.md` names the names that a
repaired tree reads wrong; no answer here reads them.

## Proof

On 2026-12-10 `path` agreed with Go on all 303,990 parts of 30,000
files that `record.sh enclosing` asked about one at a time, after a
fix: a part between two children ended the path exactly where the
node was empty, which only two of those records showed. The two short
files of `enclosing.tsv` show it now. `selection::ranges` agreed with
gopls on all 30,399 files of `record.sh selection`, broken or not,
after the repair was ported.

Highlights: see `highlight/CLAUDE.md`. Definitions: see
`definition/CLAUDE.md`. Object paths: see `objectpath/CLAUDE.md`.
References: see `references/CLAUDE.md`.

Hovers, 2026-12-13: the 27 seed sessions of `hovered.tsv` and 4,999
of 5,000 random sessions of `record.sh hovered` are answered as
gopls answers or refused by name; one is declined for a package that
is not checked. gopls shows something for 13,437 of the random asks:
rgopls shows the same for 5,524, every one a `return`, and refuses
the others. Of 51 deliberate breaks of `hover/mod.rs`, of the request in
`../serve` and of the format it reads there the gate catches 44 and 2 do
not compile. The five that pass change no answer: the check for a
selection outside every node, the printer's mode (with a tab width
of 0 it writes no indentation in any mode), the least length of a
number to another base, the second check for a package that is not
checked, and the carriage returns of a comment in the doc-link check
that definitions share. Keystroke plus hover of a `return` takes
0.21 ms against 1.59 for gopls in a file of 100 functions, 2.50
against 15.34 for 2,000 and 2.03 against 10.28 in a package of 20
files of 100, each change a text the session never had; peak 6, 22
and 20 MB against 127, 185 and 161.

Hovers of expressions, 2026-12-13: with them the same 5,000 random
sessions show 7,946 of gopls's 13,437 hovers, all 2,422 on an
expression that is no name and no constant among them, and the 21
seed sessions of `hoveredexpr.tsv` are answered as gopls answers. Of
57 deliberate breaks of `hover/told.rs`, `hover/expr.rs`, the file
qualifier in `gotypes` and the request, the gate catches 46 and 1
does not compile. The ten that pass change no answer yet: the kinds
of expression that never get this hover (a literal, which has a
value; a function literal, whose type and body cover it; a key with
its value, which has no type; a bad expression; an index list, which
needs type parameters), the line feeds cut off a signature and what
goes between a signature and documentation (no hover has both yet),
the link target (no type holds a doc link), and a file that names
its own package in an import. Keystroke plus hover of an expression
takes 0.22 ms against 1.67 for gopls in a file of 100 functions,
3.45 against 18.84 for 2,000 and 3.10 against 12.21 in a package of
20 files of 100; peak 6, 21 and 20 MB against 129, 268 and 160.

Hovers of variables, 2026-12-13: the same 5,000 random sessions show
10,135 of gopls's 13,437 hovers; of the rest 2,193 are names other
than variables and 370 fields, refused by name. The 17 seed sessions
of `hoveredvar.tsv` are answered as gopls answers. Of 81 deliberate
breaks of `hover/name.rs`, `hover/decl.rs`, `hover/told.rs`, the
type-switch lookup in `objects.rs`, `object_string_as` and the request
the gate catches 56. Ten more were caught after four seed sessions
were added for them (`GOPRIVATE`, a module with a version replaced by
another, gopls's documentation viewer, comments above assignments,
local and unexported receivers); one of those seeds showed that a
defined pointer type is its own receiver for a link. Of the 15 that
pass, 11 are branches of `findDeclInfo` and `chooseDocComment` that
only names other than variables reach (functions, imports, embedded
and struct fields, type specs), and the rest change no answer: the
order of the walk up the path, the anchor of a link that always has
one, the order in which `findFileInDeps` walks dependencies (it
matters only where two of them hold the file), and a package scope
that every checked object has. Keystroke plus hover of a parameter
takes 0.23 ms against 1.63 for gopls in a file of 100 functions,
2.67 against 17.70 for 2,000 and 2.09 against 9.80 in a package of
20 files of 100; peak 6, 21 and 19 MB against 128, 184 and 162.

Hovers of fields, 2026-12-13: the same 5,000 random sessions show
10,507 of gopls's 13,437 hovers, every field among them, and the six
seed sessions of `hoveredfield.tsv` are answered as gopls answers.
The size classes equal what Go 1.27 gives for all 65,537 sizes up to
64 KiB. Of 28 deliberate breaks of `hover/field.rs`, `hover/size.rs`
and the request the gate catches 27, after seeds were added for
fields whose type holds a type parameter, a recursive type, an
offset of ten, a use at the offset of the declaration in another
file and a module whose path has no dot. The one that passes is the
refusal of fields of the standard library, which no recorded session
can check. Keystroke plus hover of a field takes 0.25 ms against 1.97
for gopls in a file of 100 functions, 3.14 against 19.27 for 2,000
and 3.08 against 11.67 in a package of 20 files of 100; peak 6, 22
and 21 MB against 128, 282 and 166.

Hovers of functions, methods, constants and labels, 2026-12-13: the
same 5,000 random sessions show 10,838 of gopls's 13,437 hovers; of
the rest 1,313 are built-ins and 549 types and package names, refused
by name. The four seed sessions of `hoveredfunc.tsv` show all 204 of
gopls's hovers the same. Of 20 deliberate breaks of
`hover/signature.rs` and `hover/name.rs` the gate catches 16, after
seeds were added for a method of an interface literal and a constant
over two lines; two broke code that did nothing and is gone (a second
check that a constant's declaration differs from its value, a package
for labels, which the checker gives them). The two that pass need the
standard library, which no recorded session has: a constant of type
`time.Duration` and the refusal of its methods. Keystroke plus hover
of a function at its declaration takes 0.26 ms against 2.12 for gopls
in a file of 100 functions, 4.33 against 19.78 for 2,000 and 3.45
against 13.46 in a package of 20 files of 100; peak 6, 22 and 20 MB
against 128, 188 and 168.
Uses of generic functions, once the checker recorded their instances
(gocheck, pull request 153): the fifth seed session of
`hoveredfunc.tsv` shows all seven hovers as gopls does; of six breaks
the gate caught four, then a seed at 60 and 61 bytes caught the line
break, and a check that the function has type parameters, which every
recorded instance has, is gone. gopls's analyzer that calls explicit
type arguments needless publishes late and races the hovers, so the
seeds write none it could infer.

Hovers of built-ins, 2026-12-13: the same 5,000 random sessions show
12,118 of gopls's 13,437 hovers, every built-in among them; what is
left is refused by name (549 types and package names, 521 package
clauses, 223 imports, 52 type-switch cases, 40 constant expressions),
and one record differs in diagnostics, as before. The six seed
sessions of `hoveredbuiltin.tsv` are answered as gopls answers. Of 21
deliberate breaks of `hover/builtin.rs`, the lookup of the file and
the request the gate catches all, after two seeds: a group whose
names line up with tabs, which shows the tab width, and the hover of
a name the file does not declare was made to give no error kind, so
no break can change one. The printer's root is equal to Go on 609
seed, 5,129 random and 8,078 standard library records (`gofmt`).
Keystroke plus hover of `len` takes 0.31 ms against 2.24 for gopls in
a file of 100 functions, 3.92 against 22.55 for 2,000 and 4.43
against 15.43 in a package of 20 files of 100, with Go's own
`builtin.go`, every answer equal to gopls's; peak 7, 24 and 22 MB
against 128, 284 and 165.

Hovers of types, 2026-12-13: the same 5,000 random sessions show
12,540 of gopls's 13,437 hovers, every one of the 422 on a type among
them; what is left is refused by name (521 package clauses, 223
imports, 127 package names, 52 type-switch cases, 40 constant
expressions), and record 731 differs in diagnostics, as before. The
five seed sessions of `hoveredtype.tsv` show all 200 of gopls's
hovers the same. The printer's root for a type spec is equal to Go
on 4,750 seed, 4,423 random and 8,078 standard library specs
(`gofmt`). Of 36 deliberate breaks of `hover/typename.rs`,
`hover/size.rs`, `hover/told.rs`, `hover/name.rs` and the method set
of a pointer in `gotypes` the gate catches 33, after seeds for an
alias of a pointer, waste under a half, a field of a wasteful struct
type and a library type with an unexported field and method; one
does not compile. The two that pass change no answer: the tab width
of the printer, which Go ignores when it pads with blanks, and the
check that skips the lookup of a struct's own fields, which the
lookup's depth rules out anyway. Keystroke plus hover of a type at
its declaration takes 0.43 ms against 2.53 for gopls in a file of 100
functions, 5.37 against 27.39 for 2,000 and 4.57 against 16.89 in a
package of 20 files of 100, every answer equal to gopls's; peak 7, 24
and 22 MB against 128, 187 and 172. Eleven more marker tests pass.

Hovers of packages, 2026-12-14: the same 5,000 random sessions show
13,397 of gopls's 13,437 hovers, every package clause, import and
package name among them; what is left is refused by name (52
type-switch cases, 40 constant expressions). The eight seed sessions
of `hoveredpkg.tsv` show all of gopls's hovers and errors the same. Of
23 deliberate breaks of `hover/package.rs`, `hover/told.rs`,
`hover/mod.rs` and the request the gate catches 18, after seeds for
the clause of a package whose path is not its module's, `GOPRIVATE`
and a module with a version replaced by another. The five that pass
need what no seed has (a package without a Go version, a Go version
with a patch number, an imported package built for a test) or change
no answer: the order of the footer and the link, which no hover has
both of, and the order in which two imports that hold one place are
looked at, which no file has. Keystroke plus hover of a package
clause takes 0.32 ms against 1.84 for gopls in a file of 100
functions, 3.83 against 19.18 for 2,000 and 3.44 against 14.74 in a
package of 20 files of 100, every answer equal to gopls's; peak 7, 24
and 21 MB against 128, 181 and 171. Three more marker tests pass.

Hovers of type-switch cases and constant expressions, 2026-12-14:
the same 5,000 random sessions show all 13,437 of gopls's hovers
the same, and record 731 differs in diagnostics, as before. The
random sessions hold no type-switch case that gopls shows something
for, so four seed sessions of `hoveredcase.tsv` ask at 32 places of
27 clauses in four formats and details (156 hovers), and twelve of
`hoveredconst.tsv` ask at every byte of 21 lines of constants (484
hovers): all equal on the first try. The names of characters are
equal to x/text's for all 297,334 characters that have one.
Of 62 deliberate breaks 43 were caught at first; 7 survivors were dead
code and are gone, new seeds and a gotypes test catch 9 more, 2 change
nothing a client sees (`exact_string` against `to_string` for a whole
number, the token of an int literal), 1 did not compile. A hover of a
constant expression takes 0.40 ms against gopls's 2.54 ms with 100
functions and 4.78 against 24.74 ms with 2,000; the character names
decode once, in under 60 ms.

Type definitions, 2026-12-14: the twelve seed sessions of
`typedefed.tsv` ask at every token of the files of `defs` and of a
file with each kind of type, and get every answer gopls gives. In
5,000 random sessions of `record.sh typedefed` 50,847 of 50,909
answers are gopls's; the other 62 fall in 11 sessions where, after
an edit that changes imports, rgopls diagnoses later than gopls and
the replay loses step, which definitions and hovers show at the same
places. Of 22 deliberate breaks of `typedef.rs`, the request and the
hover's use of `type_names` the gate catches 20; a seed now catches a
name of the statement before a type switch's guard, and a branch for
a receiver with two type names, which none has, is gone. Keystroke
plus type definition of a parameter takes 0.30 ms against 1.92 for
gopls in a file of 100 functions, 4.30 against 22.69 for 2,000 and
3.56 against 13.94 in a package of 20 files of 100; peak 7, 24 and
21 MB against 128, 188 and 171.

Implementations, 2026-12-15: the 13 seed sessions of
`implemented.tsv` ask at every token of the files of `defs` and of a
file with each kind of query, and the 12 of `implacross.tsv` at
every token of a file of types and a library of interfaces that each
differ from them in one part; every answer is gopls's but where
gopls cannot place one (the `func` of a method whose signature an
interface's method has), which rgopls refuses by name. In 5,000
random sessions of `record.sh implemented` 63,718 answers are
gopls's and 39 refused so. Three differ: after a Go file that the
`go` command does not list is opened, rgopls's graph keeps only the
library and `unsafe`, so the search of other packages misses one.
1,190 answers in 157 sessions are lost to the replay, which loses
step where the recording, made on a busy machine, saw diagnostics
come at other times. Of 42 deliberate breaks of
`implementation/` and the request the gate catches 33 after the
seeds across two packages; four were checks that changed nothing
and are gone (an index of a value in `used_ident`, a pointer that is
never an interface, generic methods of interfaces, which Go does not
have, and the method of `error`, which has no place anyway), one
did not compile, and four pass: two change nothing (the variadic
mark inverted, a package for exported method ids) and two need
test variants of another package, which no seed has. Keystroke plus
implementations of a type takes 0.48 ms against 2.56 for gopls in a
file of 100 functions, 5.26 against 25.53 for 2,000, 4.56 against
17.70 in a package of 20 files of 100 and 0.53 against 2.88 with 10
packages; peak 7, 23, 21 and 8 MB against 113, 176, 163 and 220.
Thirteen more marker tests pass.

Renamings, 2026-12-15: the seed sessions of `renamed.tsv` ask whether
the editor can rename at every token of the files of `defs` and of a
file with each kind of thing gopls renames in one package, and rename
47 times into conflicts; `renamedto.tsv` and `renamedx.tsv` rename at
every token of that file to a new name and to `x`, and `renamedd.tsv`
at every token of `d.go` and in a second file with what the break
round asked for. Every answer is gopls's but 147 that rgopls refuses
by name (exported names, methods, packages, signatures at `func`).
In 5,000 random sessions of `record.sh renamed` 60,067 answers are
gopls's, 2,569 refused so and none differ; 974 in 145 sessions are
lost to the replay, 138 of them after a refusal where gopls's answer
came with a second message. Of 74 deliberate breaks the gate catches
58 after new seeds; eight were dead and are gone (the check of an
embedded field's type, already checked as the type, the sort of
edits the server sorts, the receiver and dotted forms of doc links to
exported names, which are refused, a step over a character of
several bytes after `]`, a doc comment after its name, a receiver
already named so, a path without the file), and eight pass: four
change nothing (the sort of uses, the step after a word, the method
itself among its receivers, `{}` for no edits) and four need what no
seed has (a dot import, a `//line` comment, a `main` package clause,
a broken file on disk). Keystroke plus rename of a parameter takes
0.65 ms against 3.37 for gopls in a file of 100 functions and 7.16
against 37.26 for 2,000, prepare 5.86 against 29.39, a type used in
20 files of 100 functions 14.81 against 32.68 and with 10 packages
1.04 against 3.24; peak 7, 24, 24, 21 and 7 MB against 128, 188, 188,
173 and 129. Fourteen more marker tests pass.

Renamings across packages, 2026-12-15: `renamedg.tsv` renames at
every token of the library of `refs`, opened with doc links, to a new
exported name with and without its tests listed, `renamedgx.tsv` to
`x` and to a name the library has, and `renamedgu.tsv` at every token
of the files that import it; the package between has a name, a local
and a field named as the new name. Every answer is gopls's but those
refused by name, with gopls's package in "breaking references from
packages such as" written `$PKG`, since gopls checks packages that do
not import each other in the order of a Go map. In 5,000 random
sessions 62,294 answers are gopls's, 1,115 refused (452 signatures,
400 packages, 263 methods, against 2,569 before) and none differ; 201
are lost to the replay. Of 50 deliberate breaks the gate catches 35
after the new seeds; ten were checks no path that `of` writes or no
reachable case needs and are gone (the decoder's errors for a path
that does not parse or leaves its package, its `r` step, an object
the renaming already holds, a second `origin`, a second refusal of
methods, the unexported-name guard before `checkExport`), and five
pass: four change nothing (the scope of a type that is not of the
package scope, the packages between a test and its package, a
transitive search for every object, the uses of the new name that
are selections) and one needs an edit that adds an importer before
the renaming (the wait for stale packages). A rename of an exported
variable used by 10 and 40 packages of 100 functions after a
keystroke takes 1.03 and 1.76 ms against 8.53 and 20.41 for gopls,
8.74 against 20.08 after an edit of the library; peak 8, 13 and 16
MB against 148, 192 and 204. Seven more marker tests pass.

Folding:

On 2026-12-09 all 30,386 records of `record.sh folding` agreed. In
20,994 of them gopls folds something, and the rest are mostly files
that an edit broke. The recorder calls gopls's own
`golang.FoldingRange` with a snapshot that can parse and nothing else
(`cache/rgopls_parse.go`). Of 42 deliberate breaks of `folding.rs` and
`file.rs` the tests of the gate catch all. A first round let 10 of 47
pass: five were the checks named above, one was the place of the file
one byte past its end, which has a unit test now, and one was a sort
that keeps equal elements in order. That one passed although 292 of
the 30,384 records of that day show it, because no seed had comments,
which make gopls's list start out of order, together with more than
twelve ranges of which two start at one place. Two seeds have that
now.

Speed is in `../../examples/CLAUDE.md`.
