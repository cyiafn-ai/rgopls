# Files and folders

An editor tells rgopls which folders it has open, which files it opens,
changes, saves and closes, and which files changed on disk. rgopls keeps
the text of the open files and answers as gopls v0.24.0 does on a
machine without a `go` command, where no folder gets a view. With a
`go` command it says that views are not built yet.

## Sub-features

- `textDocument/didOpen` while no folder has a view tries the directory
  of the file: `window/showMessage` of type 4 `Loading packages...`, of
  type 3 `Error loading packages: <why>` and of type 1 `Error loading
  workspace folders (expected 1, got 0)` with a line `failed to load
  view for <uri>: <why>`. Without a `go` command the reason is `err: go
  command required, not found: exec: "go": executable file not found in
  $PATH: stderr: `, and with one `rgopls: views of folders are not built
  yet`. A `go` command in a directory of `PATH` that is not absolute is
  refused as Go refuses it: `err: exec: "go": cannot run executable
  found relative to current directory: stderr: `. Then the answer `null` and a `textDocument/publishDiagnostics`
  for the file.
- An open file whose name ends in `.go` and that names its package
  gets one diagnostic at the name, severity 2, source `go list`: `No
  active builds contain <path>: consider opening a new workspace folder
  containing it`. The diagnostics are sent with the version of the
  text after every change, save and close that was taken in.
- `textDocument/didChange` replaces the text or changes ranges of it.
  The first change of a file is answered with code 0, `no views`, and
  made all the same. A range outside the text is an error of code 0,
  such as `line number 9 out of range 0-4`, and no changes at all are
  code -32603, `JSON RPC internal error: no content changes provided`.
- `textDocument/didSave` with a text other than the open one is
  `updateOverlays: overlay <uri> changed on save`. `didChange`,
  `didSave` and `didClose` of a file that is not open are
  `updateOverlays: modifying unopened overlay <uri>`. A closed file
  gets empty diagnostics without a version.
- `workspace/didChangeWatchedFiles` is answered `null`, and every file
  it names gets its diagnostics. For a `go.mod` or `go.work` that was
  created and cannot be read, rgopls logs `getting dependency hashes
  failed: open <path>: no such file or directory`.
- `initialize` takes the folders of the editor from `workspaceFolders`,
  or else from `rootUri`, and `initialized` tries each as a `didOpen`
  tries a directory. A folder whose URI is no `file` URI is skipped
  with a log message of type 2, `skip adding virtual folder "<name>"`.
  An editor with `workspace.configuration` is asked for the settings
  of each folder with a `scopeUri`, and what is refused of them is
  shown.
- `workspace/didChangeWorkspaceFolders` tries the folders that came
  as `initialized` does, also before `initialize` and after
  `shutdown`. A folder that went and is a file has no view to lose:
  the answer is the error `view "<name>" for <uri> not found`, with a
  log message of type 1 `removing view: removed 0 views, want exactly
  1`, or `invalid folder "<uri>": <why>` when its URI does not parse,
  and then no folder of the message is tried.
- A folder that rgopls was told of before, such as a directory named
  in a `workspace/didChangeWatchedFiles`, is not tried again by a
  `didOpen`: `skip adding the already added folder "<name>" - its view
  has been created before`. gopls does the same.
- After `shutdown` every change to the files is answered `server is
  shut down`.

## How to get to it (user POV)

- An editor opens a folder and a Go file in it. Without the `go`
  command the user sees the two error messages and one warning at the
  package name.
- A contributor plays a session with `scripts/lsp.sh`, as in
  [Language server](./language-server.md). `LSP_SERVER_PATH=<directory>`
  gives the server that directory as its `PATH`.

## Driving it with control.sh

Preconditions: the baseline in `README.md`, and for the `same` drives
the reference gopls of [Language server](./language-server.md).

```sh
V=.claude/skills/verify-rgopls
$C capture "$RUN" documents-build -- cargo build --quiet --locked --release -p rgopls
$C capture "$RUN" documents-empty -- mkdir -p target/verify-none target/verify-go
$C capture "$RUN" documents-go -- sh -c 'printf "#!/bin/sh\n" > target/verify-go/go && chmod +x target/verify-go/go'
$C capture "$RUN" documents-files -- env LSP_SERVER_PATH=target/verify-none $V/scripts/lsp.sh $V/sessions/documents.jsonl target/release/rgopls
$C capture "$RUN" documents-folders -- env LSP_SERVER_PATH=target/verify-none $V/scripts/lsp.sh $V/sessions/folders.jsonl target/release/rgopls
$C capture "$RUN" documents-views -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-go $V/scripts/lsp.sh $V/sessions/folders.jsonl target/release/rgopls"
$C capture "$RUN" documents-relative -- env LSP_SERVER_PATH=target/verify-go $V/scripts/lsp.sh $V/sessions/folders.jsonl target/release/rgopls
$C capture "$RUN" documents-no-path -- sh -c "cd target/verify-go && LSP_SERVER_PATH= ../../$V/scripts/lsp.sh ../../$V/sessions/folders.jsonl ../release/rgopls"
$C capture "$RUN" documents-here -- sh -c "cd target/verify-go && LSP_SERVER_PATH=: ../../$V/scripts/lsp.sh ../../$V/sessions/folders.jsonl ../release/rgopls"
$C capture "$RUN" documents-same-files -- env LSP_SERVER_PATH=target/verify-none $V/scripts/lsp-same.sh $V/sessions/documents.jsonl target/release/rgopls "$HOME/ref/bin/gopls"
$C capture "$RUN" documents-same-folders -- env LSP_SERVER_PATH=target/verify-none $V/scripts/lsp-same.sh $V/sessions/folders.jsonl target/release/rgopls "$HOME/ref/bin/gopls"
$C capture "$RUN" documents-moved -- env LSP_SERVER_PATH=target/verify-none $V/scripts/lsp.sh $V/sessions/moved.jsonl target/release/rgopls
$C capture "$RUN" documents-same-moved -- env LSP_SERVER_PATH=target/verify-none $V/scripts/lsp-same.sh $V/sessions/moved.jsonl target/release/rgopls "$HOME/ref/bin/gopls"
```

- Expected for `build`, `empty` and `go`: exit code 0.
- Expected for `files`: exit code 0 and 23 lines. After the result
  for id 1 come the three messages of the sub-feature above for
  `file:///nonexistent/ws`, the diagnostics of `a.go` with
  `"version":1` and a range from character 8 to 9, and `null` for id
  2. Id 3 is `no views`. Then diagnostics with `"version":3` and a
  range from character 8 to 12, and `null` for id 4. Ids 5, 6 and 7
  are the errors `line number 9 out of range 0-4`, `JSON RPC internal
  error: no content changes provided` with code -32603 and
  `updateOverlays: overlay file:///nonexistent/ws/a.go changed on
  save`. Then diagnostics and `null` for id 8, the log message `getting
  dependency hashes failed: open /nonexistent/ws/go.mod: no such file
  or directory`, `"diagnostics":[]` for `go.mod` and `null` for id 9,
  `"diagnostics":[]` for `a.go` without a version and `null` for id 10,
  `updateOverlays: modifying unopened overlay
  file:///nonexistent/ws/a.go` for id 11, the log message `Shutdown
  session`, `null` for id 12 and `server is shut down` for id 13.
- Expected for `folders`: exit code 0 and 14 lines: the result for id
  1, the log message `skip adding virtual folder \"web\" - invalid
  folder URI: DocumentURI scheme is not 'file': http://x/web`,
  `Loading packages...`, the call `workspace/configuration` with id 1
  and `"scopeUri":"file:///nonexistent/ws"`, `Invalid settings: setting
  option \"hoverKind\": invalid option \"Fancy\" for enum`, `Error
  loading packages: err: go command required, not found`, `Error loading
  workspace folders (expected 1, got 0)`, `"diagnostics":[]` for
  `file:///nonexistent/ws/sub`, `null` for id 2, the log message `skip
  adding the already added folder \"sub\" - its view has been created
  before`, the diagnostics of `sub/a.go` with one diagnostic, `null`
  for id 3, the log message `Shutdown session` and `null` for id 4.
- Expected for `views`: exit code 0 and the same 14 lines, but that
  both reasons are `rgopls: views of folders are not built yet`.
- Expected for `no-path`: exit code 0 and the 14 lines of `folders`:
  an empty `PATH` names no directory, also when the working directory
  has a `go` command.
- Expected for `relative` and `here`: exit code 0 and the same 14
  lines, but that both reasons are `err: exec: \"go\": cannot run
  executable found relative to current directory: stderr: `. The
  `PATH` of `relative` names the directory of the fake `go` from the
  working directory, and an empty directory in `PATH`, as in `here`,
  is the working directory.
- Expected for `moved`: exit code 0 and 11 lines: the result for id
  1, then for id 2 the log message `skip adding virtual folder \"web\"`,
  `Loading packages...`, `Error loading packages: err: go command
  required, not found`, `Error loading workspace folders (expected 1,
  got 0)` and `null`. For id 3 the log message `removing view: removed
  0 views, want exactly 1` with `"type":1` and the error `view \"ws\"
  for file:///nonexistent/ws not found`, and nothing about the folder
  `sub`. For id 4 the error `invalid folder \"file://%zz\": invalid URL
  escape \"%zz\"`. Then the log message `Shutdown session` and `null`
  for id 5.
- Expected for the three `same` drives: exit code 0 and one line,
  `same: 24 lines, the last is "exit code 0"`, `same: 15 lines, the
  last is "exit code 0"` and `same: 12 lines, the last is "exit code
  0"`.

The sessions that both servers answer the same are compared by the
thousand in `crates/rgopls/src/serve/tests/`, from recordings of a
gopls that finds no `go` command.

## Gotchas

- gopls with a `go` command loads the packages of a folder, which
  rgopls does not do yet, so the `same` drives give both servers an
  empty directory as `PATH`. `env` and the server are found before the
  `PATH` changes, because both are named with a path.
- The files of the sessions are under `/nonexistent`, which is on no
  machine. Nothing here reads a file but the `go.mod` that is not
  there.
- gopls sends diagnostics after the answer they follow and rgopls
  before it. `lsp-same.sh` does not compare the order.
- The fake `go` of the `views` drive is never run: rgopls only looks
  whether `PATH` has the command. Its directory is named from the root
  with `$PWD`, which the shell of the sandbox fills in: a directory
  named from the working directory is the `relative` drive.
