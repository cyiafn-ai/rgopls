# References

"Find all references" in an editor is `textDocument/references`.
rgopls answers it as gopls v0.24.0 does for a Go file whose packages
it checks: a list of places, each a file and a range, `[]` when there
are none.

## Sub-features

- On a name: every place that names what it names, in the file, in
  the other files of its package, and in the packages of the
  workspace that import that package. With
  `context.includeDeclaration` the declaration comes first; without
  it the declaration is left out.
- On the name of an imported package, or on an import path: the
  import and every use of the package name in the file.
- On the package name of the package clause: the import of the
  package in every file of the workspace that imports it, and with
  the declarations the package clause of each file of the package.
- On a built-in such as `len`: code 0, `references to builtin "len"
  are not supported`. On a keyword or a comment: code 0, `no
  identifier found`.
- A request may give a `range` in place of the `position`. A position
  outside the range answers code 0, `position L:C is outside the
  provided range L:C-L:C.`.
- A place outside the file answers code 0 with gopls's words for it,
  and a file that is not there with Go's words for it. A file that
  is neither Go, `go.mod`, assembly nor a template answers `null`.
- A session without a view answers code 0, `no views`, and after
  `shutdown` it is `session is shut down`.
- On a method: every call and declaration of the method, and of the
  methods of interfaces and types it corresponds to, as gopls finds
  them through method sets. A package that rgopls does not check yet
  answers `rgopls: checking the types of packages is not built yet`,
  also when it is only one of the packages to search. An assembly
  file, a template, a `go.mod` file and a name of a package scope in
  a package with assembly files answer `rgopls: references ... are
  not built yet`.

## How to get to it (user POV)

- "Find all references" on a name in an editor.
- A contributor plays a session with `scripts/lsp.sh`, with the
  stand-in `go` command of [Files and folders](./documents.md), whose
  file `listing` names the packages of the folder.

## Driving it with control.sh

Preconditions: the baseline in `README.md`, the reference gopls of
[Language server](./language-server.md), and the build and `go`
drives of [Folding ranges](./folding-ranges.md).

```sh
V=.claude/skills/verify-rgopls
$C capture "$RUN" references-module -- sh -c 'mkdir -p /tmp/verify-rgopls/refs/lib && printf "module example.com/refs\n\ngo 1.27\n" > /tmp/verify-rgopls/refs/go.mod && printf "package refs\n\nimport \"example.com/refs/lib\"\n\n// T has a size.\ntype T struct{ Size int }\n\n// Grow makes it larger.\nfunc (t *T) Grow() { t.Size += lib.Step }\n\nfunc total(ts []T) int {\n\tsum := 0\n\tfor _, t := range ts {\n\t\tsum += t.Size + lib.Step + len(lib.Name)\n\t}\n\treturn sum\n}\n" > /tmp/verify-rgopls/refs/r.go && printf "// Package lib is a library.\npackage lib\n\n// Step is a step.\nconst Step = 2\n\n// Name is a name.\nvar Name = \"é😀\"\n\nvar twice = Step + Step\n" > /tmp/verify-rgopls/refs/lib/l.go'
$C capture "$RUN" references-listing -- sh -c "printf '{\"ImportPath\":\"example.com/refs\",\"Name\":\"refs\",\"Dir\":\"/tmp/verify-rgopls/refs\",\"GoFiles\":[\"r.go\"],\"CompiledGoFiles\":[\"r.go\"],\"Imports\":[\"example.com/refs/lib\"],\"Module\":{\"Path\":\"example.com/refs\",\"Main\":true,\"Dir\":\"/tmp/verify-rgopls/refs\",\"GoMod\":\"/tmp/verify-rgopls/refs/go.mod\",\"GoVersion\":\"1.27\"}}\n{\"ImportPath\":\"example.com/refs/lib\",\"Name\":\"lib\",\"Dir\":\"/tmp/verify-rgopls/refs/lib\",\"GoFiles\":[\"l.go\"],\"CompiledGoFiles\":[\"l.go\"],\"Module\":{\"Path\":\"example.com/refs\",\"Main\":true,\"Dir\":\"/tmp/verify-rgopls/refs\",\"GoMod\":\"/tmp/verify-rgopls/refs/go.mod\",\"GoVersion\":\"1.27\"}}\n' > target/verify-answers/listing"
$C capture "$RUN" references-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/references.jsonl target/release/rgopls"
$C capture "$RUN" references-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/references.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" references-disk -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/references-disk.jsonl target/release/rgopls"
$C capture "$RUN" references-same-disk -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/references-disk.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" references-method -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/references-method.jsonl target/release/rgopls"
$C capture "$RUN" references-same-method -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/references-method.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" references-clear -- sh -c ': > target/verify-answers/listing'
```

Expect, in `references-session`, by the ids of the session, whose
open file `r.go` imports the library on line 2, declares `T` with the
field `Size` on line 5, the method `Grow` on line 8 and `total` on
line 10, and whose library `lib/l.go` declares `Step` on line 4 and
uses it twice on line 9:

- Id 1, before `initialize`: `{"code":0,"message":"no views"}`.
- Id 3, on `Step` in `lib.Step`: five places. `lib/l.go` `4:6`-`4:10`,
  the declaration, then `lib/l.go` `9:12`-`9:16` and `9:19`-`9:23`,
  and `r.go` `8:35`-`8:39` and `13:22`-`13:26`.
- Id 4, the same without the declarations: the last four.
- Id 5, on the field `Size`: `r.go` `5:15`-`5:19`, `8:23`-`8:27` and
  `13:11`-`13:15`.
- Id 6, on the local `sum`: `r.go` `11:1`-`11:4`, `13:2`-`13:5` and
  `15:8`-`15:11`.
- Id 7, on `lib` in `lib.Name`, and id 8, on the import path: `r.go`
  `2:7`-`2:29`, the import, then `8:31`-`8:34`, `13:18`-`13:21` and
  `13:33`-`13:36`.
- Id 9, on the package name of `r.go`: `r.go` `0:8`-`0:12` alone,
  since nothing imports the package.
- Id 10, on the package name of the library, a file on disk:
  `lib/l.go` `1:8`-`1:11`, its package clause, then `r.go`
  `2:7`-`2:29`, the import.
- Id 11, on `len`: code 0, `references to builtin "len" are not
  supported`.
- Id 12, on `return`: code 0, `no identifier found`.
- Id 13: code 0, `position 12:0 is outside the provided range
  11:1-11:4.`.
- Id 14, line 40: code 0, `line number 40 out of range 0-18`.
- Id 15, a text file: `null`.
- Id 16, a Go file that is not there: code 0, `stat
  /tmp/verify-rgopls/refs/none.go: no such file or directory`.
- Id 18, after `shutdown`: code 0, `session is shut down`.
- Exit code 0.

`references-same` prints `same: 25 lines, the last is "exit code
0"`.

Expect, in `references-disk`, with no file open: for id 2, on the
declaration of `Step`, the five places of id 3 above, and for id 3,
on `twice`, which nothing uses, `lib/l.go` `9:4`-`9:9` alone.
`references-same-disk` prints `same: 10 lines, the last is "exit code
0"`.

Expect, in `references-method`, whose session opens `r.go` with an
interface `Grower` on line 11 whose method `Grow` the method of `*T`
on line 8 implements, and a function that calls `g.Grow()` on line 14
and `t.Grow()` on line 15:

- Id 2, on the method `Grow` of `*T`: `r.go` `8:12`-`8:16`, the
  declaration, then `14:3`-`14:7` and `15:3`-`15:7`. The call through
  the interface counts.
- Id 3, on the method of the interface, without the declarations:
  `14:3`-`14:7` and `15:3`-`15:7`.
- Id 4, on the call `t.Grow()`: the three places of id 2.

`references-same-method` prints `same: 12 lines, the last is "exit
code 0"`.

## Gotchas

- The stand-in `go` lists two packages, the folder's and its library.
  A real Go lists the standard library too, much of which has generic
  functions, so a package that imports it is not checked yet and
  answers the refusal.
- The answer is sorted: declarations first, then by the URI as a
  string and by the range. `lib/l.go` sorts before `r.go`.
- The sessions set `diagnosticsDelay` to an hour, as the other
  sessions about a file do, so that a slow run sees no diagnosis
  after a change.
- The recorded proof is the seed sessions of
  `crates/rgopls/src/serve/tests/referenced.tsv` and `swept.tsv` and
  the random ones of `record.sh referenced`. This drive shows the
  binary.
