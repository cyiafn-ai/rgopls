# Semantic tokens

An editor colours Go code by kind with `textDocument/semanticTokens/full`
and `textDocument/semanticTokens/range`. rgopls answers them as gopls
v0.24.0 does for a Go file whose package it checks: the tokens of the
file in gopls's legend, five numbers each, with a `resultId` that is the
time of the answer.

## Sub-features

- The whole file, or the tokens of a range of it. A token is the line
  and the start relative to the token before it, the length in UTF-16,
  the kind as an index into gopls's legend and the modifiers as bits.
- Keywords, names with the kind and modifiers of what they name,
  strings, numbers, operators, labels, comments, the doc links and the
  URLs of comments, and the verbs of a format string.
- The editor's legend in `capabilities.textDocument.semanticTokens`
  turns kinds and modifiers off: gopls leaves out a token whose kind
  the editor does not list, and the modifiers it does not list.
- The setting `semanticTokens` is off by default. Off, and for a file
  that is neither Go nor a template, the answer is `{"data":[]}`.
- `noSemanticString` and `noSemanticNumber` leave out strings and
  numbers.
- A range over 100,000 bytes answers code 0, `semantic tokens: range
  PATH too large (N > 100000)`.
- A template file answers code 0, `rgopls: semantic tokens in
  template files are not built yet`, and a package rgopls does not
  check yet `rgopls: checking the types of packages is not built
  yet`.

## How to get to it (user POV)

- An editor that colours by semantic tokens, with gopls's setting
  `semanticTokens` on.
- A contributor plays a session with `scripts/lsp.sh`, with the
  stand-in `go` command of [Files and folders](./documents.md).

## Driving it with control.sh

Preconditions: the baseline in `README.md`, the reference gopls of
[Language server](./language-server.md), the build and `go` drives of
[Folding ranges](./folding-ranges.md), and the `references-module`
and `references-listing` drives of [References](./references.md).

```sh
V=.claude/skills/verify-rgopls
$C capture "$RUN" semantic-tokens-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/semantic.jsonl target/release/rgopls"
$C capture "$RUN" semantic-tokens-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/semantic.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" semantic-tokens-off -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/semantic-off.jsonl target/release/rgopls"
$C capture "$RUN" semantic-tokens-same-off -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/semantic-off.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" semantic-tokens-clear -- sh -c ': > target/verify-answers/listing'
```

Expect, in `semantic-tokens-session`, whose session turns the setting
on, gives gopls's own legend and opens `r.go` with a doc link
`[lib.Step]` on line 4, a sum of `t.Size + lib.Step + len(lib.Name) +
0x10` on line 13 and a URL in a comment on line 15:

- Id 2, the whole file: a `resultId` that is a time such as
  `2026-12-18 14:18:44.249163553 +0000 UTC`, and `data` that starts
  `0,0,7,9,0`, the keyword `package`, then `0,8,4,0,0`, the name of
  the package. On line 4 the comment is cut around the link: `lib` is
  a namespace and `Step` a variable with the modifiers `readonly` and
  `number`. On line 13, `len` is a function with `defaultLibrary`,
  `lib.Name` a variable with `static` and `string`, and `0x10` a
  number. On line 15 the URL `https://go.dev` stays in a comment
  token of 17 characters.
- Id 3, lines 10 to 12: the same tokens as id 2 for those lines,
  with the first token's line counted from 0, so `data` starts
  `10,0,4,9,0`.
- Id 4, `lib/l.go`, a file on disk: its tokens, among them the
  declaration of `Step` on line 4 as a variable with `definition`,
  `readonly` and `number`.
- Id 5, a text file: `{"data":[]}`.
- Exit code 0.

`semantic-tokens-same` prints `same: 13 lines, the last is "exit code
0"`.

Expect, in `semantic-tokens-off`, with the setting left off: for id 2
`{"data":[]}`. `semantic-tokens-same-off` prints `same: 10 lines, the
last is "exit code 0"`.

## Gotchas

- The kinds are indexes into gopls's legend, never into the editor's:
  the editor's legend only turns kinds off. Decode `data` with the
  legend of `initialize`'s answer.
- `lsp-same.sh` masks the `resultId`, which is the time of the answer
  and differs on every run.
- A case clause of a type switch makes gopls call an unknown name a
  variable whatever it is; rgopls does the same.
- The recorded proof is the seed sessions of
  `crates/rgopls/src/serve/tests/tokened.tsv` and `tokenedt.tsv` and
  the random ones of `record.sh tokened`. This drive shows the binary.
