# crates/fake/src

- `lib.rs` declares the modules and exports their items.
- `sandbox.rs` is `Sandbox`: `work`, `proxy` and `gopath` under one
  directory, the Go environment that points at them, and `run_go`.
  `Entry` is a file to write and `Variable` a variable of an environment.
- `proxy.rs` writes the Go proxy: upstream's `WriteProxy` and
  `proxydir.WriteModuleVersion`.
- `zip.rs` is the zip writer for module zips, and `crc32`.
- `tests.rs` compares with what upstream's sandbox writes.
- `testdata/sandbox.tsv` holds upstream's answers.

## What the code alone does not show

- `$SANDBOX_WORKDIR` in a file of the working directory becomes the path
  of that directory. Proxy files are written as they are.
- The Go environment sets `GO111MODULE` and `GOMODCACHE` to the empty
  string on purpose: that takes a setting of the machine away, so the
  module cache is `gopath/pkg/mod`.
- `GOTOOLCHAIN=local` keeps a test from downloading a toolchain. The `go`
  that runs is the first on `PATH`.
- The module cache that `go` fills is read-only, so `Sandbox::remove`
  asks `go clean -modcache` to delete it first, as upstream does, and only
  when there is one.
- A proxy file named without an `@` is a module with an empty version.
  Upstream has the same odd answer, and no test relies on it.
