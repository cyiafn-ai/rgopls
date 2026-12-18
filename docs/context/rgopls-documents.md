---
name: rgopls document store (step 5)
description: Read before building didOpen, didChange, didSave, didClose, watched files or the first view in rgopls
---

Lead thread, started 2026-12-08 on branch `claude/document-store-<ts>` from main 338c831. Nothing committed when written. Scratch sessions in `/tmp/s5/` (may be gone): `sync1.jsonl`, `nogo.jsonl`, `open1.jsonl`; play with `lsp.sh <file> env PATH=/tmp/s5/bin /root/ref/bin/gopls` (an empty PATH for the server only).

Plan. Slice 5a: the world without a `go` command, where gopls is deterministic and keeps overlays with no view. The session recorder should start gopls with a PATH that has no `go` (check that the old seeds stay the same), `Setup` gets the PATH so tests can say "no go", URIs use a `$DIR` placeholder for a temp dir with known files (recorder and Rust test both make it). With a `go` command rgopls says "not built yet" for the view until slice 5b (view, `go env`, load; needs the package loading thread).

gopls v0.24.0, watched (all `code 0` unless said):
- No `go` in PATH, didOpen (no view yet, so `addFolders` on the file's directory): `window/showMessage` type 4 `Loading packages...` (work `Setting up workspace`, not gated by the verbose setting), type 3 `Error loading packages: err: go command required, not found: exec: "go": executable file not found in $PATH: stderr: `, type 1 `Error loading workspace folders (expected 1, got 0)\nfailed to load view for file://<dir>: err: go command required, not found: exec: "go": executable file not found in $PATH: stderr: \n`, answer `null`, then `textDocument/publishDiagnostics` `{uri, version, diagnostics: []}`. A second didOpen of the same file does all of it again.
- didChange on the open file with no view: error `no views`, but the overlay is changed (a later publish has the new version). didSave with other text: `updateOverlays: overlay <uri> changed on save`; without text: `null` and a publish with the version. didClose: `null`, publish without version. Close again: `updateOverlays: modifying unopened overlay <uri>`.
- Before any open: didChange with `contentChanges: []` is -32603 `JSON RPC internal error: no content changes provided` (in every state, before anything else); one change without range is a full text and then `modifying unopened overlay`; with ranges gopls reads the file from disk: missing is -32603 `JSON RPC internal error: file not found (stat <path>: no such file or directory)`, else `line number 7 out of range 0-3`, `start (offset 4) > end (offset 0)`, a later change without range -32603 `unexpected nil range for change`, and if all apply, `modifying unopened overlay`. didSave, didClose unopened: `modifying unopened overlay`.
- `workspace/didChangeWatchedFiles` with no view: `null`, then one empty `publishDiagnostics` (no version) per distinct URI in order of first mention; any change type is taken; no changes: `null`.
- After `shutdown`: `server is shut down`, after the progress start.
- With `verboseWorkDoneProgress` every `didModifyFiles` starts work `diagnosing <cause>` / `Calculating file diagnostics...` and ends `Done.` (causes: `opened files`, `changed files`, `files changed on disk`, `saved files`, `close files`). The no-changes error comes before it.
- With a `go` command, first didOpen: logs `Created View (#1)` (directory, view_type "AdHoc", root_dir, go_version, build_flags, env) and `go/packages.Load #1` (query `[./ builtin]`, packages, duration), `Finished loading packages.`
- Code: `server/text_synchronization.go` (`didModifyFiles`, `changedText`, `applyIncrementalChanges`), `cache/session.go` `updateOverlays`, `protocol/mapper.go`. Rust `protocol::Mapper::range_offsets` exists already.

More, watched with no `go` (`/tmp/s5/nogo2.jsonl`):
- A Go overlay (`languageId: "go"`) with no view gets one diagnostic at the package name: severity 2, source `go list`, message `No active builds contain <path>: consider opening a new workspace folder containing it` (`OrphanedFileDiagnostics`), published again with the current version after each change, save and watched-file event. A `go.mod` overlay gets empty diagnostics with its version.
- The first didChange of a URI answers `no views` (`warnAboutModifyingGeneratedFiles` calls `SnapshotOf`), the overlay still changes; the second change of the same URI is `null` (gopls keeps a `changedFiles` set) and publishes with the new version.
- `didChangeWatchedFiles` naming an open file publishes it with its version and diagnostics; an unopened one empty and without version. An on-disk change without overlay is skipped in `updateOverlays`.
- Every didOpen while there is no view tries the view again (three messages each time). No second watched-files registration after a failed view.
- `updateOverlays`: Open takes the kind from languageId; Save with text must equal the overlay; Save and on-disk events keep the overlay's version; Close deletes.
