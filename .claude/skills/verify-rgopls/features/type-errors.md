# Type errors

The red squiggles of an editor come from
`textDocument/publishDiagnostics`. For a package that the `go` command
lists in a folder, rgopls checks the types as gopls v0.24.0 does and
tells the editor what the Go compiler would say of each file, for the
files on disk when the folder is opened and for the text the editor
has after every change.

## Sub-features

- Every file of a package the folder works on gets its errors of
  types: severity 1, source `compiler`, the name of the error as
  `code` with a link to its documentation as `codeDescription`, and
  positions in UTF-16. A file without errors gets an empty list once
  it had some.
- `declared and not used` and an unused import carry the tag 1, which
  an editor shows faded.
- An error with a second place, such as a name declared twice, names
  the other place in `relatedInformation`, and each place gets a
  diagnostic of its own.
- A file with a syntax error gets that error alone, with the source
  `syntax`. The other files of its package keep their errors of
  types.
- After a change the package of the changed file is told first, and
  then every package of the folder again.
- A package that declares generic types and generic aliases and
  gives them type arguments is checked like any other: a type argument that does not
  satisfy its constraint is an error.
- A function with type parameters is checked where it is declared:
  an operator that not every type of a type parameter's type set has
  is an error.
- A call of a generic function is checked with its type arguments
  inferred from the arguments or given, and a generic function value
  with its type arguments inferred from the function type it is
  assigned to: a type argument that does not satisfy its constraint
  and one that cannot be inferred are errors.
- A method of a generic type, whose receiver has type arguments, is
  checked with the type parameters its receiver declares, and its
  instances have it: a receiver that declares too many or too few
  type parameters is an error.
- A method with type parameters of its own (Go 1.27) is checked with
  them, in calls with type arguments inferred or given and as a
  method value or expression: too many type arguments is an error.
- A package that imports `C` or has an interface of more than twelve
  methods two of which share a name, one that
  imports such a package, and one whose file cannot be read are not
  checked: rgopls logs a message of type 1 `rgopls: checking the
  types of packages is not built yet` once a diagnosis and says
  nothing of their types.
- gopls adds what its analyzers find, such as `unreachable code`.
  rgopls does not run them and says nothing of that.
- gopls runs `go mod tidy` and tells what it would change. rgopls
  does not, and logs a message of type 1 `rgopls: tidying go.mod
  files is not built yet` when the `go.mod` requires a module or a
  package imports one that is missing.

## How to get to it (user POV)

- An editor opens a folder with a `go.mod` and shows the errors in the
  "Problems" list and in each file as the user types.
- A contributor plays a session with `scripts/lsp.sh`, with the
  stand-in `go` command of [Files and folders](./documents.md), whose
  file `listing` names the package of the folder.

## Driving it with control.sh

Preconditions: the baseline in `README.md`, the reference gopls of
[Language server](./language-server.md), and the build and `go`
drives of [Folding ranges](./folding-ranges.md).

```sh
V=.claude/skills/verify-rgopls
$C capture "$RUN" type-errors-module -- sh -c 'mkdir -p /tmp/verify-rgopls/typed && printf "module example.com/typed\n\ngo 1.27\n" > /tmp/verify-rgopls/typed/go.mod && printf "package typed\n\nvar A int = \"a\"\n" > /tmp/verify-rgopls/typed/a.go'
$C capture "$RUN" type-errors-listing -- sh -c "printf '{\"ImportPath\":\"example.com/typed\",\"Name\":\"typed\",\"Dir\":\"/tmp/verify-rgopls/typed\",\"GoFiles\":[\"a.go\"],\"CompiledGoFiles\":[\"a.go\"],\"Module\":{\"Path\":\"example.com/typed\",\"Main\":true,\"Dir\":\"/tmp/verify-rgopls/typed\",\"GoMod\":\"/tmp/verify-rgopls/typed/go.mod\",\"GoVersion\":\"1.27\"}}\n' > target/verify-answers/listing"
$C capture "$RUN" type-errors-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/typed.jsonl target/release/rgopls"
$C capture "$RUN" type-errors-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/typed.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" type-errors-same-disk -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/typed-disk.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" type-errors-generic-type -- sh -c 'printf "package typed\n\ntype L[T any] struct{ items []T }\n\nvar A int = \"a\"\n" > /tmp/verify-rgopls/typed/a.go'
$C capture "$RUN" type-errors-generic-checked -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/typed-disk.jsonl target/release/rgopls"
$C capture "$RUN" type-errors-same-generic -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/typed-disk.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" type-errors-instance -- sh -c 'printf "package typed\n\ntype L[T comparable] struct{ items []T }\n\nvar A L[int]\n\nvar B L[[]int]\n" > /tmp/verify-rgopls/typed/a.go'
$C capture "$RUN" type-errors-instance-checked -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/typed-disk.jsonl target/release/rgopls"
$C capture "$RUN" type-errors-same-instance -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/typed-disk.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" type-errors-alias -- sh -c 'printf "package typed\n\ntype M[K comparable, V any] = map[K]V\n\nvar A M[string, int] = map[string]int{}\n\nvar B M[[]int, int]\n\nvar C M[int]\n" > /tmp/verify-rgopls/typed/a.go'
$C capture "$RUN" type-errors-alias-checked -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/typed-disk.jsonl target/release/rgopls"
$C capture "$RUN" type-errors-same-alias -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/typed-disk.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" type-errors-func -- sh -c 'printf "package typed\n\nfunc G[T ~int | ~string](t T) T { return t - t }\n" > /tmp/verify-rgopls/typed/a.go'
$C capture "$RUN" type-errors-func-checked -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/typed-disk.jsonl target/release/rgopls"
$C capture "$RUN" type-errors-same-func -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/typed-disk.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" type-errors-call -- sh -c 'printf "package typed\n\nfunc G[T ~int](t T) T { return t }\n\nvar A = G(\"a\")\n\nvar B func(int8) int8 = G\n\nfunc N[T any]() T { var t T; return t }\n\nvar C = N()\n" > /tmp/verify-rgopls/typed/a.go'
$C capture "$RUN" type-errors-call-checked -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/typed-disk.jsonl target/release/rgopls"
$C capture "$RUN" type-errors-same-call -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/typed-disk.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" type-errors-recv -- sh -c 'printf "package typed\n\ntype L[T any] struct{ x T }\n\nfunc (l L[T]) Get() T { return l.x }\n\nvar A string = L[int]{}.Get()\n\nfunc (L[T, U]) m() {}\n" > /tmp/verify-rgopls/typed/a.go'
$C capture "$RUN" type-errors-recv-checked -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/typed-disk.jsonl target/release/rgopls"
$C capture "$RUN" type-errors-same-recv -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/typed-disk.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" type-errors-method -- sh -c 'printf "package typed\n\ntype L struct{}\n\nfunc (L) Map[T any](x T) []T { return []T{x} }\n\nvar A []string = L{}.Map(1)\n\nvar B = L{}.Map[int, int]\n" > /tmp/verify-rgopls/typed/a.go'
$C capture "$RUN" type-errors-method-checked -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/typed-disk.jsonl target/release/rgopls"
$C capture "$RUN" type-errors-same-method -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/typed-disk.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" type-errors-generic -- sh -c 'printf "package typed\n\ntype I interface{ m0(); m1(); m2(); m3(); m4(); m5(); m6(); m7(); m8(); m9(); m10(); m11(); m0() }\n" > /tmp/verify-rgopls/typed/a.go'
$C capture "$RUN" type-errors-unchecked -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/typed-disk.jsonl target/release/rgopls"
$C capture "$RUN" type-errors-clear -- sh -c ': > target/verify-answers/listing'
```

Expect, in `type-errors-session`, exit code 0 and 11 lines. The four
`textDocument/publishDiagnostics` are all for
`file:///tmp/verify-rgopls/typed/a.go`:

- Without a version, the file on disk: one diagnostic at `2:12`-`2:15`,
  `"code":"IncompatibleAssign"`, `"source":"compiler"`, `cannot use
  \"a\" (untyped string constant) as int value in variable
  declaration`, with `"codeDescription":{"href":"https://pkg.go.dev/golang.org/x/tools/internal/typesinternal#IncompatibleAssign"}`.
- Version 1, the opened text: five diagnostics. `A redeclared in this
  block (see details)` at `2:4`-`2:5` with a related place at `4:4`,
  `undefined: B` at `2:20`-`2:21` (behind `é😀`, which is three UTF-16
  units), `A redeclared in this block` at `4:4`-`4:5` with the related
  place `2:4` and `other declaration of A`, `declared and not used: x`
  at `7:1`-`7:2` with `"code":"UnusedVar"` and `"tags":[1]`, and
  `undefined: undefined` at `8:8`-`8:17`.
- Version 2, the mended text: `"diagnostics":[]`.
- Version 3, a text that does not parse: one diagnostic at
  `6:0`-`6:0`, `"source":"syntax"`, `expected operand, found '}'`, and
  no code.
- No log message of type 1.

`type-errors-same` prints `same: 12 lines, the last is "exit code 0"`
and `type-errors-same-disk` prints `same: 9 lines, the last is "exit
code 0"`. Both exit 0.

Expect, in `type-errors-generic-checked`, exit code 0 and one
`textDocument/publishDiagnostics` for
`file:///tmp/verify-rgopls/typed/a.go` with one diagnostic at
`4:12`-`4:15`, `"code":"IncompatibleAssign"`, and no log message of
type 1: the generic type `L` does not keep the package from being
checked. `type-errors-same-generic` prints `same: 9 lines, the last
is "exit code 0"` and exits 0.

Expect, in `type-errors-instance-checked`, exit code 0 and one
`textDocument/publishDiagnostics` for
`file:///tmp/verify-rgopls/typed/a.go` with one diagnostic at
`6:8`-`6:8`, `"code":"InvalidTypeArg"`, `[]int does not satisfy
comparable`, and no log message of type 1: `L[int]` is checked and
`L[[]int]` is refused. `type-errors-same-instance` prints `same: 9
lines, the last is "exit code 0"` and exits 0.

Expect, in `type-errors-alias-checked`, exit code 0 and one
`textDocument/publishDiagnostics` for
`file:///tmp/verify-rgopls/typed/a.go` with two diagnostics and no
log message of type 1: at `6:8`-`6:8` `"code":"InvalidTypeArg"`,
`[]int does not satisfy comparable`, and at `8:6`-`8:7`
`"code":"WrongTypeArgCount"`, `not enough type arguments for type
M: have 1, want 2`. `M[string, int]` is the map type it stands for.
`type-errors-same-alias` prints `same: 9 lines, the last is "exit
code 0"` and exits 0.

Expect, in `type-errors-func-checked`, exit code 0 and one
`textDocument/publishDiagnostics` for
`file:///tmp/verify-rgopls/typed/a.go` with one diagnostic at
`2:41`-`2:42`, `"code":"UndefinedOp"`, `invalid operation: operator
- not defined on t (variable of type T constrained by ~int |
~string)`, and no log message of type 1: the body of the generic
function is checked. `type-errors-same-func` prints `same: 9 lines,
the last is "exit code 0"` and exits 0.

Expect, in `type-errors-call-checked`, exit code 0 and one
`textDocument/publishDiagnostics` for
`file:///tmp/verify-rgopls/typed/a.go` with three diagnostics and no
log message of type 1: at `4:8`-`4:9` `"code":"InvalidTypeArg"`,
`string does not satisfy ~int (string missing in ~int)` (the type
argument inferred from `"a"`), at `6:24`-`6:25`
`"code":"CannotInferTypeArgs"`, `T (type int8) does not satisfy ~int`
(inferred from the type of `B`), and at `10:8`-`10:11`
`"code":"CannotInferTypeArgs"`, `in call to N, cannot infer T
(declared at /tmp/verify-rgopls/typed/a.go:9:8)`.
`type-errors-same-call` prints `same: 9 lines, the last is "exit code
0"` and exits 0.

Expect, in `type-errors-recv-checked`, exit code 0 and one
`textDocument/publishDiagnostics` for
`file:///tmp/verify-rgopls/typed/a.go` with two diagnostics and no
log message of type 1: the type of `L[int]{}.Get()` is `int`, which
is refused for a `string` (`"code":"IncompatibleAssign"`), and
`L[T, U]` declares one type parameter too many
(`"code":"BadRecv"`, `receiver declares 2 type parameters, but
receiver base type declares 1`). `type-errors-same-recv` prints
`same: 9 lines, the last is "exit code 0"` and exits 0.

Expect, in `type-errors-unchecked`, exit code 0 and 8 lines: after the
log message `go/packages.Load #1` comes the log message of type 1
`rgopls: checking the types of packages is not built yet`, and no
`textDocument/publishDiagnostics`. gopls checks the package there, so
there is no `same` drive.

## Gotchas

- The stand-in `go` lists one package and nothing of Go's own library,
  so the texts import nothing. A real Go lists the library too, and
  much of it is checked now that methods of generic types are
  (`sync/atomic`'s `Pointer[T]`, for one).
- The texts keep clear of what gopls's analyzers speak of. A variable
  that is assigned the result of a call and not used, or code after
  an endless loop, differs from gopls: see
  `crates/rgopls/src/serve/CLAUDE.md`, "Differences from gopls".
- gopls sorts diagnostics at one place with one message by nothing
  else, so two such come in either order from run to run. The
  session has none.
- gopls asks the stand-in to tidy the module after every diagnosis,
  and the stand-in answers with nothing. A stand-in that fails there
  makes gopls log `tidy: diagnosing <go.mod>: err: ...`, which rgopls
  does not.
- On a busy machine gopls can read the opened text before it has
  told the file on disk, and then leaves the diagnostics without a
  version out: `type-errors-same` printed `different` once in five
  runs on 2026-12-13, right after a build, and again the first
  time while a recording ran. Run it again.
- The recorded proof is the seed sessions of
  `crates/rgopls/src/serve/tests/typed.tsv` and the random ones of
  `record.sh typed`. This drive shows the binary.
