# Formatting

An editor's "format document", and format on save, comes from
`textDocument/formatting`. rgopls answers it as gopls v0.24.0 does:
the edits that turn the text the editor has, or else the file on disk,
into what gofmt prints for a Go file and what Go's `modfile` prints
for a `go.mod` or `go.work` file.

## Sub-features

- A Go file gets the edits to its gofmt form: imports sorted, spaces
  where gofmt wants tabs, extra spaces taken out. The edits are those
  of gopls's own diff, so an editor sees the same changes as with
  gopls, in UTF-16 positions.
- A Go file with a syntax error answers code 0 with Go's text for the
  error, such as `5:1: expected operand, found '}'`. A file without a
  package clause is formatted as a list of declarations, as gofmt does.
- A `go.mod` or `go.work` file gets the edits to Go's form of it, and
  one that does not parse answers code 0 with Go's error, such as
  `<path>:2: unknown directive: foo`.
- A file of any other kind answers `null`. A file that cannot be read
  answers code 0 with Go's error.
- With the setting `gofumpt`, a Go file without errors answers code 0,
  `rgopls: formatting with gofumpt is not built yet`. A broken file is
  formatted with gofmt, as gopls does.
- A session without a view answers code 0, `no views`, and after
  `shutdown` it is `session is shut down`.

## How to get to it (user POV)

- "Format document", or saving a Go file in an editor that formats on
  save.
- A contributor plays a session with `scripts/lsp.sh`, with the
  stand-in `go` command of [Files and folders](./documents.md), as in
  [Folding ranges](./folding-ranges.md).

## Driving it with control.sh

Preconditions: the baseline in `README.md`, the reference gopls of
[Language server](./language-server.md), and the build, `go` and
module drives of [Folding ranges](./folding-ranges.md), whose files
these sessions read.

```sh
V=.claude/skills/verify-rgopls
$C capture "$RUN" formatting-text -- sh -c 'printf "hello\n" > /tmp/verify-rgopls/fold/f.txt'
$C capture "$RUN" formatting-session -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/format.jsonl target/release/rgopls"
$C capture "$RUN" formatting-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/format.jsonl target/release/rgopls $HOME/ref/bin/gopls"
```

Expect, in `formatting-session`, by the ids of the session:

- Id 1, before `initialize`: `{"code":0,"message":"no views"}`.
- Id 3, the file on disk, which gofmt leaves alone: `"result":[]`.
- Id 4, the messy open file: seven edits, `fmt` at `3:2`-`3:4` and
  `os` at `4:2`-`4:5` for the sorted imports, four that take out
  single spaces on line 7, and `\t` in place of the two spaces at
  `8:0`-`8:2`.
- Id 5, the broken file: code 0, `5:1: expected operand, found '}'`.
- Id 6, the open `go.mod`: one edit at `0:6`-`0:8` with an empty
  `newText`.
- Id 7, a file that is not there: code 0, `stat
  /tmp/verify-rgopls/fold/none.go: no such file or directory`.
- Id 8, the text file: `"result":null`.
- Id 10, after `shutdown`: code 0, `session is shut down`.
- Exit code 0.

The `same` drive prints `same: 22 lines, the last is "exit code 0"`
and exits 0.

## Gotchas

- The session sets `diagnosticsDelay` to an hour, as the other
  sessions about a file do, so that a slow run sees no diagnosis.
- Go's diff counts a byte that is not UTF-8 as three, so the edits of
  a `go.mod` with such a byte are off as gopls's are. The recorded
  proof is in `crates/rgopls/src/serve/CLAUDE.md` and
  `crates/godiff/CLAUDE.md`; this drive shows the binary.
