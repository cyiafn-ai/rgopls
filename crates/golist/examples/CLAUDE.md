# crates/golist/examples

- `bench.rs` lists the packages of a directory through `Disk`. With
  `time` it prints one line in the form of the `stopwatch` crate, with
  `json` the listing as `go list` prints it. The Go program in the
  `tools` directory of the crate, `gobench`, times the `go` command on
  the same arguments, and `tools/module.sh` uses the `json` form to
  compare with the `go` command on a real module. The module cache is
  the one GOMODCACHE names, or `go/pkg/mod` under the home directory.
  The crate's `CLAUDE.md` says how to run them.

The build is fixed: linux on amd64 with cgo and the tags the Go 1.27
toolchain sets there. For another build, ask the `go` command for its
tags with `go list -f '{{join context.ToolTags ","}}' unsafe`.
