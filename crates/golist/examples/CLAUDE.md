# crates/golist/examples

- `bench.rs` lists the packages of a directory through `Disk`. With
  `time` it prints one line in the form of the `stopwatch` crate, with
  `json` the listing as `go list` prints it. The Go program in the
  `tools` directory of the crate, `gobench`, times the `go` command on
  the same arguments, and `tools/module.sh` uses the `json` form to
  compare with the `go` command on a real module. The module cache is
  the one GOMODCACHE names, or `go/pkg/mod` under the home directory.
  The crate's `CLAUDE.md` says how to run them.

The build is linux on amd64 with cgo and the tags the Go 1.27
toolchain sets there, unless `BENCH_GOOS`, `BENCH_GOARCH`, `BENCH_CGO`
and `BENCH_TOOL_TAGS` name another. For the tags of another build, ask
the `go` command with `go list -f '{{join context.ToolTags " "}}'
unsafe`. `GO111MODULE`, `GOWORK` and `GOPATH` are read from the
environment as the `go` command reads them, which is how
`tools/markerloads` asks for a load that gopls asked the `go` command
for. GOPROXY is `Proxy::Off` for `off` and `Proxy::Dir` for one
`file://` URL of a clean absolute path that needs no decoding, and
servers otherwise or where GONOPROXY or GOPRIVATE is set.
