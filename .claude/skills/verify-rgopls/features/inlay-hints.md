# Inlay hints

An editor shows hints inside the text with `textDocument/inlayHint`:
the types of declared variables, parameter names, constant values and
more. rgopls answers as gopls v0.24.0 does, with the kinds the setting
`hints` turns on, and in a `go.mod` file the version the build selects
where the file asks for another.

## Sub-features

- Kinds, each turned on by its exact name in `hints`:
  `assignVariableTypes`, `constantValues`, `parameterNames`,
  `rangeVariableTypes`, `compositeLiteralTypes`,
  `compositeLiteralFields` (with edits that add every key),
  `functionTypeParameters` and `ignoredError` (not for `fmt.Print*`,
  `bytes.Buffer` and `strings.Builder` writes, `io.WriteString`,
  `maphash.Hash` writes, or a call with a comment such as `// ignore
  error` on its line).
- The hints of the nodes below the innermost node that holds the
  range; a range inside one spec of a `var` still gives its types. A range whose start is not before its end, in gopls's odd
  reading, asks for the whole file.
- A label over 31 bytes is cut to 28 and `...`.
- `go.mod`: no kind needs to be on.
- No kind on, a file of another kind, or no hints: `null`.

## How to get to it (user POV)

- Inlay hints in an editor, with `"hints"` in the gopls settings.
- A contributor plays a session with `scripts/lsp.sh`, with the
  stand-in `go` command of [Files and folders](./documents.md).

## Driving it with control.sh

Preconditions: the baseline in `README.md`, the reference gopls of
[Language server](./language-server.md), the build and `go` drives of
[Folding ranges](./folding-ranges.md), and the `references-module`
and `references-listing` drives of [References](./references.md).

```sh
V=.claude/skills/verify-rgopls
$C capture "$RUN" inlay-hints-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/inlay-hints.jsonl target/release/rgopls"
$C capture "$RUN" inlay-hints-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/inlay-hints.jsonl target/release/rgopls $HOME/ref/bin/gopls"
```

Expect, in `inlay-hints-session`, over the folder `refs` of
[References](./references.md) with `assignVariableTypes` on:

- Id 2, the whole of `r.go`: one hint, `int` at line 11, character
  4, kind 1, `paddingLeft`.
- Id 3, lines 11 to 12, inside the body of `total`: the same hint.
- Id 4, the line of `Grow`: the range ends past the end of the
  declaration, so the file holds it, and the hint of id 2 comes back.
- Id 5, the whole of `lib/l.go`: `string` after `Name`, line 7,
  character 8, and `int` after `twice`, line 9, character 9.
- Id 6, `go.mod`, which requires nothing: `null`.
- Id 7, lines past the end: an error, `line number 90 out of range
  0-18`.
- Id 8, `lib/l.go` from the end of `twice` past the space, a range
  inside the one spec of the `var`: the `int` hint of id 5 alone.
- Exit code 0.

`inlay-hints-same` prints `same:` and the line count, the last line
`exit code 0`.

## Gotchas

- gopls joins the kinds in the order of a Go map, so with several on
  its answers come in any order; rgopls gives them in a fixed order.
  Keep one kind on in a session that is compared with gopls.
- The recorded proof is the seed sessions of
  `crates/rgopls/src/serve/tests/hinted*.tsv` and the random ones of
  `record.sh hinted`. This drive shows the binary.
