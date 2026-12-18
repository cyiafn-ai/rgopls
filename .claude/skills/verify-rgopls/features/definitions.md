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

- Renamings, `textDocument/prepareRename` and `textDocument/rename`:
  prepare answers the range of the name at the place and its text as
  the placeholder, or at the `func` of a function the text of its
  signature; rename answers `documentChanges`, one edit list per file
  in the order of the file names, that rename the object, its uses,
  the words of its doc comments, the receivers of the other methods
  of its type and an embedded field with its type. An exported name
  is renamed in every package that can name it, doc links such as
  `[lib.Name]` too. A method is renamed with every method that
  must keep its name for a type to satisfy an interface, and doc
  links such as `[T.M]` follow it. A name that is
  not valid, a conflict with another object (with gopls's lines of
  `file:line:col:` and the reason), a built-in, `init`, an object
  of another module or of the import `C` answers code 0 with gopls's
  words. A failed prepare answers `null`. At a package clause an
  editor whose `resourceOperations` lists `rename` gets the range of
  the package name, unless the package is the module's root, `main`
  or a test package. Rename there moves the package: a new name to
  the directory of that name beside its own, a new path to that path
  in its module. The answer edits its package clauses, the imports of
  it and the names they give it, and the `replace` lines that name
  its directory, then renames its files and deletes the old
  directory. rgopls refuses what it has not built yet with
  `rgopls: renaming ... is not built yet`: signatures at `func`.

- Code actions, `textDocument/codeAction`: the actions gopls offers
  for a range, in gopls's order, for the kinds that `context.only`
  names or all of them: extract a function, a method, a variable or
  a constant and every occurrence of them, extract to a new file,
  inline a call or a variable, change the quotes of a string, fill a
  switch with the cases it lacks and a default that panics (its edits
  in the action, with an import of `fmt` where needed), fill a
  struct literal with the fields it lacks, invert
  an `if`, split and join lines, remove an unused parameter, move a
  parameter, add and remove struct tags, organize imports where it
  changes nothing, and the source actions that browse documentation,
  assembly, free symbols, tests and the package. An action carries
  gopls's command, in `data` where the editor resolves edits. A file
  that is not there answers Go's words for it. rgopls refuses with
  `rgopls: the code actions <kind> with <what> are not built yet`
  where a producer it has not built would answer: filling a literal
  of a type parameter, a switch over a generic type, diagnostics, and
  organizing imports that change. `codeAction/resolve` runs the fix in an action's `data`
  and answers its edits for split lines, joined lines, an inverted
  `if`, extract variable or constant, of one expression or of
  every occurrence, and fill struct, whose fields get a name in scope
  that fits or a zero value, and answers with the command where gopls's run
  fails; other fixes and commands answer `rgopls: resolving code
  actions with <what> is not built yet`. Running a command with
  `workspace/executeCommand` is not built.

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

- Implementations, `textDocument/implementation`: for an interface
  the types that have its methods, for a concrete type the
  interfaces it has, for a method the methods of those types with its
  name, in the file's package and every other package of the view;
  at the `func` of a function the dynamic calls and function types of
  its type, at the `(` of a dynamic call the functions of the
  callee's type. A file that is not Go answers `null`, and so does a
  type with no methods. Errors: `no identifier found`, `<name> is a
  function, not a method (query at 'func' token to find matching
  signatures)`, `<name> is a <kind>, not a type`, `not a dynamic
  function call`. Where gopls cannot place an answer (the `func` of
  a method whose signature an interface's method has) rgopls
  refuses: `rgopls: implementations that gopls cannot place are not
  built yet`.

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
$C capture "$RUN" implementations-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/implementation.jsonl target/release/rgopls"
$C capture "$RUN" implementations-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/implementation.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" renames-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/rename.jsonl target/release/rgopls"
$C capture "$RUN" renames-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/rename.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" codeactions-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/codeaction.jsonl target/release/rgopls"
$C capture "$RUN" codeactions-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/codeaction.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" fillswitch-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/fillswitch.jsonl target/release/rgopls"
$C capture "$RUN" fillswitch-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/fillswitch.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" fillstruct-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/fillstruct.jsonl target/release/rgopls"
$C capture "$RUN" fillstruct-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/fillstruct.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" codeactions-refused -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/codeaction-refused.jsonl target/release/rgopls"
$C capture "$RUN" codeactions-resolve -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/resolve.jsonl target/release/rgopls"
$C capture "$RUN" codeactions-resolve-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/resolve.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" commands-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/execute.jsonl target/release/rgopls"
$C capture "$RUN" commands-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/execute.jsonl target/release/rgopls $HOME/ref/bin/gopls"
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

Expect, in `implementations-session`, by the ids of
`implementation.jsonl`, whose open `d.go` declares the interface
`Shape` with `Area` on line 3, `Square` on line 5 with a value method
`Area` on line 7, the interface `Named` on line 9 and `use` with a
`func() int` parameter on line 11 that calls `sh.Area()` and `f()` on
line 12:

- Id 1, before `initialize`: `{"code":0,"message":"no views"}`.
- Id 3, on `Shape`: `d.go`, `5:5`-`5:11`, `Square`.
- Id 4, on `Square`: `d.go`, `3:5`-`3:10`, `Shape`.
- Id 5, on the method `Area`: `d.go`, `3:22`-`3:26`, the interface's.
- Id 6, on the interface's `Area`: `d.go`, `7:16`-`7:20`.
- Id 7, on the `(` of `f()`: `d.go`, `7:0`-`7:4`, the `func` of the
  method, whose type without its receiver is `func() int`.
- Id 8, on the `(` of `sh.Area()`: code 0, `not a dynamic function
  call`.
- Ids 9 and 10, on `use` and on `sh`: code 0, `use is a function, not
  a method (query at 'func' token to find matching signatures)` and
  `sh is a var, not a type`.
- Ids 11 and 12, on `Named`, which nothing implements, and on the
  `go.mod`: `null`.
- Id 13, in the comment: code 0, `no identifier found`.

`implementations-same` prints `same: 22 lines, the last is "exit
code 0"`, or `different` where gopls also logs `tidy: diagnosing
.../go.mod: ... the stand-in has no mod`, which the type definitions
show too on a machine where gopls runs `go mod tidy`; the answers are
the same.

Expect, in `renames-session`, by the ids of `rename.jsonl`, whose
editor lists `rename` in its `resourceOperations` and whose open
`d.go` declares `total(ts []T) (sum int)` on line 7, a loop with `t`
on line 8 and the methods `(t T) twice` and `(u T) half` on lines 14
and 16:

- Id 1, before `initialize`: `{"code":0,"message":"no views"}`.
- Id 3, prepare on `ts`: `7:11`-`7:13`, placeholder `ts`. Id 4, on
  `func`: `7:0`-`7:4`, placeholder `func(ts []T) (sum int)`.
- Id 5, on the package clause: code 0, `can't rename package:
  package path "example.com/typed" is the same as module path
  "example.com/typed"`. Id 6, on a blank: `null`.
- Id 7, `sum` to `count`: three edits on lines 7, 9 and 11. Id 8,
  `t` to `ts` in the loop: two edits on lines 8 and 9. Id 9, the
  receiver `t` to `r`: four edits, the receiver of `half` too.
- Id 10, the field `Count` to `Total`: four edits in `d.go`, on
  lines 5, 9, 14 and 16. Id 11, the method `twice` to `double`:
  one edit in `d.go`, on line 14.
- Ids 12 to 14: `invalid identifier to rename: "1x"`, `cannot rename
  in file of type go.mod`, `len is built in and cannot be renamed`.
- Id 15, `lib.Name` to `Title`: one edit in `d.go` on line 9, then
  two in `lib/l.go` (version 0), the doc comment on line 3 and the
  name on line 4. Id 16, `lib.Name` to `name`: code 0, `lib/l.go:5:5:
  renaming "Name" to "name" would make it unexported` and
  `typed/d.go:10:28:` with `breaking references from packages such
  as "example.com/typed"`.

- Id 17, the package clause of `lib/l.go` to `shelf`: an edit of
  `typed/d.go` (version 1) on line 2, the import path to
  `"example.com/typed/shelf"`, and on line 9 `lib` to `shelf`, an
  edit of `lib/l.go` (version 0) on line 1, then the renaming of
  `lib/l.go` to `shelf/l.go` and the deletion of `lib`. Id 18, to
  `example.com/typed/store/books`: the same edits with the path
  `"example.com/typed/store/books"` and the name `books`, the base of
  the path, and `lib/l.go` goes to `store/books/l.go`.

`renames-same` prints `same: 26 lines, the last is "exit code 0"`.

Expect, in `codeactions-session`: id 1, asked before `initialize`,
gets code 0, `no views`. Id 3, `only` `[""]` at
`total` in `d.go`: seven actions, `Add test for total`, `Browse amd64
assembly for total`, `Browse documentation for package typed`, `Split
package "typed"`, `Show compiler optimization details for "typed"`,
`Extract declarations to new file` and `Browse gopls feature
documentation`. Id 4, `refactor.extract` on `t.Count + len(lib.Name)`:
`Extract variable`, its edits left in `data`. Id 5,
`refactor.rewrite` on the string in `lib/l.go`: `Convert to raw string
literal` with its edit. Id 6, `source`: the first five of id 3. Id 7,
`refactor.inline`: `null`. Id 8, line 40: code 0, `line number 40 out
of range 0-19`. Id 9, `none.go`: code 0, `stat
/tmp/verify-rgopls/typed/none.go: no such file or directory`.
`codeactions-same` prints `same: 16 lines, the last is "exit code 0"`.

Expect, in `fillswitch-session`, on the `d.go` it opens: id 2, at the
`switch k`: one action, `Add cases for Kind`, kind
`refactor.rewrite.fillSwitch`, with two edits of `d.go` (version 1):
`import "fmt"` and a blank line inserted at 2:0 before the lone
import, and at the closing brace 16:1 `case B:`, `case C:` and
`default:` with `panic(fmt.Sprintf("unexpected typed.Kind: %#v",
k))`. Id 3, the type switch on an `error`: `null`, since the
universe has no cases to add. Id 4, the whole file: the action of
id 2 alone. `fillswitch-same` prints `same: 12 lines, the last is
"exit code 0"`.

Expect, in `fillstruct-session`, on the `d.go` it opens: id 2, at the
`&Box{` of `build`: one action, `Fill Box`, kind
`refactor.rewrite.fillStruct`, whose data is the command
`gopls.apply_fix` with the fix `fillstruct` at the literal, 14:9 to
17:2. Id 3 resolves it: one edit of `d.go` (version 1) from the brace
14:12 to 17:2 that keeps `// how many` and `Count: count, // given`
and adds `Name:  name,` (the parameter whose name fits),
`Items: []string{},`, `Done: func(int) error {` with
`panic("TODO")`, and `Pair: [2]bool{},`. `fillstruct-same` prints
`same: 11 lines, the last is "exit code 0"`.

Expect, in `codeactions-refused`: id 2 `null`; id 3, a literal of a
type parameter: code 0, `rgopls: the code actions
refactor.rewrite.fillStruct with literals of a type parameter are not
built yet`; id 4, a request that carries diagnostics: code 0, `rgopls:
the code actions for diagnostics with diagnostics are not built yet`.
gopls answers both, so there is no `same` drive.

Expect, in `codeactions-resolve`, on the `d.go` it opens: id 2,
split lines in the parameters of `pick`: three edits of `d.go`
(version 1) on line 2, `\n\t` after `(`, `,\n` before `)` and
`,\n\t` for `, `. Id 3, join lines in the call `pick(a,\n\t\tb)`:
the line break and its tabs become `, `. Id 4, invert the `if`: the
condition becomes `a >= b` and the two blocks swap. Id 5, a fix gopls
does not have: the action with its `command` in place of `data`.
Id 6, extract variable on `a < b`: `newVar := a < b` and a line
break with a tab inserted before the `if`, and `newVar` in place of
the condition. Id 7, extract every occurrence of `a`: `newVar := a`
before the `if`, and `newVar` at each use of `a` in the body, `a++`
among them. `codeactions-resolve-same` prints `same: 16 lines, the
last is "exit code 0"`. In `codeactions-refused`, id 6, a resolve of
extract function: code 0, `rgopls: resolving code actions with the
fix extract_function is not built yet`.

Expect, in `commands-session`, which runs commands as an editor that
does not resolve edits: id 2, `gopls.lsp` with `command/resolve`,
gives the command back as it came. Id 3, extract variable on `a < b`
without `ResolveEdits`: the server calls `workspace/applyEdit` with
id 1 and the edits of id 6 of `codeactions-resolve`, the session
answers `applied`, and id 3 answers `null`. Id 4, an empty
selection: code 0, `cannot extract: empty selection`. Id 5, split
lines with `ResolveEdits`: the edits as the answer. Id 6, a command
gopls does not have: code 0, `gopls.no_such is not a supported
command`. `commands-same` prints `same: 16 lines, the last is "exit
code 0"`.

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
  `record.sh typedefed`; for implementations `implemented.tsv`,
  `implacross.tsv` and `record.sh implemented`; for renamings
  `renamed.tsv`, `renamedto.tsv`, `renamedx.tsv`, `renamedd.tsv`,
  `renamedg.tsv`, `renamedgx.tsv`, `renamedgu.tsv`, the method and
  package seeds (`renamedm*.tsv`, `renamedp.tsv`) and `record.sh
  renamed`; for code actions `actioned.tsv`, `actionedn.tsv`,
  `actionedt.tsv` and `record.sh actioned`, and for their
  resolution `resolved.tsv`, `resolvedn.tsv` and `record.sh
  resolved`. This drive shows the
  binary.
