---
name: rgopls go command runner and FetchGoEnv
description: Read before touching gocommand, add_view, the stand-in go of the recorder, or slice 5b part 2b
---

Slice 5b part 2 = PR 64 (lead thread, merged 2026-12-08, main a798ead). Proof: 30 seeds, 12,290 recorded sessions (1,828 run the stand-in), 100 breaks; 3.2 ms a folder against 4.7 for gopls with a stand-in go. Verify recipe `features/documents.md` has drives with fake go commands (`scripts/go-answers.sh`, session `goenv.jsonl`, folder `/tmp`). `crates/rgopls/src/gocommand/`: `Surroundings` (server's variables + optional working directory, `new`, `within(dir)`, `variable`, `text`, `go(&Invocation, cancelled)`), `Invocation { verb, args, env, dir }`, `look`/`Found` (Go's LookPath, moved from serve/folders), `fetch(host, dir, settings, cancelled) -> Result<GoEnv, String>` = gopls `FetchGoEnv`. `oserror.rs` = `worded`, `path_error`. `Setup.host`/`Server.host` replace `path`. `views::GoEnv` has all gopls fields. `lsptypes` root `Go.Env` (map[string]string) decodes `go env -json`. `recorded::program(path, text)` writes a script through `/bin/sh` (no "text file busy" when a test runs it at once).

gopls facts (v0.24.0, recorded):
- Three commands, one after the other, first failure wins: `go env -json <10 names in Go map order>`, `go list -e -f {{context.ReleaseTags}} -- unsafe` with `GO111MODULE=off` appended, `go version` (output kept raw, only failure counts).
- Env of a command: os.Environ, then setting `env` (session + folder settings), then `PWD=<dir>`; cwd = folder path. An empty folder URI has an empty path: no chdir, no PWD, the command runs in gopls's cwd.
- Errors: `err: <raw>: stderr: <stderr>`; raw = `exit status N`, `signal: killed|terminated|interrupt|hangup`, `chdir <dir>: no such file or directory` (os.StartProcess stats Dir first), `fork/exec <go path>: not a directory` (Dir is a file) or `exec format error`, the two LookPath errors (looked up in gopls's PATH, not the setting's), `context canceled`.
- `go env` output: `internal error unmarshaling JSON from 'go env': <Go json error>`; missing or null name is empty; last duplicate counts; `null` and `{}` are fine.
- Tags: under 3 bytes `bad ReleaseTags output: %q`; `stdout[1:len-2]` split at white space, last word that Sscanf reads as `go1.%d` (sign allowed, junk after digits ignored, so `[go1.-4 x]` is version -4 and `[go1.5rc1]` is 5); else `no parseable ReleaseTags in [a b]`.
- After `shutdown`, a didOpen or didChangeWorkspaceFolders still runs all three commands, then `NewView` says `session is shut down` (viewMap nil).
- On cancel gopls sends interrupt, waits 5 s, kills. rgopls kills at once (std has no other signal): written difference.

Interim: when all three answer, rgopls says `rgopls: views of folders are not built yet`. Part 2b replaces that with the view, `Created View (#N)` log and the load.

Recorder: `dump/standin.go`. A session's first step `tool(standIn{env, tags, version})` writes a `#!/bin/sh` script as `<home>/bin/go` (the whole PATH, so builtins only: no `cat`; `read`, `printf`, `kill -N $$`, `${0%/*}` work). It logs each start to `<home>/golog` (cwd, args, GO111MODULE, GOFLAGS, GOWORK, EXTRA); the record's input starts `go 0 <quoted script>` and its answer ends `go <quoted log>` (env names sorted by the recorder). `$HOME` stands for the directory above `ws`. The recorder starts gopls without `GO*` variables (`withoutGo`), because `record.sh` exports GOFLAGS and GOTOOLCHAIN. `randomStart` gives every fourth random session a stand-in that fails at one of the three questions, plus `initialize` with folders and `initialized` (without that only 46 of 3,026 tool sessions ever ran the command; with it 1,828). The Rust test passes `Surroundings::within(ws)`. Seeds: `goenv.tsv`, 30. `record.sh sessions` now takes 15 minutes.

Lessons:
- A random generator that prepends a tool to an arbitrary session proves little: count how many records reach the new code (decode the tsv, count non-empty go logs) before trusting "N agree".
- A stand-in "that cannot succeed" must be built by choosing the failing stage, not by listing bad outputs: `[go1.-4 x]` parsed.
- `initialized` without `initialize` blocks a recorded session (gopls registers and waits). Start seeds with `in(...)`/`plain(...)`.
