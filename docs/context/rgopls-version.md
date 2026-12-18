---
name: rgopls version command and build info
description: Read before touching rgopls version, serverInfo, profile flags or running another gopls command
---

PR 59 (lead thread, merged 2026-12-08, main c2d5de9, plan doc at rev 130). `crates/rgopls/src/version/`: `mod.rs` builds gopls's `debug.VersionInfo` as one `json::Value` (`info()` = compact text for `serverInfo`), `command.rs` is `run(&Run) -> Exit` for `gopls version`, `modules.rs` is the generated table (moved from `serve/table`; `record.sh table` writes it). `rgopls::run(&Run)` in `lib.rs` runs any command but the server; `cli::not_built(what)`, `Run::is_on(name)`, `Assigned::is_set()`.

Assumed, not confirmed by the owner (decision card of 2026-12-08 still open): rgopls reports exactly gopls v0.24.0's build. Another answer changes `version/mod.rs` alone.

gopls facts (v0.24.0 has its own `internal/cmd/harness.go`; there is no x/tools `internal/tool` any more):
- `version`: `golang.org/x/tools/gopls v0.24.0\n`; with root `-v` or `-vv` a section `Build info\n----------\n`, that line, `    <path>@<version> <sum>` for the main module and each dep, `go: go1.27.0`; with `-json` `json.MarshalIndent(info, "", "\t")` with no final newline (verbose changes nothing). Arguments are ignored.
- Serve flags before another command are refused by the command line itself (`flag -logfile belongs to subcommand serve`). `-remote*` and `-otel` reach `version` and change nothing visible.
- `Main` wraps every command in `runWithProfile`: `-profile.cpu|mem|alloc|block|trace=<file>` writes Go profiles (`-profile.trace` also logs `To view the trace` on stderr); a file that cannot be created is `gopls: open <file>: ...`, exit 2. Upstream `TestProfileFlags` runs `-profile.cpu=<file> version` and wants a file that is not empty.
- `Main` also starts `filecache.Start()` (cache and telemetry directories under HOME) before any command.

Decisions in PR 59:
- A `-profile.*` flag with a file name is refused: `rgopls: the flag -<name> is not built yet`, exit 1. So `TestProfileFlags` does not pass. Idea not built: write a valid pprof file with no samples (gzip with stored blocks + protobuf), the only honest thing a Rust program can write there.
- The lines recorder (`record.sh all|seeds`) runs gopls's `version` for real unless a profile flag names a file (`runs` in `dump/main.go`); one list in ten is `versioned`. The Rust test runs `crate::run` and treats exit code 1 as "not built". Seeds 199; 30,199 lists agree; 51 breaks (3 behaviour-equal).
- Seeds with the JSON, and the session seeds with `serverInfo`, are linux/amd64 output: those gate tests fail on another platform. Not fixed.
- Measured: `info()` 9.5 µs against 4.1 µs before (value tree against string pushes), once per session; `rgopls version` 1.6 ms a run against 36 ms for gopls, an empty process 1.3 ms.
- `scripts/cli-same.sh <program> <other> [args]` of verify-rgopls compares two programs on one command line (both streams, exit code). In sh with `set -e`, `$(cmd; printf x$?)` dies with the command: write `$(code=0; cmd || code=$?; printf "x$code")`.

Next commands, same pattern (a module per command, `rgopls::run` arm, recorder `runs`): `licenses`, `api-json` (both only print), then the ones that need a server.
