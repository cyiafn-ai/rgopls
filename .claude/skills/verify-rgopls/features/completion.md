# Completion

What an editor lists as the user types is `textDocument/completion`.
rgopls answers it as gopls v0.24.0 does for a Go file whose package it
checks: the names in scope, the fields and methods after a dot, the
members of an imported package, keywords, labels, the statements gopls
offers, and names below other names (deep completion), ranked and
written as gopls writes them. What it does not build yet is refused by
name.

## Sub-features

- The answer is `{"isIncomplete":B,"items":[...]}`. `B` is true with
  deep completion or the fuzzy matcher. Each item has `label`, `kind`,
  `detail`, `sortText` (its place, five digits), `filterText`,
  `insertTextFormat` and a `textEdit` over the name around the place;
  the first item has `"preselect":true`.
- An editor with `snippetSupport` gets snippets: a call is
  `Count(${1:})`, with `usePlaceholders` the names of its parameters.
  With `insertReplaceSupport` the edit has `insert` and `replace`
  ranges; with `labelDetailsSupport` the item has `labelDetails`; the
  editor's first `documentationFormat` decides the documentation, the
  doc comment of what the item names; `tagSupport` or
  `deprecatedSupport` mark a deprecated object.
- The settings `deepCompletion`, `matcher`, `usePlaceholders`,
  `completionDocumentation`, `completeFunctionCalls`, `hoverKind` and
  `completionBudget` change the list as they do in gopls.
- A name whose type is invalid is listed with the type it was declared
  with as its detail, empty where it has none.
- A position outside the file answers no items after a log message of
  type 1, `no completions found: line number L out of range 0-N`, with
  `\n\tposition=L:C`. A file that is neither open nor on disk answers
  no items after `no completions found: getting file <URI> for
  Completion: no package metadata for file <URI> (package
  completions: stat <path>: no such file or directory)`.
- A session without a view answers code 0, `no views`, and after
  `shutdown` it is `session is shut down`.
- With `completeUnimported` (on by default) and a prefix typed, the
  packages the file does not import are listed by name (`"kind":9`,
  the quoted path as `detail` and as the `description` of
  `labelDetails`), five at most, those of the view first, then those
  of Go's library; each carries `additionalTextEdits` that add its
  import as goimports would. The first such completion of a view runs
  `go env -json` with goimports' twelve variables, as gopls does.
- After `name.` where `name` is no package of the file, the members of
  the package of that name are listed: from a package of the view the
  package imports, Go's library, another package of the view, or one
  a file imports by that name, the first that has a match. Each has
  `"detail":"func (from \"strings\")"`, the signature and path as
  `labelDetails`, a call snippet where it has parameters, and the
  edits that import it.
- Refused with code 0, `rgopls: ... is not built yet`: packages that
  only a scan of `GOPATH`, the module cache or a vendor directory
  would find, members that only the module cache's index has,
  literals of a type where an editor takes snippets,
  postfix snippets, field names in struct literals, import paths,
  comments, package names and package clauses, test function names,
  fuzz targets, generic calls whose type arguments come from the
  expected result, `go.work` and template files.

## How to get to it (user POV)

- An editor asks as the user types, or on its completion key.
- A contributor plays a session with `scripts/lsp.sh`, with the
  stand-in `go` command of [Files and folders](./documents.md), whose
  file `listing` names the package of the folder.

## Driving it with control.sh

Preconditions: the baseline in `README.md`, the reference gopls of
[Language server](./language-server.md), and the build and `go`
drives of [Folding ranges](./folding-ranges.md).

```sh
V=.claude/skills/verify-rgopls
$C capture "$RUN" completion-module -- sh -c 'mkdir -p /tmp/verify-rgopls/typed && printf "module example.com/typed\n\ngo 1.27\n" > /tmp/verify-rgopls/typed/go.mod && printf "package typed\n" > /tmp/verify-rgopls/typed/h.go'
$C capture "$RUN" completion-listing -- sh -c "printf '{\"ImportPath\":\"example.com/typed\",\"Name\":\"typed\",\"Dir\":\"/tmp/verify-rgopls/typed\",\"GoFiles\":[\"h.go\"],\"CompiledGoFiles\":[\"h.go\"],\"Module\":{\"Path\":\"example.com/typed\",\"Main\":true,\"Dir\":\"/tmp/verify-rgopls/typed\",\"GoMod\":\"/tmp/verify-rgopls/typed/go.mod\",\"GoVersion\":\"1.27\"}}\n' > target/verify-answers/listing"
$C capture "$RUN" completion-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/completion.jsonl target/release/rgopls"
$C capture "$RUN" completion-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/completion.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" completion-unimported -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/completion-unimported.jsonl target/release/rgopls"
$C capture "$RUN" completion-unimported-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/completion-unimported.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" completion-members -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/completion-members.jsonl target/release/rgopls"
$C capture "$RUN" completion-members-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/completion-members.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" completion-clear -- sh -c ': > target/verify-answers/listing'
```

Expect, in `completion-session`, by the ids of the session, whose open
file has `to` alone on line 10 and `return total + p.` on line 11:

- Id 1, before `initialize`: `{"code":0,"message":"no views"}`.
- Id 3, after `to`: one item, `total`, `"kind":6`, `"detail":"int"`,
  its edit over `10:1`-`10:3`.
- Id 4, after `p.`: `X` and `Y` (`"kind":5`) and `Sum` (`"kind":2`)
  with `"newText":"Sum()"` and the documentation `Sum adds.\n` as
  Markdown.
- Id 5, at the start of line 9: `n`, `total`, `Count` with the
  snippet `Count(${1:})`, `Point`, then the universe.
- Id 6, line 40, and id 7, a file that is not there: no items, after
  the log messages of type 1 above.
- Id 9, after `shutdown`: code 0, `session is shut down`.
- Exit code 0.

`completion-same` prints `same: 18 lines, the last is "exit code 0"`.

In `completion-unimported`, the same file with `str` on line 10 and
`completeUnimported` on: id 3 lists `string`, then `strconv`,
`strings` and `structs` with `"kind":9` and an
`additionalTextEdits` entry that puts `\nimport "strconv"\n` after
the package clause. `completion-unimported-same` prints `same: 10
lines, the last is "exit code 0"`.

In `completion-members`, the same file with `strings.TL` on line 10:
id 3 lists `ToLower`, `ToLowerSpecial`, `TrimLeft`, ... with
`"kind":3`, snippets such as `ToLower(${1:})` and an
`additionalTextEdits` entry that adds `import "strings"`.
`completion-members-same` prints `same: 10 lines, the last is "exit
code 0"`.

## Gotchas

- The session sets `completionBudget` to `0s`: with gopls's default
  of 100 ms, deep completion stops where time runs out, and two runs
  of gopls differ. It sets `completeUnimported` false;
  `completion-unimported.jsonl` sets it true.
- Where more packages of Go's library match than gopls offers, gopls
  picks in the order of a Go map and two runs differ; rgopls takes
  them in the order of their paths. Drive a prefix that matches five
  or fewer, as `str` does.
- The stand-in `go` lists one package and nothing of Go's own
  library, so the file imports nothing.
- The recorded proof is the seed sessions of
  `crates/rgopls/src/serve/tests/completed*.tsv` and the random ones
  of `record.sh completed`; the marker tests listed in
  `crates/rgopls/passing.txt` hold the rest. This drive shows the
  binary.
