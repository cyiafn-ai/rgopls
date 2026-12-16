# Files and folders

An editor tells rgopls which folders it has open, which files it opens,
changes, saves and closes, and which files changed on disk. rgopls keeps
the text of the open files and answers as gopls v0.24.0 does on a
machine without a `go` command, or with one that fails to tell the Go
environment of a folder, where no folder gets a view. With a `go`
command that tells it, the folder gets a view, and rgopls answers as
gopls does when the command then fails to list the packages.

## Sub-features

- `textDocument/didOpen` while no folder has a view tries the directory
  of the file: `window/showMessage` of type 4 `Loading packages...`, of
  type 3 `Error loading packages: <why>` and of type 1 `Error loading
  workspace folders (expected 1, got 0)` with a line `failed to load
  view for <uri>: <why>`. Without a `go` command the reason is `err: go
  command required, not found: exec: "go": executable file not found in
  $PATH: stderr: `. A `go` command in a directory of `PATH` that is not
  absolute is refused as Go refuses it: `err: exec: "go": cannot run
  executable found relative to current directory: stderr: `. Then the
  answer `null` and a `textDocument/publishDiagnostics` for the file.
- With a `go` command, rgopls runs it in the folder as gopls does:
  `go env -json` for ten variables, `go list -e -f
  {{context.ReleaseTags}} -- unsafe` with `GO111MODULE=off`, and `go
  version`, each with the variables of the setting `env`. The first
  that fails is the reason, in gopls's words: `err: exit status 3:
  stderr: <what the command wrote there>`, `err: chdir <folder>: no
  such file or directory: stderr: ` for a folder that is not there,
  `internal error unmarshaling JSON from 'go env': <why>`, `no
  parseable ReleaseTags in [<tags>]`.
- When all three answer, the folder gets a view: a log message of
  type 3 `Created View (#1)` with the directory, `view_type`,
  `root_dir`, `go_version`, `build_flags`, the Go environment and
  `env_overlay`. Then rgopls loads the packages of the view: `go list
  -f "{{context.GOARCH}} {{context.Compiler}}" -- unsafe`, the release
  tags again, and `go list -e -json=<fields> -compiled=true -test=true
  -export=false -deps=true -find=false -buildvcs=false -pgo=off --
  <query>`, in the root of the view with `GO111MODULE=auto`. When
  that fails, a log message of type 1 `go/packages.Load #1: err: exit
  status 2: stderr: <stderr>` with `view_id`, `snapshot`,
  `directory`, `query`, `packages=0` and `duration`, another `initial
  workspace load failed: packages.Load error: <the same>`, and for a
  module a `textDocument/publishDiagnostics` for its `go.mod` with
  that error at the line that names the module, severity 1, source
  `go list`. The work on the folder ends with `Finished loading
  packages.`.
- What `go list` prints is read as gopls reads it. Text that is no
  package fails the load with `JSON decoding failed: <why>`, a
  package without an import path with `package missing import path:
  &{<the package>}`, and a list in which no package was asked for
  with `packages.Load error: no packages returned`.
- A list with a package that was asked for loads: the log message of
  the load says `packages=<how many>`, and the view keeps the
  packages. A view whose packages are all from other modules is
  diagnosed as by gopls. The types of a package of the folder's own
  module are checked: [Type errors](./type-errors.md). Where rgopls
  does not check them, as for a package whose file is not on disk, it
  logs a message of type 1 `rgopls: checking the types of packages is
  not built yet`.
- With a real Go 1.27 on `PATH`, no build flags, no `GOFLAGS` and
  unsaved texts only of Go files of the folder, rgopls lists most loads itself and asks the `go`
  command only the two questions of its first load (`go env -json` and
  the tool tags). The editor sees the same messages as with the `go`
  command, sooner. With `verboseOutput` the test program's file is
  named `$GOCACHE/testmain.go` instead of a hashed name in the build
  cache.
- A change that may give a file another package or other imports
  makes packages stale: those of the file and of the files beside
  it, every package with an error when an import may have gone,
  every package that lacks an import when a file is new, and all of
  them when a `go.mod` or `go.sum` of the view changes on disk. The
  view drops them and asks the `go` command for them again by their
  import paths at its next diagnosis, with `GOPROXY=off` (a log
  message `go/packages.Load #<n>` with `query=[<paths>]`). A failure
  is a log message of type 1, `reloading workspace: <error>`.
- In a folder with a view, `textDocument/didOpen`, `didChange`,
  `didSave` and `didClose` are answered `null`, and the view is
  diagnosed after each: with a `diagnosticsDelay` above zero rgopls
  first asks the `go` command for the package of the changed file,
  with the open texts in an `-overlay` file (a log message of type 1
  `go/packages.Load #2: ...` with `query=[file=<path>]`, another
  `MetadataForFile: <error>`), and after the delay says what it
  knows: once a log message `errors loading workspace: <error>` with
  the labels of the view and a `window/showMessage` of type 4 with
  the error, and for each open Go file a warning at the name of its
  package, source `go list`, `initialization failed: <error>`. The
  diagnostics carry the version of the text. After the last file is
  closed the message `Done.` of type 3 ends the error, and the file
  loses its diagnostics.
- An editor that shows progress is asked for a token before it is
  told of the error (`window/workDoneProgress/create`, then
  `$/progress` with `"kind":"begin"` and the title `Error loading
  workspace`). The diagnostics of the open files wait for the token,
  and so does a `shutdown`: the work begins before `Shutdown session`
  and the answer.
- A second folder for a directory that has a view gets no view and no
  error: gopls leaves its work unended. A folder gopls remembers
  having a view of is skipped with `skip adding the already added
  folder`.
- An editor that lets the server register for watched files is asked
  to watch `**/*.{mod,work}` and, for each view, the Go files under
  its modules or everywhere, and when a later folder changes the
  patterns, to watch the new ones and then to drop the registration
  before.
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
- `workspace/didChangeWorkspaceFolders` takes away the views of the
  folders that went and then tries the folders that came as
  `initialized` does, also before `initialize` and after `shutdown`.
  A folder that went and has no view is an error, `view "<name>" for
  <uri> not found`, with a log message of type 1 `removing view:
  removed 0 views, want exactly 1`, or `invalid folder "<uri>": <why>`
  when its URI does not parse, and then no folder after it is taken
  away or tried. A folder that comes back gets a new view with the
  next number, which loads with the open files and says of them what
  the view before said, so the editor is told nothing new.
- `workspace/didChangeConfiguration` in a session with views asks an
  editor with `workspace.configuration` for the settings of the
  session and then for those of each folder with a view. When a
  folder has other settings than before, the `go` command is asked
  about each folder again, with the new settings, and every view is
  made anew: `Created View` with the next number, its load, and the
  packages of the open files. The answer `null` does not wait for the
  load. When no folder has other settings, nothing more happens.
- Opening a file that the view of its folder does not build, such as
  `w_windows.go` with `//go:build windows` on Linux, makes a view for
  it: `Created View (#2)` with `env_overlay=[GOARCH=amd64 GOOS=windows]`
  and its first load at `snapshot=0`. Closing the file, saving a
  `go.mod` or a `go.work`, and a change to the build constraints of an
  open file work the views out again: a view that stays is kept, one
  that is no longer needed goes. gopls does the same.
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
$C capture "$RUN" documents-broken-go -- sh -c 'mkdir -p target/verify-broken && printf "#!/bin/sh\necho go: broken >&2\nexit 3\n" > target/verify-broken/go && chmod +x target/verify-broken/go'
$C capture "$RUN" documents-answering-go -- sh -c 'mkdir -p target/verify-answers && cp '"$V"'/scripts/go-answers.sh target/verify-answers/go && chmod +x target/verify-answers/go'
$C capture "$RUN" documents-files -- env LSP_SERVER_PATH=target/verify-none $V/scripts/lsp.sh $V/sessions/documents.jsonl target/release/rgopls
$C capture "$RUN" documents-folders -- env LSP_SERVER_PATH=target/verify-none $V/scripts/lsp.sh $V/sessions/folders.jsonl target/release/rgopls
$C capture "$RUN" documents-missing -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-go $V/scripts/lsp.sh $V/sessions/folders.jsonl target/release/rgopls"
$C capture "$RUN" documents-same-missing -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-go $V/scripts/lsp-same.sh $V/sessions/folders.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" documents-silent -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-go $V/scripts/lsp.sh $V/sessions/goenv.jsonl target/release/rgopls"
$C capture "$RUN" documents-same-silent -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-go $V/scripts/lsp-same.sh $V/sessions/goenv.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" documents-broken -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-broken $V/scripts/lsp.sh $V/sessions/goenv.jsonl target/release/rgopls"
$C capture "$RUN" documents-same-broken -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-broken $V/scripts/lsp-same.sh $V/sessions/goenv.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" documents-module -- sh -c 'mkdir -p /tmp/verify-rgopls/mod && printf "module example.com/verify\n" > /tmp/verify-rgopls/mod/go.mod && : > target/verify-answers/asked'
$C capture "$RUN" documents-views -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/views.jsonl target/release/rgopls"
$C capture "$RUN" documents-asked -- cat target/verify-answers/asked
$C capture "$RUN" documents-same-views -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/views.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" documents-watched -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/watched.jsonl target/release/rgopls"
$C capture "$RUN" documents-opened-clear -- sh -c ': > target/verify-answers/asked'
$C capture "$RUN" documents-opened -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/files.jsonl target/release/rgopls"
$C capture "$RUN" documents-opened-asked -- cat target/verify-answers/asked
$C capture "$RUN" documents-same-opened -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/files.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" documents-late -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/late.jsonl target/release/rgopls"
$C capture "$RUN" documents-same-late -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/late.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" documents-taken-clear -- sh -c ': > target/verify-answers/asked'
$C capture "$RUN" documents-taken -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/taken.jsonl target/release/rgopls"
$C capture "$RUN" documents-taken-asked -- cat target/verify-answers/asked
$C capture "$RUN" documents-same-taken -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/taken.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" documents-retuned-clear -- sh -c ': > target/verify-answers/asked'
$C capture "$RUN" documents-retuned -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/retuned.jsonl target/release/rgopls"
$C capture "$RUN" documents-retuned-asked -- cat target/verify-answers/asked
$C capture "$RUN" documents-same-retuned -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/retuned.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" documents-listed-junk -- sh -c "printf 'junk\n' > target/verify-answers/listing && LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/listed.jsonl target/release/rgopls"
$C capture "$RUN" documents-same-listed-junk -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/listed.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" documents-listed-unasked -- sh -c "printf '{\"ImportPath\":\"example.com/verify\",\"DepOnly\":true}\n' > target/verify-answers/listing && LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/listed.jsonl target/release/rgopls"
$C capture "$RUN" documents-same-listed-unasked -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/listed.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" documents-listed-nameless -- sh -c "printf '{\"Name\":\"lost\"}\n' > target/verify-answers/listing && LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/listed.jsonl target/release/rgopls"
$C capture "$RUN" documents-same-listed-nameless -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/listed.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" documents-listed-asked -- sh -c "printf '{\"ImportPath\":\"example.com/verify\",\"Name\":\"verify\"}\n' > target/verify-answers/listing && LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/listed.jsonl target/release/rgopls"
$C capture "$RUN" documents-same-listed-asked -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/listed.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" documents-listed-far -- sh -c "printf '{\"ImportPath\":\"example.com/far\",\"Name\":\"far\",\"Dir\":\"/tmp/verify-rgopls/far\",\"GoFiles\":[\"far.go\"],\"CompiledGoFiles\":[\"far.go\"],\"Module\":{\"Path\":\"example.com/far\",\"Dir\":\"/tmp/verify-rgopls/far\",\"GoMod\":\"/tmp/verify-rgopls/far/go.mod\"}}\n' > target/verify-answers/listing && LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/listed.jsonl target/release/rgopls"
$C capture "$RUN" documents-same-listed-far -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/listed.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" documents-listed-own -- sh -c "printf '{\"ImportPath\":\"example.com/verify\",\"Name\":\"verify\",\"Dir\":\"/tmp/verify-rgopls/mod\",\"GoFiles\":[\"a.go\"],\"CompiledGoFiles\":[\"a.go\"],\"Module\":{\"Path\":\"example.com/verify\",\"Main\":true,\"Dir\":\"/tmp/verify-rgopls/mod\",\"GoMod\":\"/tmp/verify-rgopls/mod/go.mod\"}}\n' > target/verify-answers/listing && LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/listed.jsonl target/release/rgopls"
$C capture "$RUN" documents-stale-clear -- sh -c "printf '{\"ImportPath\":\"example.com/far\",\"Name\":\"far\",\"Dir\":\"/tmp/verify-rgopls/far\",\"GoFiles\":[\"far.go\"],\"CompiledGoFiles\":[\"far.go\"],\"Error\":{\"Err\":\"boom\"},\"Module\":{\"Path\":\"example.com/far\",\"Dir\":\"/tmp/verify-rgopls/far\",\"GoMod\":\"/tmp/verify-rgopls/far/go.mod\"}}\n' > target/verify-answers/listing && : > target/verify-answers/asked"
$C capture "$RUN" documents-stale -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/stale.jsonl target/release/rgopls"
$C capture "$RUN" documents-stale-asked -- cat target/verify-answers/asked
$C capture "$RUN" documents-same-stale -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/stale.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" documents-listed-clear -- sh -c ': > target/verify-answers/listing'
$C capture "$RUN" documents-relative -- env LSP_SERVER_PATH=target/verify-go $V/scripts/lsp.sh $V/sessions/folders.jsonl target/release/rgopls
$C capture "$RUN" documents-no-path -- sh -c "cd target/verify-go && LSP_SERVER_PATH= ../../$V/scripts/lsp.sh ../../$V/sessions/folders.jsonl ../release/rgopls"
$C capture "$RUN" documents-here -- sh -c "cd target/verify-go && LSP_SERVER_PATH=: ../../$V/scripts/lsp.sh ../../$V/sessions/folders.jsonl ../release/rgopls"
$C capture "$RUN" documents-same-files -- env LSP_SERVER_PATH=target/verify-none $V/scripts/lsp-same.sh $V/sessions/documents.jsonl target/release/rgopls "$HOME/ref/bin/gopls"
$C capture "$RUN" documents-same-folders -- env LSP_SERVER_PATH=target/verify-none $V/scripts/lsp-same.sh $V/sessions/folders.jsonl target/release/rgopls "$HOME/ref/bin/gopls"
$C capture "$RUN" documents-moved -- env LSP_SERVER_PATH=target/verify-none $V/scripts/lsp.sh $V/sessions/moved.jsonl target/release/rgopls
$C capture "$RUN" documents-same-moved -- env LSP_SERVER_PATH=target/verify-none $V/scripts/lsp-same.sh $V/sessions/moved.jsonl target/release/rgopls "$HOME/ref/bin/gopls"
$C capture "$RUN" documents-regroup-folder -- sh -c 'mkdir -p /tmp/verify-rgopls/typed && printf "module example.com/typed\n\ngo 1.27\n" > /tmp/verify-rgopls/typed/go.mod && printf "package typed\n\nvar A int = \"a\"\n" > /tmp/verify-rgopls/typed/a.go'
$C capture "$RUN" documents-regroup-listing -- sh -c "printf '{\"ImportPath\":\"example.com/typed\",\"Name\":\"typed\",\"Dir\":\"/tmp/verify-rgopls/typed\",\"GoFiles\":[\"a.go\"],\"CompiledGoFiles\":[\"a.go\"],\"Module\":{\"Path\":\"example.com/typed\",\"Main\":true,\"Dir\":\"/tmp/verify-rgopls/typed\",\"GoMod\":\"/tmp/verify-rgopls/typed/go.mod\",\"GoVersion\":\"1.27\"}}\n' > target/verify-answers/listing"
$C capture "$RUN" documents-regroup -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp.sh $V/sessions/regroup.jsonl target/release/rgopls"
$C capture "$RUN" documents-same-regroup -- sh -c "LSP_SERVER_PATH=\$PWD/target/verify-answers $V/scripts/lsp-same.sh $V/sessions/regroup.jsonl target/release/rgopls $HOME/ref/bin/gopls"
$C capture "$RUN" documents-regroup-clear -- sh -c ': > target/verify-answers/listing'
```

- Expected for `build`, `empty`, `go`, `broken-go`, `answering-go` and
  `module`: exit code 0.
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
- Expected for `missing`: exit code 0 and the same 14 lines, but that
  both reasons are `err: chdir /nonexistent/ws: no such file or
  directory: stderr: `. The `go` command is found and cannot start in
  a folder that is not there.
- Expected for `silent`: exit code 0 and 6 lines: the result for id
  1, `Loading packages...`, `Error loading packages: internal error
  unmarshaling JSON from 'go env': unexpected end of JSON input`,
  `Error loading workspace folders (expected 1, got 0)` with the same
  reason for `file:///tmp`, the log message `Shutdown session` and
  `null` for id 2. The fake `go` prints nothing.
- Expected for `broken`: exit code 0 and the same 6 lines, but that
  both reasons are `err: exit status 3: stderr: go: broken\n`.
- Expected for `views`: exit code 0 and 16 lines. After the result
  for id 1: `Loading packages...`, the log message `Created View
  (#1)` with `directory=/tmp/verify-rgopls/mod`, `view_type=\"GoMod\"`
  and `go_version=\"go version go1.27.0 linux/amd64\"`, the log
  message `go/packages.Load #1: err: exit status 2: stderr: go: the
  stand-in has no list` with `query=[/tmp/verify-rgopls/mod/...
  builtin]` and `"type":1`, the log message `initial workspace load
  failed: packages.Load error: err: exit status 2`, the diagnostics
  of `file:///tmp/verify-rgopls/mod/go.mod` with one diagnostic from
  character 0 to 25 of line 0, source `go list`, and `Finished
  loading packages.`. For id 2: the log message `skip adding the
  already added folder \"again\" - its view has been created before`,
  because the folder `again` is the folder `mod` with a slash at its
  end, then `Loading packages...`, `Created View (#2)` with
  `view_type=\"AdHoc\"`, `go/packages.Load #2` with `query=[./
  builtin]`, `initial workspace load failed`, `Finished loading
  packages.` and `null`. Then the log message `Shutdown session` and
  `null` for id 3.
- Expected for `asked`: exit code 0 and twelve lines, six that start
  `/tmp/verify-rgopls/mod: go ` and six that start `/tmp/verify-rgopls:
  go `. For each folder: `env -json GO111MODULE GOARCH GOCACHE GOFLAGS
  GOMODCACHE GOOS GOPATH GOPRIVATE GOROOT GOTOOLCHAIN
  (GO111MODULE=unset EXTRA=set)`, `list -e -f {{context.ReleaseTags}}
  -- unsafe (GO111MODULE=off EXTRA=set)`, `version (GO111MODULE=unset
  EXTRA=set)`, and then the three commands of the load, in any order:
  `list -f {{context.GOARCH}} {{context.Compiler}} -- unsafe
  (GO111MODULE=auto EXTRA=set)`, the release tags again and `list -e
  -json=Name,ImportPath,...` ending in `-pgo=off --
  /tmp/verify-rgopls/mod/... builtin` or `-- ./ builtin`. `EXTRA` is
  the setting `env` of the session. The folder `again` has its view
  already and is asked nothing: more lines for
  `/tmp/verify-rgopls/mod` would be wrong.
- Expected for `same-views`: exit code 0 and one line, `same: 17
  lines, the last is "exit code 0"`. Both servers get the same fake
  `go`.
- Expected for `watched`: exit code 0. After `Loading packages...`
  for id 1 the call `client/registerCapability` with id 1, the id
  `workspace/didChangeWatchedFiles-0` and two watchers,
  `/tmp/verify-rgopls/mod/**/*.{go,mod,sum,work}` and
  `**/*.{mod,work}`. After the second folder the call with id 2, the
  id `workspace/didChangeWatchedFiles-1` and a third watcher,
  `**/*.{go,mod,sum,work}`, and then `client/unregisterCapability`
  with id 3 for `workspace/didChangeWatchedFiles-0`.
- Expected for `opened-clear`: exit code 0.
- Expected for `opened`: exit code 0 and 24 lines. After the seven
  lines of the folder (result, `Loading packages...`, `Created View
  (#1)`, `go/packages.Load #1`, `initial workspace load failed`, the
  diagnostics of `go.mod`, `Finished loading packages.`) comes `null`
  for id 2, then `go/packages.Load #2` with `snapshot=1` and
  `query=[file=/tmp/verify-rgopls/mod/a.go]`, `MetadataForFile:
  packages.Load error: ...`, `errors loading workspace: ...` with
  `view_id=\"1\"`, the `window/showMessage` of type 4, and two
  diagnostics of `a.go` with `"version":1`: none, then the warning
  from character 8 to 14. Ids 3, 4 and 5 are `null`, the first two
  each followed by the same warning with `"version":2`. After id 5
  come `Done.`, the warning without a version and then no
  diagnostics. Then `Shutdown session` and `null` for id 6.
- Expected for `opened-asked`: exit code 0 and ten lines for
  `/tmp/verify-rgopls/mod`: the three commands about the folder, the
  three of the first load, and four with
  `-overlay=<directory>/overlay.json` for the open file, the release
  tags, the sizes and two lists, one ending in `--
  /tmp/verify-rgopls/mod` and one in `-- /tmp/verify-rgopls/mod/a.go`.
  The change, the save and the close ask nothing more.
- Expected for `same-opened`: exit code 0 and one line, `same: 25
  lines, the last is "exit code 0"`.
- Expected for `late`: exit code 0 and 13 lines. The session answers
  the first call of the server at once and the second only after its
  `shutdown`. After the result come the call with id 1, `$/progress`
  `begin` with the title `Setting up workspace`, `Created View (#1)`,
  the two log messages of the failed load, the diagnostics of
  `go.mod` and `$/progress` `end` with `Finished loading packages.`.
  Then `errors loading workspace: ...`, the call with id 2, and only
  then `$/progress` `begin` with the title `Error loading workspace`,
  `Shutdown session` and `null` for id 2. The file `a.go` gets no
  diagnostics: the session ended first.
- Expected for `same-late`: exit code 0 and one line, `same: 14
  lines, the last is "exit code 0"`.
- Expected for `taken-clear` and `retuned-clear`: exit code 0.
- Expected for `taken`: exit code 0 and 25 lines. After the seven
  lines of the folder and the six of the open file `a.go`, as in
  `opened`, id 3 takes the folder away: `null` and nothing else. Id 4
  takes it away again: the log message `removing view: removed 0
  views, want exactly 1` with `"type":1` and the error `view \"mod\"
  for file:///tmp/verify-rgopls/mod not found`. Id 5 brings it back:
  `Loading packages...`, `Created View (#2)`, `go/packages.Load #3`
  with `view_id=\"2\"` and `snapshot=0`, `initial workspace load
  failed`, `Finished loading packages.` and `null`, and no
  diagnostics, because the new view says what the view before said.
  Then `Shutdown session` and `null` for id 6.
- Expected for `taken-asked`: exit code 0 and 16 lines for
  `/tmp/verify-rgopls/mod`: the ten of `opened-asked`, then for the
  folder that came back the three commands about the folder and the
  three of its load, each with `-overlay=<directory>/overlay.json`,
  because `a.go` is open. Taking a folder away asks nothing.
- Expected for `same-taken`: exit code 0 and one line, `same: 26
  lines, the last is "exit code 0"`.
- Expected for `retuned`: exit code 0 and 28 lines. The server asks
  `workspace/configuration` with id 1 for the folder before `Created
  View (#1)`. After the lines of the open file come, for the first
  `workspace/didChangeConfiguration`, the calls with id 2, without a
  `scopeUri`, and id 3, with `"scopeUri":"file:///tmp/verify-rgopls/mod"`.
  The session answers id 3 with `{"env":{"EXTRA":"new"}}`, so
  `Created View (#2)` follows, `null` for id 3, and then
  `go/packages.Load #3` with `view_id=\"2\"`, `initial workspace
  load failed`, `go/packages.Load #4` with
  `query=[file=/tmp/verify-rgopls/mod/a.go]` and `MetadataForFile:
  packages.Load error: ...`. The second change gets the calls with
  ids 4 and 5 and the same answers, so only `null` for id 4 follows.
  Then `Shutdown session` and `null` for id 5.
- Expected for `retuned-asked`: exit code 0 and 20 lines for
  `/tmp/verify-rgopls/mod`. The first ten end in `EXTRA=unset)` where
  they name the variables, as in `opened-asked`. The other ten have
  `EXTRA=new`: the three commands about the folder, the three of the
  load with an overlay, and four for the open file. The second change
  asks nothing: more lines would be wrong.
- Expected for `regroup`: exit code 0 and 15 lines. After the first
  load come `Created View (#2)` with `env_overlay=[GOARCH=amd64
  GOOS=windows]`, its load `go/packages.Load #2` at `snapshot=0`, a
  load of `file=/tmp/verify-rgopls/typed/w_windows.go` that finds no
  package, and the error `no package metadata for file
  file:///tmp/verify-rgopls/typed/w_windows.go` for id 2. After the
  close, the hover of id 3 in `a.go` is `var A int`.
- Expected for `same-regroup`: exit code 0 and one line, `same: 15
  lines, the last is "exit code 0"`.
- Expected for `same-retuned`: exit code 0 and one line, `same: 29
  lines, the last is "exit code 0"`.
- Expected for `listed-junk`: exit code 0 and 9 lines. After `Created
  View (#1)`: the log message of type 1 `go/packages.Load #1: JSON
  decoding failed: invalid character 'j' looking for beginning of
  value` with `packages=0`, the log message `initial workspace load
  failed: packages.Load error: JSON decoding failed: ...`, the
  diagnostics of `go.mod` with that error, `Finished loading
  packages.`, `Shutdown session` and `null` for id 2.
- Expected for `listed-unasked`: exit code 0 and 9 lines, the same but
  that the log message is `go/packages.Load #1` of type 3 without an
  error and the error after it is `packages.Load error: no packages
  returned`.
- Expected for `listed-nameless`: exit code 0 and 9 lines, the same
  as `listed-junk` but that the error is `package missing import path:
  \u0026{ImportPath: Dir: Name:lost Target: Export: GoFiles:[]` and so
  on for every member, with `Module:\u003cnil\u003e` and
  `DepsErrors:[]}` at its end.
- Expected for `listed-asked` and `listed-far`: exit code 0 and 7
  lines. After `Created View (#1)`: the log message `go/packages.Load
  #1` of type 3 with `packages=1`, `Finished loading packages.`,
  `Shutdown session` and `null` for id 2. No error and no
  diagnostics: the package is not one of the folder's module.
- Expected for `same-listed-asked` and `same-listed-far`: exit code 0
  and one line, `same: 8 lines, the last is "exit code 0"`.
- Expected for `listed-own`: exit code 0 and 8 lines: those of
  `listed-far` with the log message of type 1 `rgopls: checking the
  types of packages is not built yet` after the log message of the
  load. The file `a.go` of the package is not on disk: gopls logs
  `warning: diagnostics failed: stat /tmp/verify-rgopls/mod/a.go: no
  such file or directory` there, so there is no `same` drive.
- Expected for `stale`: exit code 0 and 15 lines. The file `b.go`
  loses its import with the `didChange`, which may mend the package
  with an error. After `null` for id 3 come the log messages
  `go/packages.Load #3` with `query=[file=/tmp/verify-rgopls/mod/b.go]`
  and `go/packages.Load #4` with `query=[example.com/far]` and
  `packages=1`, and then the diagnostics of version 2. No log message
  of type 1.
- Expected for `stale-asked`: exit code 0 and 15 lines. The last `go
  list -e -json=...` ends in `-- example.com/far`, the two before it
  in `-- /tmp/verify-rgopls/mod`: go/packages asks for the directory
  of a file.
- Expected for `same-stale`: exit code 0 and one line, `same: 16
  lines, the last is "exit code 0"`.
- Expected for `same-listed-junk`, `same-listed-unasked` and
  `same-listed-nameless`: exit code 0 and one line, `same: 10 lines,
  the last is "exit code 0"`.
- Expected for `listed-clear`: exit code 0. The file `listing` is
  empty again, so the fake `go` lists nothing for a later drive.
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
- Expected for `same-files`, `same-folders` and `same-moved`: exit
  code 0 and one line, `same: 24 lines, the last is "exit code 0"`,
  `same: 15 lines, the last is "exit code 0"` and `same: 12 lines, the
  last is "exit code 0"`.
- Expected for `same-missing`, `same-silent` and `same-broken`, which
  give rgopls and gopls the same fake `go`: exit code 0 and one line,
  `same: 15 lines, the last is "exit code 0"` for the first and `same:
  7 lines, the last is "exit code 0"` for the other two.

The sessions that both servers answer the same are compared by the
thousand in `crates/rgopls/src/serve/tests/`, from recordings of a
gopls that finds no `go` command, one that fails, or one that gives
folders views and then lists no packages.

## Gotchas

- Every fake `go` here has a `GOROOT` without a `VERSION` file of Go
  1.27, so rgopls always asks it to list packages. Listing without the
  `go` command shows only with a real Go 1.27; its proof is the
  comparison on real folders in the pull request that added it, and
  `crates/rgopls/src/load/tests/native.rs` against a made-up `GOROOT`.
  A folder below `GOPATH` with `GO111MODULE=off` is listed that way
  too: a `go` on the `PATH` that writes its arguments down and runs
  the real one shows no `list -json` call there.
- gopls with a real `go` command reads the packages it lists, which
  rgopls does not do yet, so the `same` drives give both servers an
  empty directory as `PATH`, or a fake `go` that fails at some point.
  `env` and the server are found before the `PATH` changes, because
  both are named with a path.
- gopls lists the watchers of a registration in the order of a Go
  map, so `watched` has no `same` drive. `lsp-same.sh` sorts whole
  messages only.
- The `views` drives make `/tmp/verify-rgopls/mod/go.mod`. A `go.mod`
  or `go.work` in `/tmp` or `/` would change the views.
- The files of the sessions are under `/nonexistent`, which is on no
  machine. Nothing here reads a file but the `go.mod` that is not
  there.
- gopls sends diagnostics after the answer they follow and rgopls
  before it. `lsp-same.sh` does not compare the order.
- Both servers stop when the input ends, in the middle of an answer
  too. `lsp.sh` pauses after each message and then ends the input, so
  a server that is slow to start on a busy machine may say little or
  nothing and end with code 0. That happened to gopls once in a
  `same` drive. Run a `different` again before reading it as a
  difference, with a longer `LSP_PAUSE` if need be.
- The directory of a fake `go` is named from the root with `$PWD`,
  which the shell of the sandbox fills in: a directory named from the
  working directory is the `relative` drive.
- A fake `go` is the only program in the `PATH` of the server, so it
  uses nothing but what the shell has built in. `scripts/go-answers.sh`
  writes each start to the file `asked` beside itself. `module`
  empties that file, and `same-views` adds the lines of two more
  servers.
- `scripts/go-answers.sh` lists what the file `listing` beside it
  holds, when it holds anything, and then answers the question for
  the compiler too. The `listed` drives write that file and
  `listed-clear` empties it: with a `listing` left behind, the `views`
  drives of a second pass would not fail their loads.
- A package without an import path that has a module is printed with
  the address of the module, which is another one in every run of
  gopls and always `0xc000000000` in rgopls. A `same` drive with such
  a package is `different` in that address alone.
- The session `goenv.jsonl` names the folder `/tmp`, which is on every
  machine, because the `go` command runs in the folder. With a `go`
  that answers it would make a view of `/tmp`: the drives use it with
  the fake `go` that prints nothing and the one that fails.
