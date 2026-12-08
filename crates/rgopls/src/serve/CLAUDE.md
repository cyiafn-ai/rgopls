# crates/rgopls/src/serve

`gopls serve` over the standard streams: one editor, one session. This is
gopls's `internal/cmd/serve.go`, `internal/lsprpc`, and of
`internal/server` the lifecycle and what an editor tells of its files,
in a world where no folder gets a view.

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
- `workspace.rs` holds `workspace/didChangeConfiguration`, and `ask`,
  which asks the editor for its settings, those of a folder or of none.
- `sync.rs` holds `textDocument/didOpen`, `didChange`, `didSave` and
  `didClose` and `workspace/didChangeWatchedFiles`: each makes a list
  of `Modification` and hands it to `settle`, gopls's `didModifyFiles`.
- `session.rs` is `Session`: the text of every open file, an `Overlay`,
  and the URIs gopls remembers having looked for a view of. `Splice` is
  one edit of a range, which an overlay makes in place.
- `folders.rs` is `add`, which tries to make a view of each folder and
  tells the user why there is none, `watch`, the one registration
  for watched files, and `did_change`, the method
  `workspace/didChangeWorkspaceFolders`.
- `diagnostics.rs` sends `textDocument/publishDiagnostics` for the
  files that are owed one.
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
- `stamp.rs` writes the time at the start of a log message.
- `table/` holds what is written from gopls itself: its methods.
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
- The registration for watched files is made once in a session, by
  whatever comes first: `initialized`, a `didOpen`, or any other change
  to the files. gopls takes the files for watched before the editor
  answers, so a refusal is not tried again. After a change to the files
  the refusal is the answer to the request.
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

## Files and folders without a view

gopls makes a view of a folder by asking the `go` command about it:
three commands that tell the Go environment of the folder
(`crate::gocommand::fetch`). Without a `go` command in `PATH`, or with
one that fails at one of the three, no folder gets a view, and what
gopls then does is copied here, but for what "Differences from gopls"
lists. The server starts the command from `Server::host`, the
variables it was started with.

- `initialize` keeps the editor's `workspaceFolders`, or else its
  `rootUri` under the last part of its path as name, and `initialized`
  tries to make a view of each. A `didOpen` while there is no view
  tries the directory of its file first, every time.
- A folder is skipped with a log message of type 2 when its URI is
  none of a file (`skip adding virtual folder`), and when gopls
  remembers its URI (`skip adding the already added folder`). gopls
  remembers every URI it looked for a view of, also when it found
  none: the URI of every change as written, and the cleaned URI of a
  file at its first `didChange` and of every open file at each
  diagnosis. It forgets them all when a file is opened or closed, when
  a `go.mod` or `go.work` is saved or changes on disk, and at
  `shutdown`. So a `didChangeWatchedFiles` that names a directory keeps
  the next `didOpen` in it from trying.
- Each folder that is tried is work the editor is always told of:
  `Setting up workspace`, `Loading packages...`, and at the end `Error
  loading packages: <why>`. Before `initialized` the reason is `addView
  called before server initialized`. After it the server asks an editor
  with `workspace.configuration` for the settings of the folder
  (`scopeUri`), reads them into a copy of its own settings and shows
  what it refuses. Then it asks the `go` command, in the directory of
  the folder and with the variables of the setting `env`, and the
  reason is the first failure, in the words `../gocommand` lists:
  `err: go command required, not found: exec: "go": executable file
  not found in $PATH: stderr: ` on a machine without one, or `err:
  context canceled: stderr: ` if the request was cancelled meanwhile.
  gopls says a bare `context canceled` instead half of the time, when
  a `select` of its command runner takes the cancelled context before
  a free slot; the recorder writes the longer wording for both. A `go` command that is first found in a
  directory of `PATH` that is not absolute is not run by Go: `err:
  exec: "go": cannot run executable found relative to current
  directory: stderr: `. After `shutdown` gopls still asks the
  command, and only when all three answered does it find that its
  session takes no view: `session is shut down`.
- After the folders, the registration for watched files, and then one
  `window/showMessage` of type 1: `Error loading workspace folders
  (expected <tried>, got 0)` and a line `failed to load view for <uri>:
  <why>` for each distinct URI as written. It is not written on behalf
  of a request that was cancelled, as no message of gopls's is but
  those about work, log messages and diagnostics.
- `workspace/didChangeWorkspaceFolders` first looks at the folders
  that went, in order. One whose URI does not start with `file://` is
  passed over. The first other one ends the message with an error,
  because no folder has a view: `invalid folder "<uri>": <why>` for a
  URI that does not parse, else `view "<name>" for <uri> not found`.
  For the second gopls has looked through its views, which makes it
  forget the URIs it remembers and log `removing view: removed 0
  views, want exactly 1` with type 1, but not after `shutdown`. Only
  when no folder that went is an error are the folders that came
  tried, as those of `initialize` are, and with no folder at all
  the files are still registered for. The method is taken in every
  state: before `initialize` too, where the reason is `addView called
  before server initialized`, and after `shutdown`.
- The open files are kept by their URIs as written, so one file under
  two names is two. `didOpen` replaces what is open. `didChange`,
  `didSave` and `didClose` of a file that is not open are `updateOverlays:
  modifying unopened overlay <uri>`, and a `didSave` with another text
  than the open one is `updateOverlays: overlay <uri> changed on save`.
  All errors of this part are code 0 unless said.
- A `didChange` without changes is -32603 `no content changes
  provided`, before anything else. One change without `range` and
  `rangeLength` is the whole text. Otherwise each change needs a range
  (-32603 `unexpected nil range for change`) and is made to the text
  the editor has, or to the file on disk when it is not open (-32603
  `file not found (<Go's error>)`), with the errors of
  `protocol::Mapper` for a range outside the text.
- A keystroke is one change of a range in an open file, and costs what
  the edit moves, not the length of the file: `Session::splice` finds
  the bytes of the range with the line table the overlay keeps
  (`protocol::Lines`), and the overlay moves the bytes after the edit
  and brings the table up to date. Nothing is copied or read again.
  Several changes in one message are made to a copy, because an error
  of a later one leaves the text as it was. gopls copies the text and
  reads all of it for every change. On a 1 MB file a change takes 110
  microseconds here against 2,674 for gopls.
- The first `didChange` of each URI in a session is answered `no
  views`, and the text is changed all the same.
- After a change that was taken in, every file it named is sent its
  diagnostics at the next diagnosis, also when an error came between.
  A file that is not open has none and no version. An open file whose
  URI ends in `.go` and whose package clause has a name has one, at the
  name: severity 2, source `go list`, `No active builds contain <path>:
  consider opening a new workspace folder containing it`. A version of
  0 is left out.
- A `go.mod` or `go.work` that is saved, or created on disk in a
  change that names module files only, is read from disk while the
  setting `vulncheck` is `Prompt`, its default. When that fails gopls
  logs `getting dependency hashes failed: <Go's error>`, also for a
  file that is not open.
- With `verboseWorkDoneProgress` every change is work: `diagnosing
  opened files`, `changed files`, `files changed on disk`, `saved
  files` or `close files`, with `Calculating file diagnostics...`. The
  work around the folders is `diagnosing initial workspace load`, also
  for a `didOpen`.
- After `shutdown` every change is answered `server is shut down`.

## Differences from gopls

- Only what is listed above is built. A method that gopls has and this
  does not is answered with code 0 and `rgopls: the method "<Function>"
  is not built yet`.
- `initialize` reads the capabilities named above, the settings and
  the folders from its parameters and nothing else.
- No view is built. When the `go` command has told the Go environment
  of a folder, the reason the folder has no view is `rgopls: views of
  folders are not built yet`, where gopls would log `Created View`
  and load its packages.
- gopls lists the folders it has no view of, and sends the diagnostics
  of several files, in the order of a Go map, which changes from run
  to run. Here folders come in the order they were first tried and
  files in the order of their URIs.
- When a saved `go.mod` can be read, gopls goes on to compare what it
  requires with what it required before, and may ask the user whether
  to look for vulnerabilities. Here nothing follows.
- gopls diagnoses after a change from a goroutine, so the diagnostics
  come after the answer. Here they come before it.
- gopls also forgets the URIs it remembers when a `didChange` changes
  the build constraints at the head of an open Go or assembly file,
  because views are chosen by them. Here a `didChange` forgets
  nothing. That is built with the views: `gobuild` has the reader of
  such a head.
- Nothing is kept of an open file but its text and version. Its
  `languageId` says in gopls whether the file is Go or assembly, which
  only the point above needs without a view.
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
- gopls ends the work of `initialized` and of a change, to the
  settings or to the files, from goroutines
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
