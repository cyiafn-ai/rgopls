# crates/rgopls/src/serve

`gopls serve` over the standard streams: one editor, one session. This is
gopls's `internal/cmd/serve.go`, `internal/lsprpc`, and of
`internal/server` the lifecycle, what an editor tells of its files, the
views of its folders with the packages their loads list, up to where
gopls checks the types of a package or asks for packages again,
the diagnosis of those views after each change to the files, and the
folding ranges, selection ranges, document symbols, formatting and
highlights of a file.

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
- `workspace.rs` holds `workspace/didChangeConfiguration`, which
  makes the views anew when a folder has other settings (`renew`),
  `ask`, which asks the editor for its settings, those of a folder or
  of none, and `settings_of`, the settings of a folder: gopls's
  `fetchFolderOptions`.
- `sync.rs` holds `textDocument/didOpen`, `didChange`, `didSave` and
  `didClose` and `workspace/didChangeWatchedFiles`: each makes a list
  of `Modification` and hands it to `settle`, gopls's `didModifyFiles`.
- `session.rs` is `Session`: the open files and the URIs gopls
  remembers having looked for a view of. A session is a
  `views::Source`, where the choice of views reads files from, and a
  `typecheck::Texts`, where the type checker does: each text of an
  open file has a number of its own, and a file on disk the number of
  the last time it was saved, closed or changed there.
  `Session::go_file` is the Go file of a URI as gopls parses it, kept
  for that number.
- `parses.rs` is `Parses`, the Go files parsed so far by their URIs,
  each in one text: what gopls's `parseCache` is for.
- `overlay.rs` is `Overlay`, the text of one open file with what was
  read from it, `Splice`, one edit of a range, which an overlay makes
  in place, and `Action` and `Modification`, what can happen to a
  file: gopls's `file.Modification`.
- `head.rs` reads the head of a Go file: whether it says it is
  generated, its package name and imports, and the build constraints
  that the choice of views goes by. `regrouped` says what a change
  to a head means for the packages: gopls's `metadataChanges`.
- `constrained.rs` reads the build constraint of a Go file as gopls
  does for itself: whether a file has one (`is_constrained`) and
  whether it is a program of its own (`is_standalone`).
- `changed.rs` is `apply`, gopls's `Session.DidModifyFiles` for a
  session with views: the files take the changes, every view gets its
  next snapshot and loses the packages the changes make stale
  (`stale`), and the answer is which views are diagnosed again and
  for which files.
- `round.rs` is `Round`, the diagnosis after a change, gopls's
  `diagnoseChangedViews`: a look at the changed files at once, the
  whole diagnosis of each view after the setting `diagnosticsDelay`,
  then the files without a package. It is done in steps between
  requests. `After` says what it follows: after views made anew, the
  packages of each are asked for first.
- `lookup.rs` is the view that answers for a file: `document_uri`,
  the URI a request names, `view_of`, gopls's `SnapshotOf`,
  `file_of`, its `FileOf`, and `asked`, which a request about a file
  starts with; `kind_of`, gopls's
  `Snapshot.FileKind`; `read_go`, which reads the Go file of a
  request for an answer, `parse_go`, gopls's `ParseGo`, its last
  step, and `with_text`, the text of a file as the session has it
  with the line table of an open one; `in_checked`, the start of a
  request that reads types: the checked package of the file, then the
  answer made of the parsed file and `At`: the server, the view, the
  types of the file and the held packages; `place`, which a request about a place starts with, and
  `Asked`, what it finds: the range or position, the file, its view
  and its kind; `UNPLACED`, the refusal for a node of a mended tree that
  has no place.
- `folding.rs` holds `textDocument/foldingRange`: it finds the file
  and writes what `crate::golang::folding` folds in it.
- `selection.rs` holds `textDocument/selectionRange`: it writes the
  ranges `crate::golang::selection` finds at each position, each with
  the next one out as its parent.
- `symbols.rs` holds `textDocument/documentSymbol`: it writes what
  `crate::golang::symbols` finds as a tree or a flat list, and
  `information`, one `SymbolInformation`, which workspace symbols
  share.
- `inlay.rs` holds `textDocument/inlayHint`: the kinds the folder's
  setting `hints` turns on and the range gopls reads, with the hints
  of `crate::golang::inlay`; in a `go.mod` file, gopls's
  `mod.InlayHint`, the version the build selects where the file asks
  for another.
- `wsymbol.rs` holds `workspace/symbol`, and `matched`, the symbols a
  query finds, which the MCP tool `go_search` shares: the packages of each view
  (those it works on, or all with `symbolScope` `all`), each file once
  for the widest package that has it, less those the directory filters
  leave out, ranked by `crate::golang::wsymbol`.
- `highlight.rs` holds `textDocument/documentHighlight`: it writes
  what `crate::golang::highlight` highlights in the checked package
  of the file.
- `definition.rs` holds `textDocument/definition`: it asks
  `crate::golang::definition` where the selection leads and reads
  what that names: the files of an imported package, the package
  clauses of the package, the file that declares an object
  (`Typed::place`), the files of the built-ins and the assembly. It
  holds `textDocument/typeDefinition` too, which asks
  `crate::golang::typedef` for the names of the type at the selection
  and finds each as a definition finds an object.
- `implementation.rs` holds `textDocument/implementation`: it asks
  `crate::golang::implementation` what the selection is about,
  checks the packages of the declaring file and every other package
  of the view, and places the types, methods and functions found.
- `hover.rs` holds `textDocument/hover`: it asks
  `crate::golang::hover` what the selection gets in the checked
  package of the file and writes it in the format the editor named
  and with the detail of the setting `hoverKind`, with the site of
  `linkTarget` for the doc links of documentation and the links of
  names.
- `completion.rs` holds `textDocument/completion`: it reads the
  settings and abilities that shape the items, asks
  `crate::golang::completion` in the checked package of the file,
  fills each item's documentation through `Around`, and writes the
  list in gopls's field order (`sortText` from the index of the
  candidate, snippets only for an editor that takes them, the empty
  incomplete list where gopls has an error). go.mod files get an
  empty list; go.work and template files and the package clause of a
  file that has no package yet are refused by name. Where the answer
  offers packages the file does not import, the view first reads
  goimports' Go environment and keeps it (`View::imports_env`); where
  it offers members of such a package, the server reads the packages
  of that name first (`fill`).
- `items.rs` writes the items of a completion as gopls's
  `toProtocolCompletionItems` does: `Form`, what the editor takes,
  and `written`, the list in gopls's field order.
- `unimported.rs` is what those packages come from: `read_env`, the
  `go env` that goimports' `ProcessEnv` runs once per view in its
  root, with the folder's `GO111MODULE` (gopls runs it then too, so
  the go command sees the same calls), and `unimported`, the packages
  of the view with goimports' relevance (`ScoreImportPaths`) and
  whether goimports' scan of `GOPATH`, the module cache or a vendor
  directory may find more, which is refused; and `members_named`, the
  packages of a name that a selector offers members of, with the
  exported members of their files. With the module
  resolver gopls also runs `go list -m` for its own use: rgopls does
  not.
- `around.rs` is `Around`, what the session tells a hover
  (`hover::Sources`): the parse of the file that declares an object,
  whether that package is a test variant, the module of the package,
  found as gopls's `findFileInDeps` walks the held packages, whether
  that file is the hovered one, the sizes of types of the package,
  the packages of the hovered file and of its imports with the first
  of their files that has a package doc comment, and
  `globs_match_path`, Go's `GOPRIVATE` test.
- `correspond.rs` widens a search for references to an exported
  method: the packages of the user's own whose types have a method
  that corresponds to it through interfaces, and the paths of those
  methods (gopls's `expandMethodSearch`).
- `semantic.rs` holds `textDocument/semanticTokens/full` and
  `.../range`: it takes the checked package of the file, the imports
  of all its files and the package names of its import paths, asks
  `crate::golang::semtok`, and writes the tokens for the kinds and
  modifiers the editor takes less those the settings turn off.
- `references.rs` holds `textDocument/references`: the answer, and
  the references to an object, for which it works out the packages
  to search, checks them and asks `crate::golang::references` about
  each of their files that holds the name.
- `rename/` holds `textDocument/prepareRename` and
  `textDocument/rename`: it finds the package of the file (the
  narrowest to prepare, the one with most files to rename) and, for
  a name that other packages name, the packages that import it, asks
  `crate::golang::rename`, places the conflicts and writes the edits
  as a `WorkspaceEdit` of document changes.
- `codeaction.rs` holds `textDocument/codeAction`: it reads the
  kinds the request enables and the editor's abilities, checks the
  package of the file only when a producer needs types, asks
  `crate::golang::codeaction`, and writes the actions, or refuses
  with the first producer that is not built.
- `resolve.rs` holds `codeAction/resolve`: it reads the command in
  the action's `data` with Go's decoding, runs the fixes of
  `gopls.apply_fix` that are built and answers their edits, answers
  with the command where gopls's run fails, keeps a command the
  action came with, and refuses other commands, unbuilt fixes and
  actions with more than a title, a kind, a command and `data` by
  name.
- `fix.rs` is gopls's `ApplyFix` for both requests that run fixes:
  `args_of`, the arguments of `gopls.apply_fix` with Go's decoding,
  and `edits`, the edits of a built fix by file, or `Failed`: gopls's
  words, words not ported, or a refusal.
- `command.rs` holds `workspace/executeCommand` and `command/resolve`:
  the verbose work around every command, gopls's check of the
  command and of the last argument that names where it was run from,
  `gopls.apply_fix`, which answers the edits or calls
  `workspace/applyEdit` and waits for the editor whatever becomes of
  the request (`Link::ask_detached`), and `gopls.lsp` with
  `command/resolve`, which gives a command that asks nothing back as
  it came. Other commands, methods and interactive commands are
  refused by name.
- `package_references.rs` is the references to a package by its
  name: the imports in the packages that import it and the package
  clauses of its files.
- `dependents.rs` is the packages that can name an object of a
  package, gopls's reverse dependencies among the packages the view
  works on (`of`, for references) or among all of them (`reverse`,
  for renamings), and the order to check them in, each after those
  it imports (`imports_first`).
- `location.rs` is `Location`, a part of a file as an answer names
  it, in gopls's order of locations, with `written`, a list of them
  as JSON, `failed`, an answer of code 0, and `of_name`, the place of
  a name at a position of the store.
- `format.rs` holds `textDocument/formatting`: the edits, by
  `godiff`, from the text to what `gofmt` prints for a Go file and
  what `gomodfile` prints for a `go.mod` or `go.work` file.
- `checking.rs` is the types of the packages a diagnosis or a
  request is about: `package_of` is gopls's
  `NarrowestPackageForFile`, the checked package of a file for a
  request, with what the `go` command listed of it, `inspected` is
  the check of one package with what the checker found in it, and
  `packages` checks them with `crate::typecheck` and adds what is
  wrong to the report, gopls's `Snapshot.PackageDiagnostics`, and
  `workspace` does so for the packages a view works on, the part of
  gopls's `diagnose` that follows the load. It logs `UNCHECKED`,
  the message for types that are not checked, for a package that is
  not checked and `UNTIDIED` where gopls's `go mod tidy` may have
  something to say.
- `orphans.rs` is the look for the package of an open file (`seek`,
  gopls's `MetadataForFile`) and `diagnose`, which finds the open
  files that have none: gopls's `OrphanedFileDiagnostics`.
- `unowned.rs` is `said`, the words for such a file in a view that
  loaded: a module that is not in the workspace, with the fixes
  gopls offers, a file the `go` command leaves out, or no package.
- `packages.rs` is `Packages`, the graph of a view with the packages
  the view works on, `land`, what a load puts into the graph
  (gopls's `Snapshot.load` after `packages.Load`), `reckon`, which
  finds the packages the view works on again, `hit_by` and `lose`,
  which find and drop the packages a change makes stale;
  `variants`, the packages of a file in gopls's order
  (`MetadataForFile`), and `between`, whether a package is one
  between a test and the package under test
  (`IsIntermediateTestVariant`). Its
  own test is of `narrowest`: every package of an open file is one
  the view works on, so no session shows which of several it picks.
- `status.rs` is `Status`, the work `Error loading workspace` that
  stays for as long as a view with open files fails to load, gopls's
  `updateCriticalErrorStatus`. While the editor has not made the
  token of that work, `due` says when it is looked at next (`Looks`)
  and `look` looks.
- `folders.rs` is `add`, which makes a view of each folder, loads it
  and tells the user of the folders that have none, and `did_change`,
  the method `workspace/didChangeWorkspaceFolders`, which first takes
  away the views of the folders that go (`remove`).
- `fresh.rs` is `Fresh`, the first diagnosis of a view that is made
  while files are open: what it says of the files waits until the
  editor has made the token for the error of the load.
- `view.rs` is `View` and `create`, gopls's `NewView`: the view of a
  folder with its number, its snapshot, its `Created View` log, and
  the check for a second view of one directory. `renew` is gopls's
  `UpdateFolders`, new views for all folders and the open files at
  once, and `regroup` the views chosen anew after files open or
  close. `place` is the URI
  gopls remembers a folder by. `check_go_versions` is what the user
  is told about an old Go. `View::native` is what
  `crate::load::Native::probe` found when the view first loaded.
- `loading.rs` is the loads of a view: `workspace` for all its
  packages, `again` for the stale ones by their paths, and `file`
  for the package of one file. What the `go`
  command is asked to list, with which variables and unsaved texts,
  and what gopls logs of a load. Each returns `packages::Landed`.
- `diagnose.rs` is `whole`, the diagnosis of a view: what is wrong
  with its `go.work` and `go.mod` files, the load if the view has
  none (`await_initialized`) and the load of its stale packages after
  it (`await_loaded`), and the error of the load at the module line
  of each `go.mod` (`of_failure`): for modules that do not load, the
  error of each module at its own file.
- `diagnostics.rs` (which also writes a position, a range and a
  `TextEdit` as gopls does, for every answer) keeps what each view
  says of each file, and what
  is said of files without a package, each a `Diagnostic` with the
  code, the tags and the related places an error of the type checker
  has, and sends
  `textDocument/publishDiagnostics` when that changes (`update`,
  `update_orphans`), and for a session without views for the files
  that are owed one (`publish`).
- `watch.rs` is `update`, gopls's `updateWatchedDirectories`: the
  patterns the session and its views want watched, the registration
  for them and the unregistration of the one before. `by_itself` says
  that the setting `fileWatcher` is not built.
- `progress.rs` is `Work`, a piece of work the editor is told about
  from its start to its end, `Asked`, one whose token the editor has
  not made yet, and the answer to `window/workDoneProgress/cancel`.
  gopls's `internal/progress`.
- `handshake.rs` holds `gopls/handshake` and `gopls/sessions`, the two
  methods of gopls's own that a forwarding gopls calls on a daemon.
- `options.rs` is `Options`, what the editor said it can do, read from
  the capabilities of its `initialize`: a set of `Ability`, each with
  the place where an editor announces it. Before `initialize` it holds
  the three of gopls's defaults: the editor answers
  `workspace/configuration` and lets the server register for settings
  and for watched files. It also keeps the format the editor named
  first for what a hover shows (`markup`), which is Markdown for an
  editor that named none, and the kinds and modifiers of semantic
  tokens it takes, as bits by their places in the legend. Completion
  reads five abilities here: snippets, insert-and-replace edits,
  label details, tags and the deprecated flag (tags win when the
  editor names a value set).
- `capabilities.rs` writes the result of `initialize` for an editor.
- `stamp.rs` writes the time at the start of a log message,
  `go_time`, a time as Go's `Time.String` writes it, which is the
  result id of semantic tokens, and `http_date`, the header `Date` of
  an answer of the MCP server.
- `mcp/` is `-mcp.listen`: the host that `crates/mcp` asks for the
  tools of the session, and the tools.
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
- The registration for watched files is made by whatever comes first:
  `initialized`, a `didOpen`, or any other change to the files, and
  again whenever the patterns to watch are others than those last
  registered, which only a new view makes them. gopls takes the files
  for watched before the editor answers, so a refusal is not tried
  again. After a change to the files the refusal is the answer to the
  request.
- Before `initialize`, gopls takes the editor for one that lets it
  register, so `initialized` then registers for both. An `initialize`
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
  state. A missing token is nil. For the token of work that goes on
  it is `work <%q of the token> is not cancellable`: no work built
  here can be cancelled. That is the error of a load while it is
  shown, and the diagnosis after a change until it is over.
- A request that waits for the editor's answer and is cancelled gives
  the call up, tells the editor to cancel it, and is answered with code
  0, `context canceled`. A call made after that is not sent, but its id
  is used up and cancelled all the same. gopls does not log an error
  that is a cancellation.
- `shutdown` logs `Shutdown session`, and before that `server shutdown
  without initialization` if `initialized` never came. A second
  `shutdown` logs nothing. While the editor has yet to make the token
  for the error of a load, the first `shutdown` waits for it and
  starts that work first (`status::settle`): gopls waits for the
  diagnosis that asked, which holds on to its view.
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
variables it was started with. "Folders with a view" below says what
follows when the command answers.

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
- After the folders, the registration for watched files, and then, if
  a folder has no view, one `window/showMessage` of type 1: `Error
  loading workspace folders (expected <tried>, got <views made>)` and
  a line `failed to load view for <uri>: <why>` for each distinct URI
  as written. It is not written on behalf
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

## Folders with a view

When the `go` command has told the Go environment of a folder, the
folder gets a view (`view.rs`), unless the session was shut down
(`session is shut down`) or a view is there for the same directory on
disk, however its path is written. In that case gopls leaves the work
on the folder unended and counts no failure.

- The view is chosen by `crate::views` from the folder alone, and
  logged with type 3: `Created View (#<n>)` with the directory as
  written, the type, the root, the output of `go version`, the build
  flags, the Go environment as Go's `%+v` prints the struct, and what
  the view adds to the environment. gopls numbers the views of its
  process, so the number never starts anew. From then on gopls
  remembers the cleaned URI of the folder as one with a view
  (`view::place`), and skips a folder with that URI. A folder without
  a path is remembered as the directory the server runs in, so it is
  skipped once that directory has a view, and the other way round.
- With the setting `templateExtensions` gopls walks the folder for
  template files. A walk that fails is logged with type 1:
  `searching for template files failed: <why>`, which for a folder
  without a path is `lstat : no such file or directory`.
- The diagnosis of the new view comes first (`diagnose.rs`). A
  `go.work` file that the view has, also one that `GOWORK=off` turns
  off, is read: its parse errors are diagnostics of source `syntax`,
  else each `use` whose directory has no `go.mod` is one of source
  `go.work file`, `directory <as written> does not contain a module`,
  at its line. Each `go.mod` of the view gets its parse errors the
  same way. A file that cannot be read is logged instead, with type 1
  and the labels of the view: `warning: while diagnosing go.work
  file: <why>`, and for a `go.mod` three lines, because the looks for
  upgrades and for vulnerabilities read the same files.
- Then the load (`loading.rs`). The query is `<dir>/...` for each
  `go.mod` of the view that parses and names a module, or without any
  `go.mod` `./` for an ad-hoc view and `./...` otherwise, and
  `builtin` with any of them, sorted. A view whose `go.mod` files all
  fail that has nothing to ask and logs nothing. The commands run in
  the root of the view with the setting `env`, `GO111MODULE` as `go
  env` told it or else `auto`, and what the view adds
  (`crate::load`). A failure is logged with type 1: `go/packages.Load
  #<n>: <error>`, the labels of the view (`view_id`, `snapshot=0`,
  `directory`), `query=[...]`, `packages=0` and `duration`. A list
  is logged with type 3, with the number of packages that were asked
  for, and what becomes of it is "The packages of a view" below. A
  list of nothing is the error `packages.Load error: no packages
  returned`. An error is logged with type 1: `initial workspace load
  failed: <error>`. Loads are numbered like views.
- That error is a diagnostic of source `go list` at the module line
  of every `go.mod` of the view, or at the start of one that names no
  module, unless one of them cannot be read or parsed or the command
  says `errors parsing go.mod` itself.
- What a view says of a file is kept by view (`diagnostics.rs`).
  After its diagnosis the view says something of every file the store
  knows, if only nothing. A file is sent the diagnostics of the views
  that may hold it (`views::relevant`), or of all views if none may,
  each thing once, sorted by range, source and message. A view for
  another system or processor than the server's marks its messages
  ` [<goos>,<goarch>]` with the words that differ, after the message
  as it is, and the message is trimmed afterwards. A file is sent
  only when its diagnostics change.
- The work on the folder ends with `Finished loading packages.`.
  After all folders the files to watch are registered (`watch.rs`):
  always `**/*.{mod,work}`, and for each view a `go.work` outside its
  folder, the globs of the setting `workspaceFiles`, and
  `**/*.{go,mod,sum,work}` with the setting `templateExtensions`
  added, under the directory of each `go.mod` of a view with modules,
  under `vendor` beside the `go.work` of a workspace view, and
  nowhere in particular for the other views. With the setting
  `subdirWatchPatterns` on, or left alone by an editor that calls
  itself `Visual Studio Code` or `Visual Studio Code - Insiders`,
  each directory gopls knows in a directory the view works on is a
  pattern too: gopls knows the directories, and all above them, of
  the files a view read, which are its `go.mod` files, the `go.mod`
  of every directory its `go.work` uses, also when the view is none
  of a workspace, and every file the store of diagnostics held when
  the view was diagnosed (`View::read`), its own `go.work` among
  them, and every file that changed. A file that is neither open nor
  on disk after a change is forgotten. An editor with `relativePatternSupport` gets a pattern
  with a directory as `baseUri` and `pattern`, another one the two
  joined as a path. When a registration follows another, the editor
  is then asked to drop the one before
  (`client/unregisterCapability`, `unregisterations`).
- `initialized` then looks at the oldest Go among the views and shows
  the user gopls's words for a release it has dropped (type 1) or
  will drop (type 2).
- Four things here follow gopls and show in no recording yet, because
  only a view made for an open file has them: a view for another
  system than its folder's (`View::port`, and the two variables that
  go with it in `env_overlay`), a view that turns `GOWORK` off, a
  view that says something of a file it is not for (the choice of
  `views::relevant` in `diagnostics.rs`), and two things wrong at one
  place of a file from two sources. Prove them when views are made
  for files.
- A `didOpen` adds the directory of its file as a folder only while
  the session has no view. The view is made before the file is taken
  in, so it is diagnosed once without the file and then by the round
  of the change.
- A view made while files are open reads every open file
  (`createView` gives each overlay to the new snapshot), so it knows
  their directories. Its first diagnosis sees the open files: it logs
  `errors loading workspace` for snapshot 0 and starts the work
  `Error loading workspace`, or tells it news when the work is
  shown. The request does not wait for the editor's token. `fresh.rs`
  holds the report of such a diagnosis until the token is there, and
  gives it up when the view takes a change in or goes, or the
  session ends. The work begins all the same when the editor makes
  the token: gopls waits for it whatever became of the diagnosis.
- A folder taken away (`folders::remove`, gopls's `RemoveView`) takes
  every view with exactly its URI as written. Other than one such
  view is logged with type 1: `removing view: removed <n> views, want
  exactly 1`. None fails the request with `view "<name>" for <uri>
  not found`, and the folders after it, the added ones too, are not
  looked at. After `shutdown` nothing is removed and nothing logged.
  A folder whose URI does not start with `file://` is skipped, one
  that cannot be parsed fails with `invalid folder "<uri>": <error>`.
- Nothing is diagnosed after a removal. What the view said stays
  published until the next diagnosis publishes
  (`diagnostics::publish` drops what views that are gone said). The
  files to watch are registered again, because the folders added,
  none included, end with that.
- A round under way goes on for a view that was taken away
  (`round::outlive`): the view is diagnosed to its end, its status is
  told, and what it says is dropped at once
  (`diagnostics::update_gone`). The next change gives the round up.
- When a request reads the editor's answer to the token before the
  diagnosis that asked for it looks, the work begins with the error
  of that diagnosis and the diagnosis says nothing more
  (`Status::Shown::by`).
- `shutdown` drops the views.

## The packages of a view

A load that lists packages puts them into the graph of the view
(`packages::land`, with `crate::metadata::build`), as gopls's
`Snapshot.load` does after `packages.Load`.

- A load for one file that is a program of its own must list exactly
  one package `command-line-arguments` beside those made for its
  test. A load that lists nothing ends with `packages.Load error: no
  packages returned`, and so does one whose packages gopls leaves
  out. A module named `command-line-arguments` ends the load, and so
  does a package `builtin` with other than one file.
- With the setting `verboseOutput` each package that was asked for is
  logged with type 3 under the number of the load: `go/packages.Load
  #<n>`, the labels of the view, `package="<id>"` and `files=[...]`,
  its files for the compiler. After them comes, for a load that did
  not end with an error, `go/packages.Load #<n>: updating metadata
  for <count> packages`, the count of those the graph lacked.
- Only a package whose ID the graph lacks joins it. The files for the
  compiler of the new packages count as read by the view
  (`View::read`), there or not. The file of the package `builtin` is
  remembered.
- When the `go` command could not load modules, the packages it
  listed join the graph all the same, and the error of the load is
  `<n> modules have errors:` with one line a module. Each `go.mod`
  of the view is then told the last error of its own module, with
  the position or `-` before it (`Stopped::Modules`).
- The packages the view works on are found again after every load
  and whenever a file is opened or closed (`packages::reckon`, with
  `crate::metadata::workspace_packages`).
- gopls checks the types of the packages a view works on when it
  diagnoses the view, and before that those of the package of a
  changed open file (`Packages::narrowest`) if the view works on it:
  "The types of the packages of a view" below.
- An open Go file that no package of the graph holds is asked about
  (`orphans::seek`) unless it was asked about in vain since it last
  said something else of its package, and the file of `builtin` is
  never asked about. A file with a package that is not made for it,
  or that is a program of its own, is no file without a package. One
  with only a package made for it is one, and gopls checks the types
  of that package, which is not built: `UNCHECKED`.
- What a file without a package is told (`unowned::said`), at its
  package name with severity 2 and source `go list`: after a load
  that failed, `initialization failed: <error>`. Else, when the nearest `go.mod` above the file is
  neither the view's nor that of a listed package: `This file is
  within module "<dir>", which is not included in your workspace.`
  with how to add it, the directory as Go's `filepath.Rel` writes it
  from the view (`gopath::rel`), and the fixes as `data` of the
  diagnostic, a `go work use` command for
  `gopls.run_go_work_command`, and a second one for every module
  below the folder when the module is. A Go older than 1.18 is told
  to upgrade and gets no fix. Else `No packages found for open file
  <path>.`, and for a file a listed package names among those the
  `go` command leaves out a second line: the words for a build
  constraint in the file, for a name with `_`, or `This file is
  ignored by your gopls build.`.
- After a change the view drops the packages the change makes stale
  (`changed::stale`, `Packages::lose`; gopls's `Snapshot.clone`):
  all of them when the view is asked for everything anew. Else the
  packages of a file that says something else of its package or its
  imports (`head::regrouped`), and when such a file has none or says
  another package, those with a file in its directory, by what Go's
  `os.SameFile` says of the directories. When a file may have lost
  an import, the packages with an error. When a file comes that is
  new to the view, the packages that lack an import: a file the view
  has not read, and one that was neither open nor on disk before,
  whatever the view read of it (`Presence::Came`). Any change to
  the package clause of a file, and a file that comes or goes,
  counts as a lost import, as in gopls. With each of them go the
  packages that import it, and theirs.
- A dropped package is remembered as stale by its ID with the paths
  to ask for: its own, and that of the package it is a test of when
  that is another (`Packages::stale`). A package made for a file is
  not remembered. A load forgets those whose ID it brings.
- Before a view is diagnosed in full, and before its packages are
  found for another reason (gopls's `awaitLoaded`), the stale ones
  are asked for (`diagnose::await_loaded`, `loading::again`; gopls's
  `reloadWorkspace`): one load with their paths in order, each once,
  and `GOPROXY=off`. A view of a folder without a module asks for
  `./` instead. A failure is logged with type 1, `reloading
  workspace: <error>` and the labels of the view. After it nothing
  is stale any more, the failure or not, but in a view of a folder
  without a module, which asks at every diagnosis for as long as a
  package stays away.
- The look at a changed file comes before that (`round.rs`) and only
  waits for the first load (`await_initialized`): a file that lost
  its package is asked about first, and its stale package after.

## The types of the packages of a view

Where gopls checks types, the server checks them with `gocheck`
(`checking.rs`, `crate::typecheck`) and tells the editor what gopls
tells of the errors of the parser and the checker:

- The look at changed files (`Round::fast`, gopls's
  `diagnoseChangedFiles`) checks, for each changed open file, the
  package of the view with the fewest files that holds it, and every
  file for the compiler of such a package gets what was found, also
  when that is nothing. It is told at once, as not final.
- The whole diagnosis (`diagnose::whole`) checks every package the
  view works on that has a file for the compiler which a list of the
  whole view would not leave out.
- A diagnostic of the checker has severity 1 and the source
  `compiler`; with a code it has the name of the code and
  `codeDescription.href`,
  `https://<linkTarget>/golang.org/x/tools/internal/typesinternal#<Code>`;
  the codes `UnusedVar` and `UnusedImport` have the tag 1. Related
  places are written for every editor, as gopls does, and only the
  words differ with the capability `relatedInformation`. A syntax
  error has the source `syntax`. The members are written in gopls's
  order: range, severity, code, codeDescription, source, message,
  tags, relatedInformation, data.
- The checked packages are kept with the view (`View::typed`) and a
  check is done again only when a text or a list it read has changed,
  so the whole diagnosis after the look at a changed file checks
  nothing twice.
- A package is left unchecked, with one log message of type 1
  `rgopls: checking the types of packages is not built yet` for a
  diagnosis, when `crate::typecheck` declines it, and when the `go`
  command said something is wrong with it or with a package below
  it: gopls tells that with the errors of types, which is not built.
- gopls then runs `go mod tidy` on a copy of each `go.mod` file and
  tells what it would change. The server does not, and logs with
  type 1 `rgopls: tidying go.mod files is not built yet` where that
  may be something: a `go.mod` of the view requires a module or
  cannot be read, or a package the view works on imports one that is
  missing (`checking::tidy`). Else `go mod tidy` changes nothing.

## Settings that change in a session with views

`workspace/didChangeConfiguration` reads the settings of the session
as without views, and then gopls's `DidChangeConfiguration` goes on
(`workspace::renew`):

- An editor with `workspace.configuration` is asked for the settings
  of each folder that has a view, in the order of the views. An
  answer that fails ends the request with its error. The settings of
  the session stay changed.
- The settings of a folder are those of the session as gopls copies
  them, with the editor's answer over them. gopls compares them with
  those the folder had by `reflect.DeepEqual`, and `Settings` is
  equal the same way (`Settings::inherited`): a map that the answer
  for the folder sets to nothing is another map than one that was
  never set. With no folder changed, nothing more happens, and an
  editor that is not asked never has a change.
- Else the `go` command is asked for the Go environment of every
  folder, three commands each. If it does not tell, the request ends
  with that error and the views stay.
- Then every view is made anew (`view::renew`, gopls's
  `UpdateFolders`): new numbers, `Created View` for each, snapshot 0,
  nothing loaded. What gopls remembers of views is not touched: a
  folder stays one with a view, and a file whose view it remembered
  stays a file of the view that went. A change to such a file is a
  change to no view (`changed::best`), until a diagnosis looks for
  the view of the open files, forgets the view that went and takes
  the first view for this once (`orphans::view_of`).
- The diagnosis under way is given up and one of all views starts
  (`round::start` with `After::Views`): the packages of each view are
  asked for at once, and each view is diagnosed after its
  `diagnosticsDelay`. What the views that went said is dropped when
  the files are next published.
- The user is told of an old Go among the new views
  (`view::check_go_versions`), before the request is answered.
- The files to watch are not registered again.
- With `verboseWorkDoneProgress`, the work `diagnosing unknown file
  modification` ends when the request and the diagnosis are over.

## Questions about a file

`textDocument/foldingRange` was the first,
`textDocument/selectionRange` the second and
`textDocument/documentSymbol` the third. What follows up to the kind
of the file holds for every question gopls answers with `FileOf`.

- gopls finds the view of the file first (`lookup::view_of`): the
  view it remembers for the URI, or else the first of the views that
  may hold the file that also builds it, or else the first that may
  hold it. For a file that no view may hold it waits for each view
  to load, in order, and takes the first that loaded a package of the
  file which the `go` command did not make for the file alone, or
  whose `builtin` file it is. The views after that one are not asked
  to load. When none has it, the first view answers.
- Without a view the answer is code 0, `no views`, and after
  `shutdown` it is `session is shut down`.
- The view is found for the cleaned URI, so `a/../b/x.go` is asked
  of the view of `b`.
- A Go file is parsed once for each text of it
  (`Session::go_file`), by the type check or by the first question
  about it, and every later question about the same text reads that
  parse: the tree a question walks is the one the check walked. An
  open file has a new text after every change. A file on disk has
  the text that was read first until the editor says that it
  changed, with a save, a close or `workspace/didChangeWatchedFiles`:
  gopls reads a file on disk once and waits to be told too. The
  parses of at most 4 MiB of text are kept (`parses::LIMIT`), the
  ones used last; one that went is read and parsed again. The place
  of an object in another file is counted in the text that was
  checked, as given, which is what gopls's `ObjectLocation` does.
- The view reads the file under the URI as it is written and knows
  it from then on, whether it is there or not: an editor that
  watches directories one by one is told of its directory at the
  next change, if the directory is in the folder. A file that is
  then opened under the same URI is not new to the view, and what
  it says of its package is compared with what the disk held
  (`changed::known`). Under another URI of the same file it is new.
- Only a Go file has folding ranges: one the editor opened as `go`,
  or one that is not open, or was opened in a language gopls has no
  name for, and ends in `.go`. For any other file the answer is
  `null`. Selection ranges answer code 0, `SelectionRange not
  supported for file of type <kind>`, with the kind as gopls names
  it: `go.mod`, `Go assembly`, `unknown FileKind(0)`, and `tmpl` for
  a file whose extension the setting `templateExtensions` names,
  with or without its dot (an empty one names a file without one).
  The kind is decided before the file is read.
- An open file is folded as the editor has it. Any other is read from
  disk, and Go's error for a file that cannot be read is the answer,
  with code 0: `stat <path>: no such file or directory`, `read
  <path>: is a directory`.
- The ranges are those of `crate::golang::folding`, for whole lines
  when the editor's `initialize` announced
  `textDocument.foldingRange.lineFoldingOnly`. No range is `null`,
  never an empty list. Each is written with `startLine`,
  `startCharacter`, `endLine`, `endCharacter` and, for comments and
  imports, `kind`.
- An open file is parsed with the line table its overlay keeps, so
  the text is read once. A keystroke in a file of 2,000 functions and
  the 24,001 ranges after it take 14.4 milliseconds here against 60.5
  for gopls, and 0.77 against 2.98 for 100 functions, with a peak of
  13 MB against 225 MB (median of five runs of 200 changes, each
  timed from the change to the answer over a pipe). The parse is not
  kept between two requests.
- Selection ranges are answered for each position in turn, and the
  first position that is not in the file makes the answer Go's error
  for it, code 0, such as `line number 12 out of range 0-10` or
  `column is beyond end of line`. No positions, or a list that is
  `null` or missing, is the answer `[]`.
- A file with a syntax error gets the selection ranges of the tree
  gopls's repair makes (`crate::golang::mend`). Two cases are refused
  with code 0. Where the repair still adds text in its tenth round,
  gopls logs a diff of that text and answers; here the answer is
  `rgopls: selection ranges in a file that gopls changes ten times are
  not built yet`. Where a node of the repaired tree has no place in
  the file, gopls's error names positions of its own file set, which
  change from run to run; here it is `rgopls: a node of the mended
  tree has no place in the file`.
- Document symbols are a tree of `DocumentSymbol` (`name`, `detail`
  when there is one, `kind`, `range`, `selectionRange`, `children`
  when there are some) for an editor whose `initialize` announced
  `textDocument.documentSymbol.hierarchicalDocumentSymbolSupport`,
  and before `initialize`. Any other editor gets the top symbols
  alone as `SymbolInformation`: `location` with the URI as gopls
  writes it back, `name`, `kind`. No symbols is `[]`. A file that is
  no Go file is `null`. A Go file that cannot be read is `null` too,
  and gopls logs with type 1 `DocumentSymbols failed: getting file
  for DocumentSymbols: <Go's error>`. A template by the setting
  `templateExtensions` is read for gopls's parser of templates: when
  it cannot be read the log is `DocumentSymbols failed: <Go's
  error>`, when it has no `{{` the answer is `[]`, and else the
  answer is code 0, `rgopls: document symbols of template files are
  not built yet`. A broken Go file gets the symbols of its repaired
  tree. A keystroke in a file of 2,000 functions and the symbols after
  it take 3.7 ms here against 10.2 for gopls, and 0.26 against 1.62
  for 100 functions (best median of five runs of 200 changes, over a
  pipe, with a client that does not decode the answer, which costs
  about 6 ms in Python for 2,000 symbols).
- Formatting (`textDocument/formatting`) answers the edits from the
  text to its formatted form, `[]` when there are none, each a
  `range` and a `newText`, in the order of the text. A Go file is
  formatted by `gofmt::source`. A Go file with a syntax error is
  formatted from the text as given, which fails with Go's text of
  the error list, code 0, unless gofmt reads it as a list of
  declarations, and then the edits are those from the text gopls
  repaired (`golang::File::src`), as in gopls. A `go.mod` or
  `go.work` file is parsed as gopls's `ParseMod` and `ParseWork`
  do, under its path, and a parse error is the answer, code 0, with
  Go's lines `<path>:<line>: <message>`. Any other kind is `null`.
  Go's diff counts a byte that is not UTF-8 as three, so a later
  edit is off, and one that ends past the text is gopls's error
  `end: invalid offset <n> (want 0-<len>)`; only a file on disk can
  have such a byte. With the setting `gofumpt` a Go file without
  errors answers code 0, `rgopls: formatting with gofumpt is not
  built yet`: gopls runs gofumpt, which is not ported.
- An answer deeper than Go's encoder writes, a selection 9,997 nodes
  deep, is not sent at all, and gopls logs why with type 1 (see
  `crates/jsonrpc`). The request is never answered.
- gopls diagnoses beside its requests from the moment a change is
  taken in. So a request about a file first makes the steps of the
  diagnosis that are due by now (`lookup::asked`): the look at the
  changed files has happened when a request comes that the editor
  sent after the answer to the change. That shows in the numbers of
  the loads.
- `textDocument/documentHighlight` and the other requests about a
  place take gopls's own `range` beside the `position`
  (`lookup::place`, which such a request starts with): a range that is missing or all zero is the
  position, and a position outside the range is code 0, `position
  <line>:<character> is outside the provided range
  <line>:<character>-<line>:<character>.`, before anything else is
  looked at.
- Highlights (`highlight.rs`): a file of a kind other than Go,
  assembly or template answers `null`. For a Go file gopls takes the
  package of the file with the fewest files for the compiler that is
  not made for the test of another package, after it asked the `go`
  command about a file without a package (`checking::package_of`,
  `orphans::seek`), and checks its types. The package is looked up
  by the name of the file as the editor wrote it, so a file named
  the long way round, `lib/../a.go`, has none. A file that still has no
  package is logged with type 1, `no highlight: getting package for
  Highlight: no package metadata for file <URI>`, and the answer is
  `null`. So is a selection that is not in the file, with gopls's
  words for the position. No highlights are `null` too, never an
  empty list. Each highlight is `{"range":...,"kind":n}` with 1 for
  text, 2 for a read and 3 for a write. gopls writes them in the
  order of a Go map; here they are in the order of the text. The
  package is checked when the request comes unless a check of it
  stands that kept what the checker found (`Typed::inspect`), so a
  keystroke and the highlights after it cost one check of the
  package: 0.34 ms here against 2.32 for gopls in a file of 100
  functions, 3.58 against 17.05 for 2,000, and 2.87 against 9.39 in
  a package of 20 files of 100, where every file is parsed again;
  peak 6, 21 and 19 MB against 127, 185 and 160 (best median of five
  runs of 100 changes, over a pipe, both with the same answers).

- Definitions (`definition.rs`): a template or assembly file is
  refused, and a file of any other kind but Go is code 0, `can't
  find definitions for file type <kind>`. For a Go file the package
  is found and checked as for highlights; a file without one is code
  0, `no package metadata for file <URI>`, and so is a selection
  that is not in the file, with gopls's words. The answer is a list
  of `{"uri":...,"range":...}` or `null`, never an empty list. An
  import path leads to every file for the compiler of the imported
  package that can be read, each from its `package` to the end of
  its imports or of its name; an import that the `go` command did
  not list, or listed without a package, is `failed to resolve
  import "<path>"`, and a package without such a file, as `unsafe`
  is when its file is not Go's, `package "<id>" has no readable
  files`. The package name leads to the name in the first file of
  the package with a package comment, or else in the file itself.
  An object leads to its name in the file that declares it, found
  by the position the checker gave it (`Typed::place`) in the text
  the file has now: a file on disk that gopls mended is named at the
  offsets of the mended text, as in gopls. The name of an import is
  as long as the quoted path when it is the name of the package,
  which is gopls's guess that the name is not written; where it is
  written the range is wrong in the same way. A built-in leads to
  the file of the package `builtin` that the view loaded, or the
  first Go file of the package `unsafe`, read as the editor has it;
  a name it does not declare is `internal error: no object for
  <name>`. A function without a body leads to its `TEXT` line in the
  first assembly file of the package that has one, or `can't find
  non-Go definition of <name>`.

- Type definitions (`definition.rs`): a file of any kind but Go is
  code 0, `can't find type definitions for file type <kind>`,
  assembly and templates too. For a Go file the package is found and
  checked as for definitions. The type is that of the innermost
  expression around the selection that has one, the type of the
  object for a name (the operand for the name of `switch v :=
  x.(type)`); none is `no enclosing expression has a type`. Its names
  are gopls's `typeToObjects`: the defined type or alias, through
  pointers, slices, arrays and channels, the results of a function,
  each part of a tuple, and the universe's name of a basic type. A
  type without names is `cannot find type name(s) from type <type>`,
  with the type written with full package paths. Each name leads
  where a definition of the object leads, a built-in to the file of
  the package `builtin`.

- Implementations (`implementation.rs`): a file of any kind but Go
  answers `null`. For a Go file the package is found and checked as
  for definitions, and so is every package the search walks; one
  that is not checked is refused by name. A file that gopls's repair
  changes ten times, a place gopls cannot name and `error` in a view
  without the package `builtin` are refused by name too. The answers
  are sorted and each is given once.

- Renamings (`rename/`): a file of any kind but Go is code 0,
  `cannot rename in file of type <kind>`, for both requests.
  `prepareRename` at the name of the package clause needs an editor
  that lists `rename` among its `workspace.workspaceEdit
  .resourceOperations`, and a package that is not `main`, not a test
  outside its package, has a module and is not its root; it offers
  the name with the path of the package. Anywhere else it takes the
  narrowest package of the file, and answers `null` without an error
  where gopls offers nothing: no package, a selection outside the
  file, no object, a built-in, `_`, an embedded field away from its
  declaration. `rename` takes the narrowest package for its first
  checks (no package, a selection outside the file, `can't find
  cursor for selection`, `invalid identifier to rename: "<name>"`),
  then the package of the file with the most files that is not
  between a test and its package. It answers `old and new names are
  the same: <name>`, gopls's words for what cannot be renamed, the
  conflicts of the checks, or `{"documentChanges":[...]}`, each file
  with the version the editor has of it or 0, its edits sorted and
  each once; no edit is `{}`. At the name of a package clause
  `rename` moves the package: a name to the directory of that name
  beside its own, a path to that path in its module, with gopls's
  checks and words; it edits the package clauses, the imports of the
  package and the names they give it, and the `replace` lines that
  name its directory, then renames its files, or its directory with
  `renameMovesSubpackages`, and deletes the old directory where
  gopls does. An embedded field at its declaration
  renames the type it names, found where a definition finds it. A
  name with an object path is renamed in every package of the file
  that declares it and every package that imports one of those,
  directly or, for a type of the package scope, a field or a method,
  through others, the user's own or not, but for those between a
  test and its package: after the packages a change made stale are
  asked for, each is checked after those it imports, the name is
  found there by its package path and object path, and the first
  package with a conflict stops the renaming. The embedded fields a
  type is renamed with are looked for in the packages after.
- Hovers (`hover.rs`): a file of a kind without hovers answers
  `null`. For a Go file the package is found and checked as for
  highlights; a file without one is code 0, `no package metadata for
  file <URI>`, and so is a selection that is not in the file, with
  gopls's words. gopls looks at the selection in this order: the
  name of the package clause, an embed directive, a linkname
  directive, a doc link, the imports, then the innermost node: a
  `return`, a clause of a type switch, an expression that is no
  name, and at last the object of a name. On a `return` the answer
  is `returns (T1, T2)`, the types of the results of the innermost
  function, each as Go's printer writes it with no configuration and
  a file set of its own: a struct over several lines comes out with
  its line feeds and without its blanks. The range is the statement.
  An expression that is no name and has a type and no value gets
  its type as documentation, written as the file would write it
  (x/tools' `FileQualifier`: no package for its own, the name the
  file's last import of a path gives it, nothing for a dot, else the
  name of the package), and the kind of expression as the first
  sentence (x/tools' `NodeDescription`, such as `binary + operation`
  or `function call (or conversion)`), with no signature; the range
  is the expression.
  A variable gets its `types.ObjectString` with the file qualifier as
  the signature and the one line, the text of its doc comment
  (gopls's `chooseDocComment`) as documentation, its first sentence
  (Go's `doc.Synopsis`) and a link: `[`pkg.name` on T](https://T/path#name)`
  in Markdown, nothing in plain text and the bare address in any other
  format, for an exported package-level variable, or for a field of
  an exported named receiver that the innermost enclosing selector
  reaches, as `(pkg.Recv).name`. No link when `linksInHover` is off,
  `linkTarget` is empty, `GOPRIVATE` matches the path or the package is
  a test variant; a module with a version names `path@version`. A
  field gets `field name T` and, after the one line is taken, ` //
  through T1, T2` where the selector around it goes through embedded
  fields, its tag as written, and at its declaration in the hovered
  file ` // size=S, class=C, offset=O` (a number from ten on written
  `N (0xN)`, the class only where Go's allocator rounds the size up,
  no size or offset past a type that holds a type parameter of its
  own). Its link names the type whose declaration holds it when that
  is exported, else the last exported type on the way of the selector
  around it. A function gets `func name(params) results`, a method
  `func (r T) name(params) results` with the name of its receiver (none
  for `_` or no name, `interface` for a receiver that is an interface
  type) and the same ` // through` comment; its link names the type
  of its receiver when that is exported, else the type the selector
  finds. A constant gets `const name T = V`: `V` is Go's short text
  of the value, or for a constant that is not a string the expression
  that declares it as Go's printer writes it with the lines of its
  file, with the value after ` // ` where the two differ. At a use
  of a generic function the signature is that of the instance, then
  ` // ` and the generic type, on a line of its own where the
  instance's text is longer than 60 bytes (the one line keeps the
  generic text); a
  `time.Duration` shows the duration there. A label gets `label name`
  and no link. The variable of a type-switch case gets `var v T`, its
  type in that clause, with no package. A type gets its declaration
  as Go's `format.Node` prints the spec without its doc and line
  comments (the comments of fields stay), with ` // size=S (N%
  wasted), class=C` at the end of the first line at its declaration
  in the hovered file (the waste where sorting the fields from the
  largest down saves a fifth or more), then, after the doc comment,
  the fields its embedded fields promote as a table and the methods
  of its pointer (of itself for an interface or a pointer type) that
  the package sees, less those an interface names one to a line,
  each fenced apart; an alias of a defined type adds the declaration
  of that type after a blank line, but not to the signature, which
  is the declaration and the methods (what `Structured` and
  `NoDocumentation` show). A type parameter gets `type parameter P C`.
  The name of the package clause gets `package name`, the doc comment
  of the first file of the package for the compiler that has one, and
  below it ` - Package path: P` (not for files named on a command
  line), ` - Module: M` and ` - Language version: goV`, `(current
  file)` after `version` where a build constraint gives the file
  another Go version than its package; the range is the name. An
  import, from its name to the end of its path, gets `package name`
  and the doc comment of the package it imports, with the range of
  the path, or code 0 and `no package data for import "path"` where
  the go command did not list it. A name that stands for an imported
  package gets the same with a link to the package,
  `[`name` on T](https://T/path)`, dropped as for other links, or
  code 0 and `no package data for <uri of the file>`. None of the
  three has a one line.
  A `case` or `default` of a type switch over a defined interface
  (or an alias of one) of a package gets the types that reach it and
  no clause before it: nil and the defined types of the package of
  the interface that the hovered package can name and that implement
  it, by value or else by pointer, in the order of their names,
  written without packages. The signature, the one line and the
  first sentence are `matches at least T1, T2, T3 + N more`
  (`at least` gone when the interface has an unexported method, and
  `matches no types from path` when none reach it) and the
  documentation lists each type on a line of its own. A clause of
  concrete types that some type reaches answers `null`, and so does
  a switch over an interface that is no named type of a package
  (`error`, `any`). The range is the keyword to the colon.
  An expression that is no name and has a value gets Go's short text
  of the value as the first sentence and the documentation, with the
  range of the expression; a literal shows only the character it
  stands for (`'a', U+0061, LATIN SMALL LETTER A`: the character
  where Go prints it, the code point, and the name x/text gives it,
  without its angle brackets), a whole number written to another
  base its decimal value and, in hexadecimal, the character of that
  code point, and a string the character of the escape sequence at
  the selection, with the range of the sequence. A rune literal that
  is no character of UTF-8 answers code 0, `rune error`.
  A function without results, a node that is no name and no
  expression, an expression the checker gave no type, and a literal
  that says what it is (a decimal number, a float, a string without
  an escape sequence at the selection) answer `null`. The answer is
  `{"contents":{"kind":K,"value":V},"range":R}`: `K` is the first
  format of the editor's `textDocument.hover.contentFormat`, whatever
  it says, or `markdown` without one; `V` is, by the setting
  `hoverKind` of the folder, the one line (`SingleLine`, empty so
  far), the signature (`NoDocumentation`, fenced as Go code only
  when `K` is `markdown`), the signature and the first sentence
  (`SynopsisDocumentation`) or the documentation
  (`FullDocumentation`, the default), or the JSON of gopls's result
  with its seven members (`Structured`). With `markdown` the
  sentence or the documentation is read as a doc comment and written
  as Markdown (`doccomment`), so a type comes out with a backslash
  before each `[`, `*`, `_` and `<` and a line feed after it, and a
  rule goes between a signature and it.

- References (`references.rs`, `package_references.rs`): a file of
  a kind other than Go,
  `go.mod`, assembly or template answers `null`, and a Go file a
  list, `[]` when it is empty. The declarations come first when
  `context.includeDeclaration` asks for them, then the rest, each
  part in the order of the URIs as strings and then of the ranges,
  and a location that follows an equal one is dropped. A selection
  within the name of the package clause, ends included, asks about
  the package (`header::names_package`), anything else about an
  object; a file whose package clause does not parse asks about the
  package exactly when the selection is outside the file.
  For a package gopls takes the packages of the file in the order
  of `Packages::variants`, `found no package containing <URI>`
  without one. The first is the package asked about; when it is
  made for a test and the file is a test file, the package under
  test is asked about instead, found through the first file of the
  first that is no test file, and the test outside a package has
  none. The references are the imports of that package in the
  files of the packages the view works on that import it, each from
  the name of the import or its path to the end of the path, and as
  declarations the name in the package clause of each file of the
  last of the packages of the file, the one with the most files.
  For an object the package is found and checked as for highlights
  and the object is the first of gopls's `objectsAt`
  (`golang::objects::at`): `no identifier found`, `no object
  found for "<name>"` and `no object found for import <path>` are
  gopls's words, and an object of the universe or of package
  `unsafe` is `references to builtin "<name>" are not supported`.
  The search goes by the file and the offset of the declaration in
  every package of that file but those between a test and its
  package (`no packages for file "<URI>"` without one), where the
  object is found again and its uses are collected in every file of
  the package. If the object is exported and has an object path
  (`golang::objectpath`), the packages the view works on that import
  one of those packages are searched too, the direct importers for
  an object of the package scope and all that reach it otherwise,
  for identifiers that use an object of that package path and
  object path. For an exported method the search widens first
  (`correspond.rs`, gopls's `expandMethodSearch`): every method of a
  type of a package the view works on that has the method's name and
  whose receiver implements, or is implemented by, the method's
  receiver through an interface is searched for too, its own package
  by name and implements, and its importers by its object path.
  Proof of methods, 2026-12-18: the seed sessions of
  `referencedm.tsv`, `referencedma.tsv` and `referencedml.tsv` and
  5,006 random sessions of `record.sh referencedm` (71,504 answers)
  are gopls's or refused by name, but one that differs in when a
  diagnosis comes. Speed, three runs, a keystroke then the
  references to an interface method in a file of 100 types: 1.8 ms
  against 8.0 for gopls. Before gopls looks for importers it asks for the
  packages a change made stale (`diagnose::await_loaded`), for a
  package and for an object alike.
  Each package is checked right before its files are read, the
  importers after the packages they import, because a check of a
  closed package is a new one with new objects; a file whose text
  does not hold the name is not parsed, and an importer without
  such a file is not checked.

- Semantic tokens (`semantic.rs`): with the setting `semanticTokens`
  off, and for a file of a kind other than Go or template, the
  answer is `{"data":[]}`. For a Go file the package is found and
  checked as for highlights; a file without one is code 0, `no
  package metadata for file <URI>`, a range outside the file gopls's
  words for it, and a part over 100,000 bytes `semantic tokens: range
  <path> too large (<n> > 100000)`. The answer is
  `{"resultId":<time>,"data":[...]}`, five numbers a token in the
  order of the text, each kind by its place in the legend among
  those the editor's `textDocument.semanticTokens.tokenTypes` lists
  and `semanticTokenTypes` does not turn off (`noSemanticString`
  and `noSemanticNumber` turn off strings and numbers), each
  modifier a bit by the same rule, and no `shadowing` in the file of
  package `builtin`. A token of a kind the editor does not take is
  left out, and the next is placed from the one before it.
  The walk runs inside `gotypes::settled`, since Go expands an
  instance when the walk first asks for its underlying type (an
  alias of `Pair[int, int]` is a `struct`), and the tokens are sorted
  with `gosort`, Go's unstable sort, since a repaired file can start
  two tokens at one place.
  Proof, 2026-12-18: the 27 seed sessions of `tokened.tsv` and
  `tokenedt.tsv` ask for the tokens of ten files, whole and at each
  line, with settings and editors that take fewer kinds: all answers
  are gopls's but the file of package `unsafe`, refused by name. 5,000
  random sessions of `record.sh tokened` (72,289 answers) are
  gopls's or refused by name; they found the two faults above, now
  seeds (`tokenedUnknown`, `tokenedBrokenLib`). `tokenedUnknown` also
  puts names that resolve to nothing in each place `unkIdent` tells
  apart and link definitions in a comment; a break round of 36 found 5 survivors that only it
  catches (4 more change no answer: a bad node has no children,
  `under` never gives an alias, `token` drops what the walk's cut
  lets through). All nine marker tests of tokens pass. Speed, three
  runs, a keystroke then the tokens of a file of 100 types with
  methods: 3.6 ms against 10.7 for gopls.

- Workspace symbols (`wsymbol.rs`): an empty query answers `null`
  before anything is loaded. Otherwise each view in turn asks for its
  stale packages and gives its files: those of the packages it works
  on, or of all its packages with `symbolScope` `all`, less those
  between a test and its package, the user's own first and then the
  widest; a file counts once, for the first package of the first view
  that lists it, and the folder's `directoryFilters` (without the
  module cache) judge its path below the folder. The symbols of each
  file are found once per parse (`golang::File::workspace_symbols`).
  The answer is the 100 best `SymbolInformation` with the package
  path as `containerName`, or `null`. A file that cannot be read is
  refused by name (`rgopls: workspace symbols with a file that cannot
  be read are not built yet`), where gopls fails the request.
  Proof, 2026-12-19: the 41 seed sessions of `sought*.tsv` and 5,012
  random sessions of `record.sh sought` (45,716 answers) are gopls's;
  one random session lost step in the replay under load and agrees
  alone. Speed, three runs: a keystroke then a query takes 0.7 ms
  against 1.5 for gopls in a file of 100 types, 10.1 against 15.9 in
  20 such files, 15.6 against 20.3 in one file of 2,000; the query
  alone over 20 files 1.4 against 1.7.

## Files in a session with views

Once a folder has a view, a change to the files is gopls's
`Session.DidModifyFiles` (`changed.rs`) and the diagnosis that follows
it is `diagnoseChangedViews` (`round.rs`).

- The open files take the change as they do without a view. Then
  every view gets its next snapshot, whose number its log messages
  carry (`snapshot=<n>`), whatever the change was. A view whose
  packages are to be asked for anew is asked first, under the number
  it had and for the files as they were (`Invalidate` waits for
  `AwaitInitialized`), so a change that follows a saved `go.mod`
  faster than the `diagnosticsDelay` waits for a load. A change that
  is refused (`Session::refused`) asks nothing.
- gopls chooses its views anew, from the folders and the open files,
  when a file is opened or closed, when a `go.mod` or `go.work` is
  saved, and when a `didChange` gives an open Go or assembly file
  other build constraints. It forgets the URIs it remembers, keeps
  each view whose folder and definition stay, makes one for each new
  definition and drops the rest (`view::regroup`): a file for another
  system or processor, a module inside the folder's, a directory
  below a folder without a module. The folders are those of the
  views, each once: views share their folder (`Arc<Folder>`) as gopls
  shares its `Folder`, so after a change of settings that made the
  views anew, one folder of each view it had, they count apart. A new
  view asks for its packages at once, as gopls starts that load when
  it makes the view, and it takes no part in the change that made it:
  it saw the files as they are now, only its snapshot moves on. A
  view that goes is left to the diagnosis under way.
- The view of a changed file is the first of the views that may hold
  it that also builds it, or else the first that may hold it
  (`changed::best`), remembered by the URI as written.
- A view is diagnosed after a change if it is the view of a changed
  file, if the views were chosen anew, if the change is to a `go.mod`
  or `go.work` the view reads, or if a Go file the view has seen now
  says something else of its package: another name, an import that
  came or went, other build constraints (`head::regrouped`). A view has
  seen a file that was open, and one that something was said of. Such
  a file is asked about again, and so is every file, with all the
  packages, after a `go.mod` of the view or the `go.sum` beside one
  that was open with another text than the disk has is saved or
  closed. A file that closes is compared with the disk by its text,
  whatever the editor saved (`Overlay::equals`), and sums that are
  opened with the text of the disk count as changed for a view the
  file is new to (`OnDisk::Held`, `changed::is_new`): gopls compares
  with what the view read before, and that is nothing. gopls means
  the `go.work.sum` beside the `go.work` file to
  count too, but compares one directory with the slash that ends it
  and the other without, so that it counts in the root alone. Every
  view does the same after any change to a file whose URI ends in
  `/vendor/modules.txt`, an open or a close too.
- With `diagnosticsTrigger` at `Save`, a `didChange` diagnoses no
  view, and the views it would have diagnosed wait for the next
  change of another kind.
- A new change gives up the diagnosis before it. `shutdown` drops it.
- Each view is diagnosed on its own. With a `diagnosticsDelay` above
  zero and changed files, the view first looks for the package of
  each changed file that is open and that the `go` command would not
  leave out (`View::ignores`: a part of the path below a module or
  below `GOMODCACHE`, or below `src` of a `GOPATH` entry for a view
  without modules, that starts with `.` or `_` or is `testdata`),
  then waits for the delay. Then comes the whole diagnosis
  (`diagnose::whole`): the `go.work` and `go.mod` files, the load if
  the view has none, the error of the load, and what the view says of
  every file the store knows. A view without changed files has
  nothing to look for, and waits for the delay at once.
- The look for the package of a file (`orphans::seek`, gopls's
  `MetadataForFile`) is a load of its own, once for each file until
  something makes the file worth asking about again. It uses up a
  number also when nothing is asked: for a file that is no Go or
  assembly file by its language, or that cannot be read. The query is
  `file=<path>`, or the path alone for a file that is a program of
  its own (`constrained::is_standalone`): package `main` and a build
  constraint that fails without the tags of the setting
  `standaloneTags` and may hold with them, whatever the other tags
  are. The constraint is the last `//go:build` line before the
  package name, or else all `// +build` lines together. The command
  gets `GOPROXY=off`, and the failure is logged as `MetadataForFile:
  <error>`. A view of one directory first loads its packages if they
  are to be asked for anew, and asks for its directory again while a
  package is stale (`await_loaded`).
- Every load hands the `go` command the open files whose text is not
  what the disk holds (`crate::load`, `-overlay`). A file that was
  saved, or opened with the text on disk, is none of them.
- The error of a load is shown for as long as files are open
  (`status.rs`). The first one is logged with type 1, `errors loading
  workspace: <error>` and the labels of the view, and starts the work
  `Error loading workspace` with the error on one line. A later
  diagnosis with an error is news of that work (`report`, with
  `percentage` 0), one without ends it with `Done.`. With no file
  open there is no error to show.
- After the views, the open files without a package
  (`orphans::diagnose`). Each is looked at in its view, found under
  its cleaned URI, or in the first view if none may hold it. A Go
  file with a package name there gets a diagnostic of severity 2 and
  source `go list` at the name, in the words of "The packages of a
  view". Without any view it is the diagnostic of "Files and folders
  without a view".
- With `verboseWorkDoneProgress` the work of a change ends when both
  the request and the diagnosis are over.
- The files to watch are registered again beside the diagnosis, while
  the request waits for the editor's answer.

## Commands

`workspace/executeCommand` (`command.rs`) is gopls's
`server.ExecuteCommand`:

- With `verboseWorkDoneProgress` every command is work titled with
  its name, `Verbose: running command...`, that ends with `Done.`
  before the answer, also for a command gopls does not have.
- A command gopls does not list is code 0, `<name> is not a
  supported command`. A last argument that Go decodes into a struct
  with a `source` string that is not empty, by any case of the name,
  is dropped. The arguments of `gopls.apply_fix` and `gopls.lsp` are
  one: else `DecodeArgs: expected 1 input arguments, got <n> JSON
  arguments`, and Go's decoding error for one that does not fit.
- `gopls.apply_fix` finds the view of the file, then the fix (`no
  suggested fix function for <fix>`), then the package of the file
  (`no package metadata for file <URI>`, also for a `go.mod`), then
  the range, and runs the fix, whose error is the answer. With
  `ResolveEdits` the answer is the edits; else no edits answer `null`
  at once, and other edits go to the editor as
  `{"edit":<WorkspaceEdit>}` in `workspace/applyEdit`. gopls waits
  for that answer whatever becomes of the request, and answers
  `null`, the editor's error, or `edits not applied because of
  <failureReason>`.
- `gopls.lsp` calls a method of the server with `param`: one gopls
  does not have is `method <name> does not exist`, and parameters
  that do not fit are a parse error, -32700. `command/resolve` gives
  back the command of a command that asks the user nothing, with its
  arguments compacted and `<`, `>` and `&` escaped as Go writes JSON.
- `codeAction/resolve` keeps the command an action came with unless
  running the command of its `data` fails, which puts that one in its
  place.

## Differences from gopls

- Only what is listed above is built. A method that gopls has and this
  does not is answered with code 0 and `rgopls: the method "<Function>"
  is not built yet`. Of the questions about Go code only folding
  ranges, selection ranges, document symbols, formatting,
  highlights, definitions, type definitions, references, hovers,
  implementations, renamings, semantic tokens and workspace symbols
  are answered.
- Semantic tokens answer code 0 where they are not built: `rgopls:
  semantic tokens in template files are not built yet`, the message
  for a package that is not checked (the file of package `unsafe`),
  and `rgopls: semantic tokens in a file that gopls changes ten times
  are not built yet`. The result id is the time in UTC without
  gopls's monotonic reading; no editor reads it.
- Renamings answer code 0 where they are not built: `rgopls:
  renaming a package is not built yet` at the name of a package
  clause, `rgopls: changing a signature by renaming is not built
  yet` at the `func` of a declaration, `rgopls: renaming methods is
  not built yet`, the
  message for a package that is not checked, `rgopls: renaming in a
  file that gopls changes ten times is not built yet`, and `rgopls:
  renamings that gopls cannot place are not built yet`. gopls lists
  the files of a renaming in the order of a Go map; here they are in
  the order of their URIs. gopls goes through the packages of a
  renaming in an order it takes from Go maps where no package
  imports the other; here they come in the order of their IDs, each
  after its imports. Where two such packages both have a conflict,
  gopls names either.
- Highlights answer code 0 where they are not built: `rgopls:
  highlights in assembly files are not built yet` and `rgopls:
  highlights in template files are not built yet` for files gopls
  reads with parsers of its own, `rgopls: checking the types of
  packages is not built yet` for a package that is not checked here
  (one that uses a generic function or has `import "C"`, one the `go` command
  found something wrong with, and a file that is not among the files
  for the compiler of its package), `rgopls: highlights in a file
  that gopls changes ten times are not built yet`, and `rgopls: a
  node of the mended tree has no place in the file`, where gopls
  logs a position of its file set.
- gopls answers highlights in the order of a Go map, which differs
  from run to run. Here they are in the order of the text.
- Hovers answer code 0 where they are not built, which is nearly
  everywhere gopls shows something: `rgopls: hovers in assembly
  files are not built yet`, and so for template, `go.mod` and
  `go.work` files; the message
  for a package that is not checked; `rgopls: hovers of linkname directives`,
  `of embed directives` and `of doc links in comments`, for the same
  selections as with definitions; `rgopls: hovers of
  type-switch cases with a type parameter or no type` (gopls fails
  on a case without a type and asks a type parameter for its
  terms), `of built-ins without the
  package builtin` (a view that did not load it, where gopls says
  `no builtin package for view` with the folder), `of names
  whose doc comment may hold a doc link` (any `[` in the comment), `of
  exported names of the standard library` (exported package-level
  names, fields and methods of a package outside every module whose
  path has no dot), and the links of the
  documentation viewer of gopls (`linksInHover` set to `gopls`);
  `rgopls: hovers in a file that gopls changes ten times are not
  built yet`; the message for a node without a place; and `rgopls:
  hovers of types that nest too deep to print are not built yet`,
  which no test reaches.
- Definitions answer code 0 where they are not built: `rgopls:
  definitions in assembly files are not built yet` and `rgopls:
  definitions in template files are not built yet`; the message for
  a package that is not checked; `rgopls: definitions of linkname
  directives are not built yet` for any selection on a line that
  starts with `//go:linkname`, `rgopls: definitions of embed
  directives are not built yet` for one that starts with
  `//go:embed`, and `rgopls: definitions of doc links in comments
  are not built yet` for any selection in a comment group with a
  `[`, each of which gopls answers when the selection is not in the
  directive's argument or in a link; `rgopls: definitions in a file
  that gopls changes ten times are not built yet`; and where gopls
  answers with positions of its file set or reports a bug: the
  message for a node without a place, `rgopls: definitions in a file
  without a package clause are not built yet` for an import or a
  package name that leads to such a file, and `rgopls: definitions
  of objects without a place in a file are not built yet`. A
  built-in in a view that did not load the package `builtin` is
  `rgopls: definitions of built-ins without the package builtin are
  not built yet`, where gopls says `no builtin package for view
  <name>` with the name the editor gave the folder. Where gopls dies
  because the file of the built-ins has no method of `error`, the
  answer is `rgopls: gopls dies of a builtin file without the method
  of error`.
- References answer code 0 where they are not built: `rgopls:
  references in assembly files are not built yet`, `rgopls:
  references in template files are not built yet` and `rgopls:
  references in go.mod files are not built yet`; the message for a
  package that is not checked, also when it is only one of the
  packages to search; `rgopls: references in
  packages with assembly files are not built yet` for an object of
  a package scope when a package to search lists assembly files,
  which gopls reads for such names; `rgopls: references to objects
  of generic types are not built yet` for an object made for an
  instance; `rgopls: references in a file that gopls changes ten
  times are not built yet`; the message for a node without a place;
  and `rgopls: references to objects without a place in a file are
  not built yet`.
- A file on disk is read when a definition leads to it. gopls keeps
  the text it read for the check until it is told of a change, so a
  file that changed on disk without a word to the server is named at
  the old offsets in the old text there, and in the new text here.
- `initialize` reads the capabilities named above, the settings and
  the folders from its parameters and nothing else.
- A view is built up to the types of its packages. Where
  gopls goes further, the server logs with type 1 that it does not,
  and carries on as if nothing were there:
  `rgopls: checking the types of packages is not built yet` where
  gopls checks types that are not checked here ("The types of the
  packages of a view", and always for a package made for a file),
  `rgopls: tidying go.mod files is not built yet`, `rgopls: views made
  for open files are not built yet` when gopls would choose other views than the folders
  have because of an open file (a file for another system, one in a
  module below the folder's, one that no view of a workspace builds),
  `rgopls: files that change on disk in a session with views are not
  built yet` for a `didChangeWatchedFiles`, `rgopls: saved files in a
  view with workspaceFiles are not built yet` for a `didSave` while a
  view has the setting `workspaceFiles`, `rgopls: errors of the go
  command about a module are not built yet` for an error that names a module with its
  version or is one of the three gopls has fixes for, `rgopls: the
  setting vulncheck is not built yet` for `Imports`, `rgopls:
  template files in a folder are not built yet` when the setting
  `templateExtensions` finds a file, `rgopls: a driver that lists
  packages is not built yet`, and `rgopls: the setting fileWatcher is
  not built yet` for a session with views.
- gopls's analyzers are not run, and nothing is logged of that,
  because most say nothing of most code and a message with every
  diagnosis would be an error in every session. So the whole
  diagnosis lacks what they add: diagnostics with a source of their
  own, such as `unreachable code`, and one change to a diagnostic of
  the checker: gopls takes the tag 1 from `declared and not used`
  where its fix is more than a deletion (a variable that is assigned
  the result of a call, say). The four analyzers that go by errors
  of types (`unusedvariable`, `fillreturns`, `nonewvars`,
  `noresultvalues`) are the next slice.
- gopls sorts the diagnostics of a file by range, source and words
  with a sort that is not stable, after it walked a map for them. Two
  with the same three, such as the two parts of one error at one
  place, come in either order from run to run. Here they keep the
  order of the checker.
- A package whose file has its first syntax error below a `//line`
  comment that names a file is not checked (`File::displaced`).
  gopls looks for the error in the file of that name: it logs
  `unable to compute positions for parse errors: no parsed file for
  <uri> in <package>` once or twice, by chance, or puts the error
  into another file of the package.
- gopls loads and diagnoses each new view from goroutines of its own
  while it goes on to the next folder. Here one view is made, diagnosed
  and loaded before the next. The messages are the same, and their
  order within a request differs, as it does in gopls from run to run.
  gopls registers what to watch as soon as the last view of a request
  has tried to load, while that view may still be diagnosed, so
  whether the directories of the files that the diagnosis reads from
  the store are watched one by one at once, or only with the next
  registration, differs from run to run. Here every view is diagnosed
  before the registration, so they are watched at once. The random
  sessions of the recorder keep clear of that case, and a seed has
  the view before the last, which gopls has diagnosed by then.
  The same holds for a view made while files are open and no work
  `Error loading workspace` is shown: gopls asks for the token of
  that work and registers what to watch in either order. Here the
  token is asked for first. The seeds show the work before such a
  view is made with patterns to watch.
  A file that is opened while no folder has a view brings a view of
  its directory, and gopls diagnoses that view while it takes the
  file in: in one run of five it tells what the view says of the
  files on disk first, in the others the open file is first. Here the
  view is always diagnosed first, which shows when the file is a
  `go.mod` whose text is not the one on disk.
  When settings make several views anew, gopls asks for the packages
  of all at once and numbers the loads as they come. Here they are
  asked for in the order of the views. The seeds have one view.
- A load is neither cancelled nor given up after ten minutes.
- gopls lists the folders it has no view of, and sends the diagnostics
  of several files, in the order of a Go map, which changes from run
  to run. Here folders come in the order they were first tried and
  files in the order of their URIs. gopls also looks at the open
  files without a package in the order of a Go map, which shows in
  the numbers of the loads when it asks about two in one diagnosis:
  after a view was asked for everything anew, and in a view of one
  directory with a stale package. The random sessions of the
  recorder have one such file then.
- When a saved `go.mod` can be read, gopls goes on to compare what it
  requires with what its file cache remembers, and may ask the user
  `Dependencies changed in <path>. Run govulncheck to check for
  vulnerabilities?`. Here nothing follows.
- gopls diagnoses after a change from goroutines, one for each view.
  Here the diagnosis is one `Round`, done in steps on the thread that
  answers: a step when nothing else is due, between two requests, and
  while a request waits for the editor. A request that is there goes
  first, but a request about a file waits for the steps that are due
  by then, which gopls has had the time to make.
- gopls waits for the token of the work `Error loading workspace` on
  the goroutine of the view, and begins the work when the token
  comes, also when the diagnosis was given up meanwhile. Here the
  thread that answers looks for the editor's answer again and again
  while the token is asked for (`status::look`): at once, after 4 ms
  and then at twice the time, five times over, so the work begins up
  to 128 ms after the token. Every request looks too. A diagnosis
  that waits for the token is due at the next look.
- With two views, which of them first says that it does not load
  differs in gopls from run to run, unless one of them alone has a
  changed file to look at first. Here the views take turns in the
  order they were made. The random sessions of the recorder keep
  clear of the other cases.
- A view of gopls keeps the text of a file it has read from disk
  until it is told that the file changed, and answers a question
  about the file from that text. Here a file that is not open is
  read from disk for every question, so the answer is of the file as
  it is. That shows when a file changes on disk and nobody says so.
- gopls tells one state of a file on disk from another by its text.
  Here a `go.mod` or `go.sum` that is not open and
  changes on disk always counts as changed, which shows only with
  `didChangeWatchedFiles`, and that is not built for views.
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
- gopls ends the work of `initialized` and of a change to the
  settings from goroutines of their own, after or beside the answer.
  Here the end is sent before the answer, so that work is never in
  progress when the next request is handled, and no editor can time a
  cancel of it. The look at the telemetry prompt is told from a
  thread of its own, as in gopls, and ends as soon as its token is
  made, because nothing is looked at.
- gopls dies of a completion item whose `textEdit` has exactly one of
  `insert` and `replace`: its decoder follows a nil pointer. Only
  `completionItem/resolve` takes such parameters, and gopls does not
  have that method. Here the request is answered like any other for
  that method, with -32601, whatever else is wrong with it.
- Of the flags of `serve`, only `-mode`, which does nothing in gopls
  either, and `-mcp.listen` (`mcp/`) are accepted. Any other flag that is given a value other than its
  default ends the program with 1 and `rgopls: the flag -<name> is not
  built yet`.
- gopls keeps the text of every file it read until it is told of a
  change. Here that holds for the type check and for a Go file whose
  parse is kept. What reads a text without parsing the file reads
  the disk each time: the package clause and imports of a file for
  a definition or the references to a package, the look for a name
  before a package is searched, and a parse that went for room. So
  after a file changed on disk without a word from the editor, such
  an answer can be of the new text where gopls's is of the old one.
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
  cancelled, and steps the diagnosis that is due meanwhile. The
  thread that answers looks for the token of the error of a load.
  Nothing else polls.
- Only the thread that answers touches the `Server`. The diagnosis
  after a change has no thread: `serve` in `mod.rs` waits for the
  next request no longer than until the next step of the `Round`,
  the next look for a token or a first diagnosis that waits is due.
- The work of a change ends once, when the `Round` is over and its
  request is answered (`held` and `over`), or when a new change or
  `shutdown` gives the round up.
