# Selection ranges

An editor widens a selection step by step with
`textDocument/selectionRange`: for each position it sends, rgopls
answers the range of the innermost node of the syntax tree there, with
the range of each node around it as its `parent`, up to the whole
file. It answers as gopls v0.24.0 does, from the syntax alone, for the
text the editor has or else the file on disk.

## Sub-features

- Each position gets a chain of ranges from Go's
  `astutil.PathEnclosingInterval`: a position on a keyword or bracket
  belongs to its node, a function's type comes between the function
  and its parameter list.
- Positions are counted in UTF-16 units. The first position that is
  not in the file makes the answer an error with code 0 and Go's
  words, such as `column is beyond end of line`.
- No positions, a `null` list or none at all is the answer `[]`.
- A file that is no Go file is an error with code 0, `SelectionRange
  not supported for file of type go.mod`, with gopls's name of the
  kind, `tmpl` for an extension in `templateExtensions`.
- A file with a syntax error is answered from the tree that gopls's
  repair makes of it: a missing `}` is added, a `defer x.` gets a made-up
  selector, and so on. A file that the repair still changes in its
  tenth round is refused with code 0, `rgopls: selection ranges in a
  file that gopls changes ten times are not built yet`.
- An answer more than 10,000 levels deep is not sent, as in gopls,
  and a log message of type 1 says why.
- A session without a view answers code 0, `no views`, and after
  `shutdown` it is `session is shut down`.

## How to get to it (user POV)

- An editor's "expand selection" command in a Go file.
- A contributor plays a session with `scripts/lsp.sh`, with the
  stand-in `go` command of [Files and folders](./documents.md), as in
  [Folding ranges](./folding-ranges.md).

## Driving it with control.sh

Preconditions: the baseline in `README.md`, the reference gopls of
[Language server](./language-server.md), and the build, `go` and
module drives of [Folding ranges](./folding-ranges.md), whose files
this session reads.

```sh
V=.claude/skills/verify-rgopls
$C capture "$RUN" selection-ranges -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/selection.jsonl target/release/rgopls"
$C capture "$RUN" selection-ranges-same -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/selection.jsonl target/release/rgopls $HOME/ref/bin/gopls"
```

Expect, in `selection-ranges`, by the ids of the session:

- Id 1, before `initialize`: `{"code":0,"message":"no views"}`.
- Id 3, the file on disk at two places: two chains, the first from
  `5:1`-`7:2` (the call) through the function body and declaration
  to the file `0:0`-`8:1`, the second the file alone.
- Id 4, the open text with a character of two UTF-16 units: `2:8`-
  `2:16`, `2:4`-`2:16`, `2:0`-`2:16`, `0:0`-`2:16`.
- Id 5: code 0, `column is beyond end of line`.
- Id 6: `"result":[]`.
- Id 7: code 0, `SelectionRange not supported for file of type
  go.mod`.
- Id 8, the text `func H() {` without its `}`, on the parentheses:
  `2:6`-`2:8`, `2:0`-`2:8` (the function's type), `2:0`-`2:10` (the
  declaration, whose body gopls's repair closes), `0:0`-`2:10`.
- Id 10, after `shutdown`: code 0, `session is shut down`.
- Exit code 0.

`selection-ranges-same` prints `same: 20 lines, the last is "exit code
0"` and exits 0.

## Gotchas

- The session sets `diagnosticsDelay` to an hour: gopls diagnoses the
  open file after a second, and a fast run ends before that while a
  slow one does not, which `lsp-same.sh` would show as a difference.
- The recorded proof is in `crates/rgopls/src/golang/CLAUDE.md` and
  `crates/rgopls/src/serve/CLAUDE.md`; these drives show the binary.
