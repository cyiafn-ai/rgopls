# Definitions

"Go to definition" in an editor is `textDocument/definition`. rgopls
answers it as gopls v0.24.0 does for a Go file whose package it
checks: a list of places, each a file and a range, or `null`.

## Sub-features

- On a name: the name where it is declared, in the file itself, in
  another file of the package or in an imported package. A field
  that is embedded leads to its type.
- On the name of an imported package: its import declaration. On an
  import path: every file of the imported package, from `package` to
  the end of its imports.
- On the package name of the package clause: the package clause of
  the file that has the package comment, or of the file itself.
- On a built-in such as `len` or `int`: its declaration in the file
  of the package `builtin` that the `go` command lists.
- On `return`: the result list of the function. On `break`: the
  closing brace of the loop, switch or select it leaves. On
  `continue`: the `for` of its loop. On `goto`: the label.
- On the name of a function declared without a body: its `TEXT` line
  in the assembly of the package.
- A request may give a `range` in place of the `position`. A position
  outside the range answers code 0, `position L:C is outside the
  provided range L:C-L:C.`.
- A place outside the file answers code 0 with gopls's words for it,
  a file without a package `no package metadata for file <URI>`, and
  a file that is not Go `can't find definitions for file type
  <kind>`.
- A session without a view answers code 0, `no views`, and after
  `shutdown` it is `session is shut down`.
- A file of a package that rgopls does not check yet answers code 0,
  `rgopls: checking the types of packages is not built yet`. An
  assembly or template file, a `//go:linkname` or `//go:embed` line
  and a comment with a `[` answer `rgopls: definitions ... are not
  built yet`.

- Type definitions, `textDocument/typeDefinition`: the declaration
  of the type of the innermost expression around the place that has
  one, through pointers, slices, arrays, channels and the results of
  a function; a basic type leads to the file of the package
  `builtin`. A place in no typed expression answers code 0, `no
  enclosing expression has a type`; a type without a name (a map, a
  struct, `untyped int`, a package name, a built-in function)
  `cannot find type name(s) from type <type>`; a file that is not Go
  `can't find type definitions for file type <kind>`, assembly and
  templates too.

## How to get to it (user POV)

- "Go to definition" on a name or a keyword in an editor.
- A contributor plays a session with `scripts/lsp.sh`, with the
  stand-in `go` command of [Files and folders](./documents.md), whose
  file `listing` names the packages of the folder.

## Driving it with control.sh

Preconditions: the baseline in `README.md`, the reference gopls of
[Language server](./language-server.md), and the build and `go`
drives of [Folding ranges](./folding-ranges.md).

```sh
V=.claude/skills/verify-rgopls
$C capture "$RUN" definitions-module -- sh -c 'mkdir -p /tmp/verify-rgopls/typed/lib /tmp/verify-rgopls/typed/builtin && printf "module example.com/typed\n\ngo 1.27\n" > /tmp/verify-rgopls/typed/go.mod && printf "package typed\n\nimport \"example.com/typed/lib\"\n\n// T has a count.\ntype T struct{ Count int }\n\nfunc total(ts []T) (sum int) {\n\tfor _, t := range ts {\n\t\tif t.Count < 0 {\n\t\t\tcontinue\n\t\t}\n\t\tsum += t.Count + len(lib.Name)\n\t}\n\treturn sum\n}\n\nfunc asm() int\n" > /tmp/verify-rgopls/typed/d.go && printf "// Package lib is a library.\npackage lib\n\n// Name is a name.\nvar Name = \"é😀\"\n" > /tmp/verify-rgopls/typed/lib/l.go && printf "TEXT ·asm(SB), \$0-8\n\tRET\n" > /tmp/verify-rgopls/typed/a.s && printf "package builtin\n\ntype int int\n\nfunc len(v int) int\n" > /tmp/verify-rgopls/typed/builtin/builtin.go'
$C capture "$RUN" definitions-listing -- sh -c "printf '{\"ImportPath\":\"example.com/typed\",\"Name\":\"typed\",\"Dir\":\"/tmp/verify-rgopls/typed\",\"GoFiles\":[\"d.go\"],\"CompiledGoFiles\":[\"d.go\"],\"SFiles\":[\"a.s\"],\"Imports\":[\"example.com/typed/lib\"],\"Module\":{\"Path\":\"example.com/typed\",\"Main\":true,\"Dir\":\"/tmp/verify-rgopls/typed\",\"GoMod\":\"/tmp/verify-rgopls/typed/go.mod\",\"GoVersion\":\"1.27\"}}\n{\"ImportPath\":\"example.com/typed/lib\",\"Name\":\"lib\",\"Dir\":\"/tmp/verify-rgopls/typed/lib\",\"GoFiles\":[\"l.go\"],\"CompiledGoFiles\":[\"l.go\"],\"Module\":{\"Path\":\"example.com/typed\",\"Main\":true,\"Dir\":\"/tmp/verify-rgopls/typed\",\"GoMod\":\"/tmp/verify-rgopls/typed/go.mod\",\"GoVersion\":\"1.27\"}}\n{\"ImportPath\":\"builtin\",\"Name\":\"builtin\",\"Dir\":\"/tmp/verify-rgopls/typed/builtin\",\"GoFiles\":[\"builtin.go\"],\"CompiledGoFiles\":[\"builtin.go\"],\"Standard\":true}\n' > target/verify-answers/listing"
$C capture "$RUN" definitions-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/definition.jsonl target/release/rgopls"
$C capture "$RUN" definitions-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/definition.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" typedefs-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/typedef.jsonl target/release/rgopls"
$C capture "$RUN" typedefs-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/typedef.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" definitions-disk -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/definition-disk.jsonl target/release/rgopls"
$C capture "$RUN" definitions-same-disk -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/definition-disk.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" definitions-generic -- sh -c 'printf "package typed\n\nimport \"example.com/typed/lib\"\n\nfunc Count[T any](n T) int {\n\treturn len(lib.Name)\n}\n" > /tmp/verify-rgopls/typed/d.go'
$C capture "$RUN" definitions-unchecked -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/definition-disk.jsonl target/release/rgopls"
$C capture "$RUN" definitions-clear -- sh -c ': > target/verify-answers/listing'
```

Expect, in `definitions-session`, by the ids of the session, whose
open file `d.go` imports the library on line 2, declares `T` with the
field `Count` on line 5, `total` with the result `(sum int)` on line
7, a loop on line 8 and `asm` without a body on line 17:

- Id 1, before `initialize`: `{"code":0,"message":"no views"}`.
- Id 3, on `Count` in `t.Count`: `d.go`, `5:15`-`5:20`, the field.
- Id 4, on `lib` in `lib.Name`: `d.go`, `2:7`-`2:30`, the import
  path, since the name of the import is not written.
- Id 5, on `Name`: `lib/l.go`, `4:4`-`4:8`.
- Id 6, on the import path: `lib/l.go`, `1:0`-`1:11`, its package
  clause.
- Id 7, on `len`: `builtin/builtin.go`, `4:5`-`4:8`.
- Id 8, on `return`: `d.go`, `7:19`-`7:28`, the result list.
- Id 9, on `continue`: `d.go`, `8:1`-`8:4`, the `for`.
- Id 10, on `asm`: `a.s`, `0:6`-`0:9`, the name behind `TEXT ·`,
  whose dot is one UTF-16 unit and two bytes.
- Id 11, on the package name: `d.go`, `0:8`-`0:13`.
- Id 12: code 0, `position 9:7 is outside the provided range
  8:13-8:18.`.
- Id 13, line 40: code 0, `line number 40 out of range 0-19`.
- Id 14, the `go.mod`: code 0, `can't find definitions for file type
  go.mod`.
- Id 15, a file that is not there: code 0, `no package metadata for
  file file:///tmp/verify-rgopls/typed/none.go`.
- Id 17, after `shutdown`: code 0, `session is shut down`.
- Exit code 0.

`definitions-same` prints `same: 24 lines, the last is "exit code
0"`.

Expect, in `typedefs-session`, by the ids of `typedef.jsonl` on the
same `d.go`:

- Id 1, before `initialize`: `{"code":0,"message":"no views"}`.
- Ids 3 and 4, on `t` and on `ts` of type `[]T`: `d.go`,
  `5:5`-`5:6`, the name `T`.
- Ids 5 and 8, on `len` and on `lib`: code 0, `cannot find type
  name(s) from type invalid type`.
- Ids 6 and 7, on `total`, whose result is an `int`, and on `Count`:
  `builtin/builtin.go`, `2:5`-`2:8`.
- Id 9, in the comment: code 0, `no enclosing expression has a type`.
- Ids 10 and 11: code 0, `can't find type definitions for file type
  go.mod` and `... Go assembly`.
- Id 12, on `Name`, a `string` the stand-in `builtin.go` does not
  declare: code 0, `internal error: no object for string`.

`typedefs-same` prints `same: 20 lines, the last is "exit code 0"`.

Expect, in `definitions-disk`, for id 2, on `Name` in the file on
disk: `lib/l.go`, `4:4`-`4:8`. `definitions-same-disk` prints `same:
9 lines, the last is "exit code 0"`.

Expect, in `definitions-unchecked`, for id 2: code 0, `rgopls:
checking the types of packages is not built yet`. gopls answers
there, so there is no `same` drive.

## Gotchas

- The stand-in `go` lists three packages: the folder's, its library
  and one named `builtin`, whose one file stands for Go's
  `builtin.go`. Without that package a built-in has no place: gopls
  says `no builtin package for view typed`, and rgopls that this is
  not built.
- A real Go lists the standard library too, much of which has generic
  functions, so a package that imports it is not checked yet and
  answers the refusal.
- The sessions set `diagnosticsDelay` to an hour, as the other
  sessions about a file do, so that a slow run sees no diagnosis
  after a change.
- The recorded proof is the seed sessions of
  `crates/rgopls/src/serve/tests/defined.tsv` and the random ones of
  `record.sh defined`; for type definitions `typedefed.tsv` and
  `record.sh typedefed`. This drive shows the binary.
