# Language server

An editor starts `rgopls` or `rgopls serve` and speaks the Language Server
Protocol with it over the standard streams. rgopls runs the session as
gopls v0.24.0 does, from `initialize` to `exit`. Of the questions about
Go code it answers one, in [Folding ranges](./folding-ranges.md), and
refuses the others. What it does with the files and folders of an
editor is in [Files and folders](./documents.md).

## Sub-features

- `initialize` is answered with the capabilities and the `serverInfo` of
  gopls v0.24.0. A second one is refused with code -32600, `JSON RPC
  invalid request: initialize called while server in initializing state`,
  and so is a second `initialized`.
- The result of `initialize` follows the capabilities the editor
  announces. An editor that lists the kinds of code action it can read
  gets gopls's 28 kinds in `codeActionProvider`. One with
  `rename.prepareSupport` gets `"renameProvider":{"prepareProvider":true}`.
  One with `workspace.configuration` gets a `semanticTokensProvider`.
  Without them the first two are `true` and the third is absent.
- `initialize` reads the settings of gopls from `initializationOptions`.
  `"pullDiagnostics":true` adds `diagnosticProvider` to the result and
  `"semanticTokens":true` adds `semanticTokensProvider` also for an
  editor without `workspace.configuration`. What it refuses of the
  settings it shows the user in one `window/showMessage` of type 1,
  `Invalid settings: <refusal>; <refusal>`, when `initialized` comes
  and before it registers anything. The other settings are kept and
  change nothing yet.
- `workspace/didChangeConfiguration` makes rgopls ask an editor with
  `workspace.configuration` for its settings: one
  `workspace/configuration` call with
  `{"items":[{"section":"gopls"}]}`. It reads each element of the
  answer as settings and shows what it refuses of them at once. When
  the editor answers with an error, the change is answered with code 0,
  `failed to get workspace configuration from client (): <the error>`.
  An editor without `workspace.configuration` is not asked.
- With the setting `"verboseWorkDoneProgress":true` rgopls tells the
  editor of work that gopls otherwise does in silence: the load of the
  workspace and the look at the telemetry prompt after `initialized`,
  and the diagnosis after a `workspace/didChangeConfiguration`. An
  editor with `window.workDoneProgress` is asked for a token with
  `window/workDoneProgress/create`, and gets a `$/progress` with
  `"kind":"begin"`, a title and a message under that token once it has
  answered, and one with `"kind":"end"` and `Done.` at the end. If it
  refuses the token, that is logged and nothing is said of the work.
  Any other editor gets the first message as a `window/showMessage` of
  type 4 and `Done.` as one of type 3. Nothing is loaded, diagnosed or
  looked at yet, so every piece of work ends at once.
- `window/workDoneProgress/cancel` is refused with code 0, `token
  "<token>" not found in progress`: no work can be cancelled yet.
- `initialized` asks the editor to register for changes to `go.mod` and
  `go.work` files and then for changes to the settings, one
  `client/registerCapability` after the other, each when the one before
  is answered. It asks for the first only if the editor announced
  `didChangeWatchedFiles.dynamicRegistration`, and for the second only
  if it announced `configuration` and
  `didChangeConfiguration.dynamicRegistration`. Before an `initialize`
  it asks for both.
- `shutdown` is answered `null` and logs `Shutdown session` in a
  `window/logMessage`. `exit` ends the program: exit code 0 after a
  `shutdown`, and 1 without one.
- A method gopls does not have is refused with code -32601, `JSON RPC
  method not found: "<method>"`. A method gopls has and leaves
  unimplemented says so with the same code.
- Parameters that do not fit the method are refused with code -32700 and
  the error of Go's JSON decoder, which names the member that is wrong:
  `JSON RPC parse error: json: cannot unmarshal number -1 into Go struct
  field HoverParams.position.line of type uint32`. That comes before
  everything else the method does, also for `initialize` and for a
  method gopls leaves unimplemented. A notification with such
  parameters is dropped.
- A completion item whose `textEdit` has one of `insert` and `replace`
  makes gopls crash. rgopls answers it like any other
  `completionItem/resolve` and keeps running.
- A method gopls answers and rgopls does not yet is refused with code 0,
  `rgopls: the method "<Function>" is not built yet`. A notification for
  one is dropped.
- `gopls/handshake` reports the session and the path of the binary, and
  `gopls/sessions` the session with what the handshake said.
- The end of the input between two messages ends the program with exit
  code 0. Input that is no message ends it with exit code 2 and
  `gopls: <what is wrong>` on stderr.
- `serve` with an argument is the error of gopls, exit code 2. A flag
  other than `-mode` with a value that is not its default is refused,
  because the server would have to listen, log or trace for it:
  `rgopls: the flag -<name> is not built yet`, exit code 1.

## How to get to it (user POV)

- An editor starts `target/release/rgopls`, with or without `serve`,
  writes each message behind a `Content-Length` header and reads the
  same.
- A contributor plays a file of messages with
  `.claude/skills/verify-rgopls/scripts/lsp.sh <session file> <server>
  [arguments of the server]`. It prints what the server sends, one message
  a line, and exits with the exit code of the server.

## Driving it with control.sh

Preconditions: the baseline in `README.md`. The `same` drives also need
the reference gopls:

```sh
GOTOOLCHAIN=go1.27.0 GOBIN=$HOME/ref/bin go install golang.org/x/tools/gopls@v0.24.0
```

```sh
V=.claude/skills/verify-rgopls
$C capture "$RUN" language-server-build -- cargo build --quiet --locked --release -p rgopls
$C capture "$RUN" language-server-lifecycle -- $V/scripts/lsp.sh $V/sessions/lifecycle.jsonl target/release/rgopls
$C capture "$RUN" language-server-serve -- $V/scripts/lsp.sh $V/sessions/lifecycle.jsonl target/release/rgopls -mode=stdio serve
$C capture "$RUN" language-server-refusals -- $V/scripts/lsp.sh $V/sessions/refusals.jsonl target/release/rgopls
$C capture "$RUN" language-server-unprepared -- $V/scripts/lsp.sh $V/sessions/unprepared.jsonl target/release/rgopls
$C capture "$RUN" language-server-handshake -- $V/scripts/lsp.sh $V/sessions/handshake.jsonl target/release/rgopls
$C capture "$RUN" language-server-editor -- $V/scripts/lsp.sh $V/sessions/editor.jsonl target/release/rgopls
$C capture "$RUN" language-server-settings -- $V/scripts/lsp.sh $V/sessions/settings.jsonl target/release/rgopls
$C capture "$RUN" language-server-changed -- $V/scripts/lsp.sh $V/sessions/changed.jsonl target/release/rgopls
$C capture "$RUN" language-server-progress -- $V/scripts/lsp.sh $V/sessions/progress.jsonl target/release/rgopls
$C capture "$RUN" language-server-told -- $V/scripts/lsp.sh $V/sessions/told.jsonl target/release/rgopls
$C capture "$RUN" language-server-misfits -- $V/scripts/lsp.sh $V/sessions/misfits.jsonl target/release/rgopls
$C capture "$RUN" language-server-one-range -- $V/scripts/lsp.sh $V/sessions/one-range.jsonl target/release/rgopls
$C capture "$RUN" language-server-no-message -- sh -c 'printf "hello\r\n\r\n" | target/release/rgopls'
$C capture "$RUN" language-server-argument -- target/release/rgopls serve extra
$C capture "$RUN" language-server-flag -- target/release/rgopls serve -rpc.trace
$C capture "$RUN" language-server-same-lifecycle -- $V/scripts/lsp-same.sh $V/sessions/lifecycle.jsonl target/release/rgopls "$HOME/ref/bin/gopls"
$C capture "$RUN" language-server-same-refusals -- $V/scripts/lsp-same.sh $V/sessions/refusals.jsonl target/release/rgopls "$HOME/ref/bin/gopls"
$C capture "$RUN" language-server-same-unprepared -- $V/scripts/lsp-same.sh $V/sessions/unprepared.jsonl target/release/rgopls "$HOME/ref/bin/gopls"
$C capture "$RUN" language-server-same-misfits -- $V/scripts/lsp-same.sh $V/sessions/misfits.jsonl target/release/rgopls "$HOME/ref/bin/gopls"
$C capture "$RUN" language-server-same-editor -- $V/scripts/lsp-same.sh $V/sessions/editor.jsonl target/release/rgopls "$HOME/ref/bin/gopls"
$C capture "$RUN" language-server-same-settings -- $V/scripts/lsp-same.sh $V/sessions/settings.jsonl target/release/rgopls "$HOME/ref/bin/gopls"
$C capture "$RUN" language-server-same-changed -- $V/scripts/lsp-same.sh $V/sessions/changed.jsonl target/release/rgopls "$HOME/ref/bin/gopls"
$C capture "$RUN" language-server-same-progress -- $V/scripts/lsp-same.sh $V/sessions/progress.jsonl target/release/rgopls "$HOME/ref/bin/gopls"
$C capture "$RUN" language-server-same-told -- $V/scripts/lsp-same.sh $V/sessions/told.jsonl target/release/rgopls "$HOME/ref/bin/gopls"
```

- Expected for `build`: exit code 0.
- Expected for `lifecycle` and `serve`: exit code 0 and three lines on
  stdout. The first is the result for id 1 and holds
  `"serverInfo":{"name":"gopls","version":"{\"GoVersion\":\"go1.27.0\"`.
  The second is a `window/logMessage` with `Shutdown session`. The third
  is `{"jsonrpc":"2.0","result":null,"id":2}`.
- Expected for `refusals`: exit code 0 and ten lines: the errors
  `JSON RPC method not found: \"nonesuch\"`, `JSON RPC parse error: json:
  cannot unmarshal number into Go value of type protocol.HoverParams` and
  `JSON RPC method not found: \"ColorPresentation\" not yet implemented`,
  a result for id 4, `initialize called while server in initializing
  state` for id 5, `null` for id 6, `initialized called while server in
  initialized state` for id 7, the log message, and `null` for ids 8 and
  9. The `exit` with id 10 has no answer.
- Expected for `unprepared`: exit code 1 and three lines. Two are
  `client/registerCapability` calls: id 1 names
  `workspace/didChangeWatchedFiles` and id 2
  `workspace/didChangeConfiguration`. The session answers the second
  with an error, and the third line passes that error on as the answer
  to `initialized`: `{"jsonrpc":"2.0","error":{"code":-32601,"message":"no"},"id":1}`.
- Expected for `handshake`: exit code 0 and four lines: a log message
  with `Handshake session update` and `logfile=\"editor.log\"`, a result
  whose `goplsPath` ends in `target/release/rgopls`, a result whose
  `clients` hold `"logfile":"editor.log","debugAddr":"localhost:6060"`,
  and the error `rgopls: the method \"SignatureHelp\" is not built yet` with
  code 0. The `workspace/didCreateFiles` has no answer.
- Expected for `editor`: exit code 0 and five lines. The result for id
  1 holds `"codeActionProvider":{"codeActionKinds":["gopls.doc.features",`,
  `"renameProvider":{"prepareProvider":true}` and
  `"semanticTokensProvider":{"legend":{"tokenTypes":["namespace",`. Then
  two `client/registerCapability` calls, id 1 for
  `workspace/didChangeWatchedFiles` and id 2 for
  `workspace/didChangeConfiguration`, the log message `Shutdown session`
  and `null` for id 2. With `lifecycle.jsonl`, whose editor announces
  nothing, the result holds `"codeActionProvider":true` and
  `"renameProvider":true`, and nothing is registered.
- Expected for `settings`: exit code 0 and five lines. The result for
  id 1 holds `"semanticTokensProvider":{"legend":` and
  `"diagnosticProvider":{"interFileDependencies":true,"workspaceDiagnostics":false}`.
  Then `{"jsonrpc":"2.0","method":"window/showMessage","params":{"type":1,"message":"Invalid
  settings: setting option \"hoverKind\": invalid option \"Fancy\" for
  enum; setting option \"nosuch\": unexpected setting"}}`, one
  `client/registerCapability` for `workspace/didChangeWatchedFiles`,
  the log message `Shutdown session` and `null` for id 2. With
  `lifecycle.jsonl`, which sends no settings, the result has neither
  provider and nothing is shown.
- Expected for `changed`: exit code 0 and seven lines: the result for
  id 10, the call `workspace/configuration` with id 1 and
  `"params":{"items":[{"section":"gopls"}]}`, a `window/showMessage`
  with `Invalid settings: setting option \"hoverKind\": invalid option
  \"Fancy\" for enum`, the same call with id 2,
  `{"jsonrpc":"2.0","error":{"code":0,"message":"failed to get workspace
  configuration from client (): no settings"},"id":11}`, the log message
  `Shutdown session` and `null` for id 12.
- Expected for `progress`: exit code 0 and fifteen lines. Three times
  a call `window/workDoneProgress/create` with a token of digits, ids
  1, 2 and 3, each followed by a `$/progress` under the same token with
  `"kind":"begin"` and later one with
  `"value":{"kind":"end","message":"Done."}`. The titles are
  `diagnosing initial workspace load`, `Checking telemetry prompt` and
  `diagnosing unknown file modification`, and the three tokens differ.
  Between the begin and the end of the third comes the call
  `workspace/configuration` with id 4. Then `null` for id 11,
  `{"jsonrpc":"2.0","error":{"code":0,"message":"token \"none\" not
  found in progress"},"id":12}`, the log message `Shutdown session`
  and `null` for id 13. The first line is the result for id 10.
- Expected for `told`: exit code 0 and ten lines: the result for id
  10, then `window/showMessage` with `"type":4,"message":"Calculating
  diagnostics for initial workspace load..."` and with
  `"type":3,"message":"Done."`, the same pair for `Checking if gopls
  should prompt about telemetry...`, and for `Calculating
  diagnostics...`, `null` for id 11, the log message `Shutdown session`
  and `null` for id 12. Nothing is called.
- Expected for `misfits`: exit code 0 and ten lines. Six are errors
  with code -32700, for ids 1 to 6 in turn: `cannot unmarshal string
  into Go struct field
  ParamInitialize.capabilities.workspace.configuration of type bool`,
  `DocumentURI scheme is not 'file': http://x`, `cannot unmarshal number
  -1 into Go struct field HoverParams.position.line of type uint32`,
  `invalid URL escape \"%zz\"`, `unmarshal failed to match one of
  [InsertReplaceEdit TextEdit]` and `cannot unmarshal string into Go
  struct field CodeAction.edit.changes.file:~1~1~1a.0.range.start of
  type protocol.Position`. Id 7 is `\"ColorPresentation\" not yet
  implemented`, because `null` parameters are not decoded. Then two log
  messages and `null` for id 8. The `textDocument/didChange` has no
  answer.
- Expected for `one-range`: exit code 0 and four lines: the error
  `JSON RPC method not found: \"ResolveCompletionItem\" not yet
  implemented` for id 1, two log messages, and `null` for id 2. gopls
  ends this session with exit code 2 and
  `panic: runtime error: invalid memory address or nil pointer
  dereference` on stderr.
- Expected for `no-message`: exit code 2, stdout empty, stderr is
  `gopls: invalid header line "hello"`. gopls says the same. Input that
  ends inside a header line is the end of the input, with exit code 0.
- Expected for `argument`: exit code 2, stderr starts with
  `gopls: server does not take arguments, got [extra]`.
- Expected for `flag`: exit code 1, stdout empty, stderr is
  `rgopls: the flag -rpc.trace is not built yet`.
- Expected for the nine `same` drives: exit code 0 and one line that
  starts with `same:` and ends with the exit code both servers ended
  with: 0, 0, 1, 0, 0, 0, 0, 0 and 0.

The sessions that both servers answer the same are compared by the
thousand in `crates/rgopls/src/serve/tests/`, from recordings of gopls.
These drives show the same on the built binary.

## Gotchas

- `lsp.sh` waits 0.2 seconds after each message, so that gopls, which
  can write two answers in either order, writes them in the order asked.
  `LSP_PAUSE=<seconds>` changes the wait. The input ends after the last
  wait, and both servers exit with 0 then if no `exit` came first.
- gopls stamps a log message with the local time and writes it after the
  answer it belongs to. rgopls stamps it with UTC and writes it first.
  `lsp-same.sh` hides both differences, and the tokens of work-done
  progress, which each server draws. It cannot compare the handshake
  session, because the path of the binary differs, or a method that
  rgopls has not built.
- gopls writes to its cache and telemetry directories under the home
  directory when it runs. rgopls writes nothing.
- `rgopls` with no arguments now waits for an editor on stdin. A drive
  that starts it without a session file must end its input, as
  `no-message` does.
