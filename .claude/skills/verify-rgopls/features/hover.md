# Hover

What an editor shows when the pointer rests on a place is
`textDocument/hover`. rgopls answers it as gopls v0.24.0 does on a
`return`, on an expression that is no name, with a value or not, on a
variable, a field, a function, a method, a constant, a label, a
type, a built-in, a package clause, an import, a package name or a
clause of a type switch, and
where gopls shows nothing, for a Go file whose package it checks. Everything else gopls shows there is refused by name.

## Sub-features

- On a `return`, between its results and right after it: `returns
  (T1, T2)`, the types of the results of the function around it,
  with the range of the statement. In a function without results the
  answer is `null`.
- On an expression that is no name and has no constant value, at a
  byte that no part of it holds (an operator, a bracket, `func`):
  its type, written as the file names packages, with the range of
  the expression. As Markdown the type is a paragraph: a backslash
  before `[`, `*`, `_` and `<`, a line feed after it, no fence.
  With `hoverKind` `SynopsisDocumentation` the text is the kind of
  expression, such as `binary + operation`; with `SingleLine` and
  `NoDocumentation` it is empty.
- On a constant expression: Go's short text of its value, such as
  `3` for `(1 + 2)`. On a rune literal: `'a', U+0061, LATIN SMALL
  LETTER A`; on a hexadecimal number its decimal value and that
  character, `65, 'A', U+0041, ...`; on an escape sequence of a
  string, the character of that sequence with its range. `'\xff'`
  answers code 0, `rune error`.
- On `case` or `default` of a type switch over an interface of a
  package: `matches at least nil, T1, T2 + N more`, and the list of
  those types as documentation. A clause of concrete types that
  some type reaches answers `null`.
- On a field: `field name T`, with ` // through T1` after it where a
  selection goes through embedded fields, its tag, and at its
  declaration ` // size=S, offset=O`; its link names the struct type,
  `(pkg.T).name`.
- On a function: `func name(params) results`, a method `func (r T)
  name(params) results` with its receiver's name; a constant `const
  name T = V`, with the expression that declares it in place of `V`
  and the value in a comment where the two differ; a label `label
  name`. Links as for a variable, a method's naming its receiver type.
  At a use of a generic function: the signature of the instance, then
  ` // ` and the generic type, after a line feed past 60 bytes.
- On a built-in: its declaration in the file of the package
  `builtin` that the view loaded (or `unsafe.go`), with the comments
  of its specs but not its doc comment, `IntegerType`, `FloatType`
  and `ComplexType` written `int`, `float64` and `complex128`; its doc
  comment; a link to `https://pkg.go.dev/builtin#name`. The method of
  `error` is `func (error).Error() string` alone. A name of the file
  of the built-ins itself gets the same hover where the universe has
  that name, and `null` elsewhere. A built-in that the file does not
  declare answers code 0, `internal error: no object for <name>`.
- On a type: its declaration as gopls prints it, with the comments of
  its fields, and at its declaration ` // size=S` at the end of the
  first line, with ` (N% wasted)` where sorting the fields would save
  a fifth or more and `, class=C` for a larger size class; the
  fields embedded fields promote in a table, `// Embedded fields:`,
  and the methods of the type and its pointer that the package sees,
  each fenced apart after the doc comment; an alias of a defined type
  adds that type's declaration after a blank line. A type parameter
  is `type parameter P C`. `Structured` and `NoDocumentation` show the
  declaration and the methods without the table.
- On the package clause, an import or a name that stands for a
  package: `package name` and the doc comment of the first file of
  that package that has one. The clause adds ` - Package path`,
  ` - Module` and ` - Language version` lines (`(current file)` where
  a build constraint changes it); an import has the range of its path
  and no link; a name links to the package. An import of a package
  the go command did not list answers code 0, `no package data for
  import "path"`.
- On a variable: `var name T`, written as the file names packages,
  as the signature, the text of its doc comment, and for an exported
  package-level variable a link `[`pkg.Name` on pkg.go.dev](https://pkg.go.dev/path#Name)`
  after a rule. `linksInHover` false drops the link, `linkTarget`
  changes the site. The variable of a type-switch case shows its type
  in that clause.
- The answer is `{"contents":{"kind":K,"value":V},"range":R}`. `K`
  is the first format the editor named in
  `textDocument.hover.contentFormat` at `initialize`, or `markdown`.
  With `markdown` the text is fenced as Go code.
- The setting `hoverKind` picks the detail: `SingleLine` an empty
  text, `Structured` the JSON of gopls's result, the others the
  signature.
- On a keyword, a bracket, a comment without `[`, a blank, a decimal
  number and a plain string: `null`.
- A request may give a `range` in place of the `position`. A position
  outside the range answers code 0, `position L:C is outside the
  provided range L:C-L:C.`.
- A place outside the file answers code 0 with gopls's words for it,
  a file without a package `no package metadata for file <URI>`, and
  a file of a kind without hovers `null`.
- A session without a view answers code 0, `no views`, and after
  `shutdown` it is `session is shut down`.
- On a case of a type switch with no type or a type parameter, a
  directive and a doc link, and in assembly, template, `go.mod` and
  `go.work` files: code 0, `rgopls: hovers ... are not built yet`. A file of a
  package that rgopls does not check yet answers `rgopls: checking
  the types of packages is not built yet`.

## How to get to it (user POV)

- Rest the pointer on `return` in an editor.
- A contributor plays a session with `scripts/lsp.sh`, with the
  stand-in `go` command of [Files and folders](./documents.md), whose
  file `listing` names the packages of the folder.

## Driving it with control.sh

Preconditions: the baseline in `README.md`, the reference gopls of
[Language server](./language-server.md), the build and `go` drives
of [Folding ranges](./folding-ranges.md), and the drives
`definitions-module` and `definitions-listing` of
[Definitions](./definitions.md), which write the folder and say what
the `go` command lists in it.

```sh
V=.claude/skills/verify-rgopls
$C capture "$RUN" hover-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/hover.jsonl target/release/rgopls"
$C capture "$RUN" hover-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/hover.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" hover-plain -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/hover-plain.jsonl target/release/rgopls"
$C capture "$RUN" hover-same-plain -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/hover-plain.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" hover-expr -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/hover-expr.jsonl target/release/rgopls"
$C capture "$RUN" hover-same-expr -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/hover-expr.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" hover-package -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/hover-package.jsonl target/release/rgopls"
$C capture "$RUN" hover-same-package -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/hover-package.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" hover-var -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/hover-var.jsonl target/release/rgopls"
$C capture "$RUN" hover-same-var -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/hover-var.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" hover-func -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/hover-func.jsonl target/release/rgopls"
$C capture "$RUN" hover-same-func -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/hover-func.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" hover-builtin -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/hover-builtin.jsonl target/release/rgopls"
$C capture "$RUN" hover-same-builtin -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/hover-builtin.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" hover-type -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/hover-type.jsonl target/release/rgopls"
$C capture "$RUN" hover-same-type -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/hover-type.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" hover-const -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/hover-const.jsonl target/release/rgopls"
$C capture "$RUN" hover-same-const -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/hover-const.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" hover-clear -- sh -c ': > target/verify-answers/listing'
```

Expect, in `hover-session`, by the ids of the session, which reads
`d.go` from the disk: `total` with the result `(sum int)` on line 7
and its `return sum` on line 14:

- Id 1, before `initialize`: `{"code":0,"message":"no views"}`.
- Id 3, inside `return`, and id 4, right after it:
  `{"contents":{"kind":"markdown","value":"```go\nreturns
  (int)\n```"},"range":{"start":{"line":14,"character":1},"end":{"line":14,"character":11}}}`.
- Id 5, on `for`: `null`.
- Id 6, the range of the statement: the answer of id 3.
- Id 7: code 0, `position 9:7 is outside the provided range
  8:13-8:18.`.
- Id 8, line 40: code 0, `line number 40 out of range 0-19`.
- Id 9, a file that is not there: code 0, `no package metadata for
  file file:///tmp/verify-rgopls/typed/none.go`.
- Id 10, a text file: `null`.
- Id 11, in a comment, and id 12, on the closing brace: `null`.
- Id 14, after `shutdown`: code 0, `session is shut down`.
- Exit code 0.

`hover-same` prints `same: 20 lines, the last is "exit code 0"`.

Expect, in `hover-plain`, whose editor names `plaintext` first and
sets `hoverKind` to `Structured`, for id 2: the kind `plaintext` and
the value
`{"synopsis":"","fullDocumentation":"","signature":"returns
(int)","singleLine":"","symbolName":"","linkPath":"","linkAnchor":""}`,
as a JSON string. `hover-same-plain` prints `same: 9 lines, the last
is "exit code 0"`.

Expect, in `hover-expr`: id 2, on the `+` of `t.Count +
len(lib.Name)`, the value `int\n` with the range 12:9 to 12:32; id
3, on the `[` of `[]T`, the value `\\[]T\n` as a JSON string, with
the range 7:14 to 7:17. `hover-same-expr` prints `same: 10 lines,
the last is "exit code 0"`.

Expect, in `hover-var`: id 2, on `sum` in `return sum`, the value
"```go\nvar sum int\n```" with the range 14:8 to 14:11; id 3, on
`Name` in `lib.Name`, the signature `var lib.Name string`, a rule,
`Name is a name.`, a rule and
"[`lib.Name` on pkg.go.dev](https://pkg.go.dev/example.com/typed/lib#Name)";
id 4, on `t`, `var t T`; id 5, on `ts`, `var ts []T`; id 6, on
`Count` in `t.Count`, "```go\nfield Count int\n```", a rule and
"[`(typed.T).Count` on pkg.go.dev](https://pkg.go.dev/example.com/typed#T.Count)";
id 7, on `Count` in the declaration of `T`, the same with
` // size=8, offset=0` after `int`.
`hover-same-var` prints `same: 14 lines, the last is "exit code 0"`.

Expect, in `hover-func`: id 2, on `total`, "```go\nfunc total(ts []T)
(sum int)\n```" with the range 7:5 to 7:10; id 3, on `asm`, "```go\nfunc
asm() int\n```", no link since it is not exported.
`hover-same-func` prints `same: 10 lines, the last is "exit code 0"`.

Expect, in `hover-builtin`, where the file of the built-ins is the
one `definitions-module` writes: id 2, on `len`, "```go\nfunc len(v
int) int\n```", a rule and
"[`len` on pkg.go.dev](https://pkg.go.dev/builtin#len)" with the
range 12:19 to 12:22; id 3, on `int` in `(sum int)`, "```go\ntype
int int\n```" with the link to `builtin#int`; id 4, on `len` in
`builtin.go` itself, the answer of id 2 with the range 4:5 to 4:8.
`hover-same-builtin` prints `same: 11 lines, the last is "exit code
0"`.

Expect, in `hover-type`: id 2, on `T` in its declaration,
"```go\ntype T struct{ Count int } // size=8\n```", a rule, "T has a
count.", a rule and
"[`typed.T` on pkg.go.dev](https://pkg.go.dev/example.com/typed#T)"
with the range 5:5 to 5:6; id 3, on `T` in `[]T`, the same without
` // size=8`. `hover-same-type` prints `same: 10 lines, the last is
"exit code 0"`.

Expect, in `hover-package`: id 2, on `typed` in the package clause,
"```go\npackage typed\n```", a rule and " - Package path:
example.com/typed\n - Module: example.com/typed\n - Language version:
go1.27" (no file of the package has a doc comment); id 3, on `lib` in `lib.Name`, "```go\npackage
lib\n```", a rule, "Package lib is a library." and the link
"[`lib` on pkg.go.dev](https://pkg.go.dev/example.com/typed/lib)";
id 4, on the import path, the same without the link and with the
range of the path. `hover-same-package` prints `same: 11 lines, the
last is "exit code 0"`.

Expect, in `hover-const`, whose editor opens `d.go` with a constant
declaration and a type switch over an interface `I` that `T`
implements added at its end: id 2, on `'a'`, "'a', U+0061, LATIN
SMALL LETTER A\n" with the range 19:13 to 19:16; id 3, on `0x41`,
"65, 'A', U+0041, LATIN CAPITAL LETTER A\n"; id 4, on `default`,
"```go\nmatches at least nil\n```", a rule and "Matches at least
these 1 types from package example.com/typed:" with "  - nil" below,
the range 28:1 to 28:9; id 5, on `case T`, `null`.
`hover-same-const` prints `same: 13 lines, the last is "exit code
0"`.

## Gotchas

- The printed type is what Go's printer writes with no configuration
  and without the positions of the file: a struct type over several
  lines comes out as `struct {\naint\n}`, without the blanks. That
  is gopls's own answer.
- A real Go lists the standard library too, much of which has generic
  functions, so a package that imports it is not checked yet and
  answers the refusal.
- The recorded proof is the seed sessions of
  `crates/rgopls/src/serve/tests/hovered.tsv`, `hoveredexpr.tsv`,
  `hoveredvar.tsv`, `hoveredfield.tsv`, `hoveredfunc.tsv` and
  `hoveredbuiltin.tsv`, `hoveredtype.tsv`, `hoveredpkg.tsv`
  and the random ones of
  `record.sh hovered`. This drive shows the binary.
