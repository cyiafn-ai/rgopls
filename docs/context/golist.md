---
name: golist crate (native go list)
description: Read before using or changing crates/golist, or wiring package loading into the server
---

Thread "Build package loading", 2026-12-08. `crates/golist/CLAUDE.md` and `src/CLAUDE.md` hold the commands, scope, invariants and differences from Go. This note holds what is not in the repo.

API: `golist::list(&files, &Request { toolchain: Toolchain { goroot, version }, context: &gobuild::Context, dir, patterns, tests }) -> Result<Listing, NeedsGo>`. `Listing { packages, errors, module, warnings }`, `Listing::json()` is the text of `go list -json`. `Files` is a trait (`read_dir -> Folder { entries, fresh }`, `read`); `Disk` is the machine's. `Folder::fresh` must be true for a directory with a file changed in the last 2 s or held by the editor (the go command then reads it with go/build, not its index).

State: PR 65 merged 2026-12-08 (main 8621a2e). Proof and break rounds are in golist-proof.md. `Module::build_mod_reason` is set when a vendor directory is not used. Benchmark there: 48.0 ms against 84.6 ms for a warm go list on 190 packages, peak 8.5 MB against 28.8 MB. PR 67 adds the `-test` variants (`tests: true`, notes in golist-tests.md), so `list` answers gopls's own call for a module without requirements. Next: required modules.

Go facts found while building it (Go 1.27):
- `go list -compiled` runs a build pass. A package with no error and no Go files that a package with Go files imports gets `Error { ImportStack: [], Err: "no non-test Go files in <dir>" }`. A failed dependency means the dependent gets no CompiledGoFiles.
- Go lists CompiledGoFiles of a package with an error when GOCACHE remembers the same files. So its answer depends on the cache. golist answers as with an empty cache, and the recorder gives every run a fresh GOCACHE. go/packages falls back to GoFiles when CompiledGoFiles is empty (from memory, check in the port).
- Builder order per package: its error stops it, binary-only stops it, then `//go:debug` lines above the package clause are checked (golist declines), then swig and cgo, then "no Go files".
- `p.Module` is set only after the fold-collision and invalid-import-path checks pass.
- A toolchain line equal to `go`+go version, or older than 1.21, makes go list exit 1 with "updates to go.mod needed". `toolchain default` is dropped.
- A pattern ending `.go` that names an existing file switches Go to named-files mode before anything else.
- The go command's own `fsys.Glob` (used for embed) has no depth limit, unlike `filepath.Glob`.
- Each GOROOT directory's index is keyed by the names, times and sizes of its files (an earlier note said path and version only, which was wrong).
- A warm `go list` for a 3-file module importing net/http (190 packages) takes 76 ms here, not 1 s. 1 s is the first run with an empty GOCACHE. golist takes 53 ms from disk with no cache at all: 40 ms user (70% scanning files in gobuild), 20 ms system (3,864 files read whole, 7,988 stats).

Speed plan, not done: read a prefix of each file (planned for PR 4 in gobuild), and keep scanned directories between listings, checked by the times and sizes of their files, so a second load costs a few ms. The server owns that cache, so agree its shape with the lead.

Lessons:
- Recursion that follows the input overflows a 2 MB stack at about 2,000 nested imports in release and far earlier in debug. The loader keeps a list of frames instead (`Frame` in `load.rs`); tests run 3,000 deep on 128 KB.
- A regex pass that renames fields across files leaves the build broken for long: change the type first and let the compiler list the places.
- `rustfmt.toml` has `max_width = 100`: scripts that match multi-line text must run after `cargo fmt`.
- Clippy thresholds that bit: `type-complexity-threshold = 120` (a tuple of three in an array type fails), `enum-variant-size-threshold = 128`, `filetype_is_file` (use `Metadata::is_file`), `create_dir` (use `create_dir_all`), `case_sensitive_file_extension_comparisons` (use `strip_suffix`).
- A shell command with `rm -rf *` after a `cd` is refused by the session: make a new directory instead.

Scratch tools (rewrite if gone): `/tmp/gmut/gen.py <crate> <out.json>` makes one-line mutants (operator swaps and one changed letter per string), `/tmp/gmut/run.py <copy> <orig> <json> <log> <k> <n> <cargo test args>` runs them on a copy of the repo (`/tmp/gw0..3`); `/tmp/gprof` is a scratch crate for callgrind.
