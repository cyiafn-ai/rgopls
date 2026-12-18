---
name: rgopls settings (gopls Options.Set)
description: Read before touching crates/rgopls/src/settings, its recorder, or wiring settings into the server
---

PR 43 (merged 2026-12-08, main b76db56). `crates/rgopls/src/settings`: `Settings` (58 values for gopls's 81 setting names, with gopls's defaults) and `Settings::set(&json::Value) -> Option<String>`, the `Invalid settings: ..` message. Readers: `flag(Flag::PULL_DIAGNOSTICS)`, `choice`, `number`, `text`, `list`, `switches`, `env`, `links`. Fields are newtype constants (`Flag::GOFUMPT`), values sit in arrays by kind, `table.rs` maps a name to a `Kind`. The server calls it since PR 44 (`initialize`) and PR 45 (`workspace/didChangeConfiguration`) through `Server::configure`; settings that act so far: `semanticTokens`, `pullDiagnostics`, `verboseWorkDoneProgress` (rgopls-progress.md).

Proof: `crates/rgopls/tools/gofixtures/record.sh settings > FILE` (75 s, 101,213 records, calls gopls's `Options.Set` in process), `RGOPLS_SETTINGS=FILE cargo test --release -p rgopls --lib settings_agree` (5 s). `record.sh seeds` also writes `src/settings/tests/seeds.tsv` (1,213) and `defaults.tsv`. The recorder reads the setting names out of gopls's `setOne` source. 109 deliberate breaks, none survives.

gopls facts:
- The message is always type 1 (Error). gopls means Warning when all refusals are deprecations, but tests `errors.Is(err, new(SoftError))`, which never matches.
- During `initialize` the message is queued and sent as `window/showMessage` at `initialized`, before the registrations.
- Go map order decides which of two wrong members is reported and which of two spellings of a name (`a.x`, `b.x`) wins. The recorder runs each input 160 times and joins the answers with a line `or`; `recorded::compare_among` accepts any. rgopls uses text order by first place, last value (`read::members`), one of Go's orders for maps of up to 8 entries. Keep random inputs at 8 members or fewer.
- Set-and-complain settings: `importsSource`, `noSemanticString`, `noSemanticNumber`, `codelens`. `staticcheck` sets `StaticcheckProvided` even with a wrong value. `env` and `codelenses` merge, `annotations` replaces all four. A number is a float64: 9223372036854775807 is refused.
- `time.ParseDuration` has three errors and its own quoting (`\x` per byte outside printable ASCII): `crates/rgopls/src/duration.rs`.
- `verboseWorkDoneProgress` starts work-done progress at `initialized` (telemetry check, workspace load): leave it out of session recordings until progress (1e) exists. `telemetryPrompt` reads and writes a prompt file under the user config dir and does not prompt in a fresh one. `fileWatcher` fsnotify or poll starts a server-side watcher beside the client registration.
- `workspace/didChangeConfiguration` (part 4c): asks `workspace/configuration` with `{"items":[{"section":"gopls"}]}` if the editor supports it, `Set`s each answer, shows the message at once.

The seed dedupe drops refusals that differ only in what they quote, so put quoting and overflow cases into `settingSeeds` by hand (8 breaks survived until then).

Measured (median of 5 x 200,000): parse and read 12 settings 4.0 µs vs 25.0 µs in Go; read alone 2.0 vs 11.1; gopls's real path with `Clone` 37.6 µs. Scratch crate `/tmp/setbench`, Go twin `rgoplssetbench` in the gopls copy.

Lints met: `map_err_ignore` (name the ignored error or use `.or(Err(..))`), `type_complexity` on `Result<Vec<(&str, bool)>, String>` (type alias), `excessive_nesting` (extract the loop), every `match` on `json::Value` needs all variants (`let .. else` is shorter). A tool call turns `\uXXXX` into the character also in file content: write it from Python with `chr(92)`.
