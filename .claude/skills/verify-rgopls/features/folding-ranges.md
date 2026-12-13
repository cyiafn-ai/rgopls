# Folding ranges

An editor asks which parts of a file it can fold away with
`textDocument/foldingRange`. rgopls answers as gopls v0.24.0 does: the
ranges of a Go file from its syntax alone, for the text the editor has
or else the file on disk. It is the first question about Go code that
rgopls answers.

## Sub-features

- A Go file folds between brackets on several lines (blocks, calls,
  composite literals, field lists, declarations in parentheses, with
  `"kind":"imports"` for imports), after the colon of a clause of a
  `switch` or `select`, in a raw string, and in a group of comments
  on several lines (`"kind":"comment"`). A range is `startLine`,
  `startCharacter`, `endLine`, `endCharacter`, in the order of the
  file.
- An editor that announces
  `textDocument.foldingRange.lineFoldingOnly` gets ranges that end on
  the line before the closing bracket, and none within one line.
- The answer is `null`, never `[]`: for a file with a syntax error,
  for one that folds nothing, and for a file that is no Go file. What
  the editor called an open file counts before its name.
- A file that is not open is read from disk. One that cannot be read
  is an error with code 0 and Go's words, such as `stat <path>: no
  such file or directory`.
- A file on disk is read once. Its ranges stay those of the text
  read first, also after the file changes on disk, until the editor
  says so with `workspace/didChangeWatchedFiles`, a save or a close:
  then they are those of the new text. gopls does the same.
- A session without a view answers code 0, `no views`, and after
  `shutdown` it is `session is shut down`.

## How to get to it (user POV)

- An editor shows fold marks beside a Go file as soon as it is open.
- A contributor plays a session with `scripts/lsp.sh`, as in
  [Language server](./language-server.md), with the stand-in `go`
  command of [Files and folders](./documents.md) as the `PATH` of the
  server, so that the folder gets a view.

## Driving it with control.sh

Preconditions: the baseline in `README.md`, and for the `same` drives
the reference gopls of [Language server](./language-server.md).

```sh
V=.claude/skills/verify-rgopls
$C capture "$RUN" folding-ranges-build -- cargo build --quiet --locked --release -p rgopls
$C capture "$RUN" folding-ranges-go -- sh -c 'mkdir -p target/verify-answers && cp '"$V"'/scripts/go-answers.sh target/verify-answers/go && chmod +x target/verify-answers/go && : > target/verify-answers/listing'
$C capture "$RUN" folding-ranges-module -- sh -c 'mkdir -p /tmp/verify-rgopls/fold && printf "module example.com/fold\n" > /tmp/verify-rgopls/fold/go.mod && printf "package fold\n\n// F folds.\n// It does.\nfunc F() {\n\tprintln(\n\t\t1,\n\t)\n}\n" > /tmp/verify-rgopls/fold/f.go'
$C capture "$RUN" folding-ranges-any -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/folding.jsonl target/release/rgopls"
$C capture "$RUN" folding-ranges-lines -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/folding-lines.jsonl target/release/rgopls"
$C capture "$RUN" folding-ranges-same-any -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/folding.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" folding-ranges-same-lines -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/folding-lines.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" folding-ranges-kept -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-rewrite.sh $V/sessions/folding-kept.jsonl /tmp/verify-rgopls/fold/k.go 'package fold\n\nfunc K() {\n\tprintln(\n\t\t1,\n\t)\n}\n' 'package fold\n\n\n\nfunc K() {\n\tprintln(\n\t\t1,\n\t)\n}\n' target/release/rgopls $HOME/ref/bin/gopls"
```

Expect, in `folding-ranges-any`, by the ids of the session:

- Id 1, before `initialize`: `{"code":0,"message":"no views"}`.
- Id 3, the file on disk: three ranges, `2:11` to `3:11` with
  `"kind":"comment"`, `4:10` to `8:0` and `5:9` to `7:1`.
- Id 4, the text the editor opened: six ranges, `2:8` to `4:0` with
  `"kind":"imports"`, `6:7` to `6:12`, `6:15` to `12:0`, `7:11` to
  `11:1`, `8:8` to `10:5` and `9:14` to `10:4`.
- Id 5, after a change that leaves a syntax error: `"result":null`.
- Id 6, a file that is not there: code 0, `stat
  /tmp/verify-rgopls/fold/none.go: no such file or directory`.
- Id 7, the `go.mod`: `"result":null`.
- Id 9, after `shutdown`: code 0, `session is shut down`.
- Exit code 0.

In `folding-ranges-lines` the ranges of id 3 are `2:11` to `3:11`,
`4:10` to `7:2` and `5:9` to `6:4`, and id 4 has four: `2:8` to `3:6`
with `"kind":"imports"`, `6:15` to `11:2`, `7:11` to `10:5` and `8:8`
to `10:5`. The other answers are as above.

Both `same` drives print `same: 21 lines, the last is "exit code 0"`
and exit 0.

`folding-ranges-kept` plays one message a second to rgopls and then
to gopls, and rewrites `k.go` with two more empty lines above its
function three and a half seconds into each session. Under the name
of each server it prints the same five answers: ids 2, 3 and 4 with
the ranges `2:10` to `6:0` and `3:9` to `5:1`, where id 4 comes
after the file changed on disk, id 5, after the editor told of the
change, with `4:10` to `8:0` and `5:9` to `7:1`, and id 6 `null`.
The last line is `same`, and the exit code is 0.

## Gotchas

- The stand-in `go` lists what the file `listing` beside it holds.
  The `go` drive empties that file, so the load of the view fails and
  the view stays: a session of [Files and folders](./documents.md)
  that ran before may have left packages there.
- `lsp-same.sh` sorts the lines of both servers, so it does not show
  an order that differs.
- `lsp-rewrite.sh` goes by the clock: a machine so slow that a
  server takes more than half a second to answer id 3 shows the new
  ranges for it. Run the drive again.
