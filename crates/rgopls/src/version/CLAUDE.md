# crates/rgopls/src/version

What rgopls says it is, and the command that prints it. gopls's
`internal/debug/info.go` and the `version` command of
`internal/cmd/info.go`.

- `mod.rs` builds gopls's `debug.VersionInfo` as one JSON value:
  `info` is its compact text, the version in the `serverInfo` of an
  `initialize` result. It also defines `Module`.
- `command.rs` is `run`, the command `gopls version`: one line, under
  `-v` or `-vv` a section with every module and the Go release, under
  `-json` the whole value as Go's `json.MarshalIndent` writes it.
- `modules.rs` holds the Go release and the modules that
  `gopls version -json` reports for a build of v0.24.0. It is written
  by `tools/gofixtures/record.sh table` of this crate and never by
  hand.

Decisions:

- rgopls reports exactly what gopls v0.24.0 reports. vscode-go reads
  `Main.Version` and `GoVersion` to switch settings on and to offer
  updates, and a name or version of rgopls's own would get both wrong.
  The owner was asked on 2026-12-08 and had not answered when this was
  written; a different answer changes `mod.rs` alone.
- The build settings are those of `go install` with Go's defaults on
  the machine rgopls was compiled for: `CGO_ENABLED=1`, and the
  processor level Go targets by default. A gopls built another way
  reports other settings.
- The text and the JSON come from one value, so they cannot disagree.

Differences from gopls:

- gopls takes profiles of itself around every command when a flag
  `-profile.cpu`, `-profile.mem`, `-profile.alloc`, `-profile.block` or
  `-profile.trace` names a file. Those are profiles of a Go program.
  Here such a flag ends the command with `rgopls: the flag -<name> is
  not built yet` and exit code 1. gopls's own `TestProfileFlags` wants
  a file that is not empty, and does not pass.
- gopls creates its cache and telemetry directories under the home
  directory before the command runs. rgopls writes nothing.
- `-otel` makes gopls set up an exporter that has nothing to send
  before the command ends. rgopls passes the flag over.
