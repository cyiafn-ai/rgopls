# crates/rgopls/src/serve

`gopls serve` over the standard streams: one editor, one session. This is
gopls's `internal/cmd/serve.go`, `internal/lsprpc` and the lifecycle half
of `internal/server/general.go`.

- `mod.rs` is `run`: it starts the thread that reads and the thread that
  answers, and returns the exit of the program. `refusal` says why a
  command line does not start a server.
- `client.rs` is `Link`, the connection with its queue of requests, and
  what the server sends the editor of its own accord: log messages,
  messages for the user, and calls that the request being handled can
  give up.
- `server.rs` is `Server`, the state of the session with its settings,
  and `handle`, which finds the function for a method.
- `lifecycle.rs` holds `initialize`, `initialized`, `shutdown` and `exit`.
- `workspace.rs` holds `workspace/didChangeConfiguration`, which asks
  the editor for its settings.
- `progress.rs` is `Work`, a piece of work the editor is told about
  from its start to its end, and the answer to
  `window/workDoneProgress/cancel`. gopls's `internal/progress`.
- `handshake.rs` holds `gopls/handshake` and `gopls/sessions`, the two
  methods of gopls's own that a forwarding gopls calls on a daemon.
- `options.rs` is `Options`, what the editor said it can do, read from
  the capabilities of its `initialize`: a set of `Ability`, each with
  the place where an editor announces it. Before `initialize` it holds
  every ability but `WorkDoneProgress`.
- `capabilities.rs` writes the result of `initialize` for an editor.
- `version.rs` writes what the server says it is: the build information
  of gopls v0.24.0.
- `stamp.rs` writes the time at the start of a log message.
- `table/` holds what is written from gopls itself: its methods and the
  modules of its build.
- `tests/` holds the sessions recorded from gopls and the tests that
  replay them.

## What gopls does, and this copies

- The server is in one of four states: created, initializing,
  initialized, shut down. `initialize` is refused from initializing on
  and `initialized` from initialized on, with -32600 and the state in the
  message. Nothing else looks at the state: `initialized` works before
  `initialize`, and `shutdown` always succeeds.
- Three parts of the result of `initialize` depend on the capabilities
  the editor announces. `codeActionProvider` lists gopls's kinds of code
  action if `textDocument.codeAction.codeActionLiteralSupport
  .codeActionKind.valueSet` has an element, and is `true` otherwise.
  `renameProvider` is `{"prepareProvider":true}` if
  `textDocument.rename.prepareSupport` is set. `semanticTokensProvider`
  is there if `workspace.configuration` is set: gopls offers the tokens
  to every editor whose settings could turn them on later.
- `initialize` reads the settings in `initializationOptions` with
  `Settings::set` before it looks at the capabilities. Two of them
  change its result: `semanticTokens` offers the tokens to an editor
  that cannot be asked for its settings too, and `pullDiagnostics` adds
  `diagnosticProvider`. An `initialize` that is refused reads no
  settings. When the member comes twice the second counts alone.
- What `Settings::set` refuses is kept until `initialized`, which sends
  it as a `window/showMessage` of type 1 before it registers anything.
  Without `initialized` the user never sees it. After `initialized` it
  is sent at once, and after `shutdown` not at all.
- `workspace/didChangeConfiguration` does not read the settings it
  carries. If the editor has `workspace.configuration`, and before
  `initialize`, the server asks `workspace/configuration` for the
  section `gopls` and waits. The answer decodes as a Go `[]any`
  (`lsptypes`, type `Client.Configuration`), and each element is read
  with `Settings::set` on its own, with a message of its own. In no
  state is the request refused. When the editor refuses, the answer
  does not decode or the request is cancelled, nothing is read and the
  error is code 0, `failed to get workspace configuration from client
  (): <why>`.
- `initialized` registers with one `client/registerCapability` each and
  waits for each answer: for watched files if
  `workspace.didChangeWatchedFiles.dynamicRegistration` is set, then for
  changes to the settings if `workspace.configuration` and
  `workspace.didChangeConfiguration.dynamicRegistration` both are. A
  refusal of the first is logged, and a refusal of the second is the
  answer to `initialized`.
- Before `initialize`, gopls takes the editor for one that can do
  everything, so `initialized` then registers for both. An `initialize`
  after it is refused.
- With the setting `verboseWorkDoneProgress` gopls tells the editor of
  three pieces of work. `initialized` starts `diagnosing initial
  workspace load` after the messages about settings and ends it once
  the files are watched, and it looks at the telemetry prompt
  (`Checking telemetry prompt`) from a goroutine after everything else,
  unless the registration for the settings was refused.
  `workspace/didChangeConfiguration` starts `diagnosing unknown file
  modification` before it asks for the settings, if the setting was on
  before, and ends it whatever comes of the request. Every end says
  `Done.`.
- How work is told depends on `window.workDoneProgress` of the
  `initialize`, which gopls takes for missing before one. With it,
  gopls calls `window/workDoneProgress/create` with a token it draws,
  `rand.Int63` in decimal, and waits for the answer also when the
  request is cancelled meanwhile. Then it sends `$/progress` with
  `begin`, the title and the first message, and at the end one with
  `end`. A refused token is logged as `starting work for <title>:
  <error>` and nothing more is said. Without it, the first message is a
  `window/showMessage` of type 4 and the last one of type 3.
- `window/workDoneProgress/cancel` for a token gopls does not know is
  code 0, `token <%q of the token> not found in progress`, in every
  state. A missing token is nil.
- A request that waits for the editor's answer and is cancelled gives
  the call up, tells the editor to cancel it, and is answered with code
  0, `context canceled`. A call made after that is not sent, but its id
  is used up and cancelled all the same. gopls does not log an error
  that is a cancellation.
- `shutdown` logs `Shutdown session`, and before that `server shutdown
  without initialization` if `initialized` never came. A second
  `shutdown` logs nothing.
- `exit` has no answer, also as a call. The program ends with 0 after
  `shutdown` and with 1 otherwise.
- The program ends with 0 when its input ends between two messages or
  right after a header, and with 2 and `gopls: <error>` on the standard
  error for anything that is no message.
- Parameters are decoded into the Go type of the method before the
  method is called, so parameters that do not fit are a parse error
  (-32700) with the text of Go's decoder, for every method that has
  some, also for one gopls does not have. `lsptypes::decode` is that
  decoder. `shutdown` and `exit` have no parameters and ignore what they
  are sent.
- The 31 methods of the protocol that gopls does not have are answered
  with -32601 and `"<Function>" not yet implemented`.
- `gopls/handshake` and `gopls/sessions` are handled before everything
  else, so they also run when they were cancelled before their turn. A
  handshake without parameters, or with `null`, is `unexpected end of
  JSON input`, and its errors put `JSON RPC parse error` last. After
  `shutdown` there is no session to list: `"clients":null`.
- A log message is `<time> <text>`, then one line `\t<label>=<value>`
  for each label, with strings quoted as Go's `%q` quotes them.

## Differences from gopls

- Only what is listed above is built. A method that gopls has and this
  does not is answered with code 0 and `rgopls: the method "<Function>"
  is not built yet`.
- `initialize` reads the capabilities named above and the settings
  from its parameters and nothing else. It loads no folder, where gopls
  loads `rootUri` or `workspaceFolders` on `initialized`.
- Every setting is kept, and only the three named above do something.
  Of those that would show in a session without a folder,
  `fileWatcher` starts a watcher in the server,
  `telemetryPrompt` reads and writes a file under the user's
  configuration directory, and `memoryLimit` and `maxFileCacheBytes`
  bound what the Go runtime and gopls's cache keep. None of that
  happens here yet.
- gopls dies of an `initialize` whose
  `capabilities.experimental.progressMessageStyles` has an element that
  is no string. Here that member is not read yet.
- gopls dies of a `window/workDoneProgress/cancel` whose token is a
  list or an object: Go cannot look one up in a map. Here it is one more
  token nobody knows, shown as `%q` shows it.
- gopls ends the work of `initialized` and of a change from goroutines
  of their own, after or beside the answer. Here the end is sent
  before the answer. So no work is in progress when the next request is
  handled, and no table of work is kept: gopls answers a cancel of the
  token of live work with `work "<token>" is not cancellable`, which no
  editor can time here. The look at the telemetry prompt is told from a
  thread of its own, as in gopls, and ends as soon as its token is
  made, because nothing is looked at.
- gopls dies of a completion item whose `textEdit` has exactly one of
  `insert` and `replace`: its decoder follows a nil pointer. Only
  `completionItem/resolve` takes such parameters, and gopls does not
  have that method. Here the request is answered like any other for
  that method, with -32601, whatever else is wrong with it.
- Of the flags of `serve`, only `-mode` is accepted, which does nothing
  in gopls either. Any other flag that is given a value other than its
  default ends the program with 1 and `rgopls: the flag -<name> is not
  built yet`.
- The time of a log message is UTC. gopls writes local time.
- gopls sends log messages from a goroutine of their own, so they come
  after the answer they belong to, or not at all when `exit` follows
  at once. Here they come first, always.
- gopls lets the next request start before it writes an answer, so two
  answers can change places. Here answers leave in the order of the
  requests.
- gopls counts what it does for Go's telemetry and reads the telemetry
  prompt file on `initialized`. None of that is done here: the counters
  are the Go team's data about gopls.
- When the output is a closed pipe gopls dies of the signal. This ends
  with 2 and the error.

## Invariants

- A handler returns no answer only when nothing more may be written:
  after `exit`, and when the connection ended while it waited. The
  thread that answers stops there.
- Only one thread reports the exit: the one that reads when the
  connection ends, the one that answers after `exit` or a failed write.
- A thread beside those two only tells the editor of work and ends by
  itself: it waits for nothing but an answer of the editor, which the
  end of the connection gives it.
- A request that waits for the editor looks every 2 ms whether it was
  cancelled. Nothing else polls.
