# Highlights

When the cursor rests on a name, an editor marks its other uses with
`textDocument/documentHighlight`. rgopls answers it as gopls v0.24.0
does for a Go file whose package it checks: the places to mark, each
with a kind, 1 for text, 2 for a read and 3 for a write.

## Sub-features

- On a name: every use of what it names in the file. For a variable
  the assignments are writes and the other uses reads, but for its
  place in a parameter list, which is text. Uses of a function, a
  type or a constant are text.
- On `return` or `func`: the function's `func` and every `return`
  of it. On a result type or one result of a `return`: that result
  in the result list and in every `return`. On `for`, or a `break`
  or `continue` of a loop: the `for` and the branches of the loop.
  On `switch` or a `break` of one: the `switch` and its breaks. A
  `break` or `continue` with a label means the labelled statement.
- On an import path: the import and every use of the package.
- In the format string of a call such as `logf("%d of %d", a, b)`: on
  a verb, the verb as a write and its argument as a read; on an
  argument, the same pair.
- A request may give a `range` in place of the `position`. A position
  outside the range answers code 0, `position L:C is outside the
  provided range L:C-L:C.`.
- A place outside the file, or a file without a package, answers
  `null` after a log message of type 1 that starts `no highlight: `.
  A file that is not Go answers `null`.
- A session without a view answers code 0, `no views`, and after
  `shutdown` it is `session is shut down`.
- A file of a package that rgopls does not check yet answers code 0,
  `rgopls: checking the types of packages is not built yet`. An
  assembly file answers `rgopls: highlights in assembly files are not
  built yet`, and a template file `rgopls: highlights in template
  files are not built yet`.

## How to get to it (user POV)

- The cursor on a name, a keyword or a format verb in an editor.
- A contributor plays a session with `scripts/lsp.sh`, with the
  stand-in `go` command of [Files and folders](./documents.md), whose
  file `listing` names the package of the folder.

## Driving it with control.sh

Preconditions: the baseline in `README.md`, the reference gopls of
[Language server](./language-server.md), and the build and `go`
drives of [Folding ranges](./folding-ranges.md).

```sh
V=.claude/skills/verify-rgopls
$C capture "$RUN" highlights-module -- sh -c 'mkdir -p /tmp/verify-rgopls/typed && printf "module example.com/typed\n\ngo 1.27\n" > /tmp/verify-rgopls/typed/go.mod && printf "package typed\n\nfunc Count(n int) int {\n\treturn n\n}\n\nvar Two = Count(2)\n" > /tmp/verify-rgopls/typed/h.go'
$C capture "$RUN" highlights-listing -- sh -c "printf '{\"ImportPath\":\"example.com/typed\",\"Name\":\"typed\",\"Dir\":\"/tmp/verify-rgopls/typed\",\"GoFiles\":[\"h.go\"],\"CompiledGoFiles\":[\"h.go\"],\"Module\":{\"Path\":\"example.com/typed\",\"Main\":true,\"Dir\":\"/tmp/verify-rgopls/typed\",\"GoMod\":\"/tmp/verify-rgopls/typed/go.mod\",\"GoVersion\":\"1.27\"}}\n' > target/verify-answers/listing"
$C capture "$RUN" highlights-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/highlight.jsonl target/release/rgopls"
$C capture "$RUN" highlights-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/highlight.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" highlights-disk -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/highlight-disk.jsonl target/release/rgopls"
$C capture "$RUN" highlights-same-disk -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/highlight-disk.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" highlights-generic -- sh -c 'printf "package typed\n\nfunc Count[T any](n T) T {\n\treturn n\n}\n" > /tmp/verify-rgopls/typed/h.go'
$C capture "$RUN" highlights-unchecked -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/highlight-disk.jsonl target/release/rgopls"
$C capture "$RUN" highlights-clear -- sh -c ': > target/verify-answers/listing'
```

Expect, in `highlights-session`, by the ids of the session, whose
open file has `total := 0` on line 5, a loop on line 6 and
`logf("%d of %d é😀", total, n)` on line 9:

- Id 1, before `initialize`: `{"code":0,"message":"no views"}`.
- Id 3, on `total`: four places, `5:1`-`5:6` and `7:2`-`7:7` with
  `"kind":3`, `9:22`-`9:27` and `10:8`-`10:13` with `"kind":2`.
- Id 4, on `return`: `4:0`-`4:4`, the `func`, and `10:1`-`10:13`,
  the statement, both `"kind":1`.
- Id 5, on the first `%d`: `9:7`-`9:9` with `"kind":3` and its
  argument `9:22`-`9:27` with `"kind":2`.
- Id 6, on the argument `n`, behind `é😀`, which is three UTF-16
  units: `4:11`-`4:12` with `"kind":1`, `6:17`-`6:18` and
  `9:29`-`9:30` with `"kind":2`, and its verb `9:13`-`9:15` with
  `"kind":3`.
- Id 7, the range of `for`: `6:1`-`6:4` with `"kind":1`.
- Id 8: code 0, `position 5:2 is outside the provided range
  6:0-6:3.`.
- Id 9, line 40: `"result":null`, and a log message of type 1 `no
  highlight: line number 40 out of range 0-13`.
- Id 10, the `go.mod`: `"result":null`.
- Id 11, a file that is not there: `"result":null`, and a log message
  of type 1 `no highlight: getting package for Highlight: no package
  metadata for file file:///tmp/verify-rgopls/typed/none.go`.
- Id 13, after `shutdown`: code 0, `session is shut down`.
- Exit code 0.

`highlights-same` prints `same: 22 lines, the last is "exit code 0"`.

Expect, in `highlights-disk`, for id 2, on `Count` in the file on
disk: `2:5`-`2:10` and `6:10`-`6:15`, both `"kind":1`.
`highlights-same-disk` prints `same: 9 lines, the last is "exit code
0"`.

Expect, in `highlights-unchecked`, for id 2: code 0, `rgopls:
checking the types of packages is not built yet`. gopls highlights
there, so there is no `same` drive.

## Gotchas

- gopls writes the highlights of an answer in the order of a Go map,
  which changes from run to run. rgopls writes them in the order of
  the text, and `lsp-same.sh` sorts both before it compares.
- The stand-in `go` lists one package and nothing of Go's own
  library, so the texts import nothing and the format call is to a
  function of the file. A real Go lists the library too, much of
  which has generic functions, so a package that imports it is not
  checked yet and answers the refusal.
- The sessions set `diagnosticsDelay` to an hour, as the other
  sessions about a file do, so that a slow run sees no diagnosis
  after a change.
- The recorded proof is the seed sessions of
  `crates/rgopls/src/serve/tests/highlit.tsv`, the seed files of
  `crates/rgopls/src/golang/highlight.tsv` and the random ones of
  `record.sh highlit` and `record.sh highlight`. This drive shows the
  binary.
