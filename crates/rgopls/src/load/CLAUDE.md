# crates/rgopls/src/load

The packages of a view as the `go` command lists them: the part of
`golang.org/x/tools/go/packages` that gopls's `packages.Load` runs
before it reads what was listed. `goListDriver`, `getSizesForArgs`,
`createDriverResponse` and `invokeGo` of its `golist.go`.

- `mod.rs` is `Request`, one load, and `list`, which runs the commands
  of a load and returns what `go list` printed or the error of
  `packages.Load`.
- `overlay.rs` is `Overlaid`: the unsaved texts of a load, written to
  a directory of their own with the file that tells the `go` command
  of them, and removed when the load is over.
- `tests.rs` runs loads against shell scripts that stand in for the
  `go` command, and reads made-up runs of `go list`. It is for Unix.

## What go/packages does, and this copies

- A load runs two things side by side. One asks `go list -f
  "{{context.GOARCH}} {{context.Compiler}}" -- unsafe` behind the
  build flags, for the sizes of types. The other asks for the release
  tags again, as `crate::gocommand` does, and then `go list -e
  -json=<fields> -compiled=true -test=true -export=false -deps=true
  -find=false -buildvcs=false -pgo=off <build flags> -- <query>`. A
  command before Go 1.19 gets a bare `-json`, one before 1.21 no
  `-pgo=off`.
- The failure to tell the sizes is the error of the load, whatever
  came of the packages. An answer without two words is `could not
  parse GOARCH and Go compiler in format "<GOARCH> <compiler>":` with
  both streams, and a compiler and processor that `gotypes::Sizes`
  does not know is `can't determine type sizes for compiler <%q> on
  GOARCH <%q>`.
- A `go list` that fails is still an answer in many cases
  (`listed`): what a C compiler or `pkg-config` wrote under `# <package>`,
  and for the errors about named files, missing directories and
  directories without Go files a package that go/packages makes up to
  carry the error. `flag provided but not defined` is `unsupported
  version of go`, a command that did not end by itself is `couldn't
  run 'go'`, and everything else is the error text of
  `crate::gocommand`.
- With the setting `verboseOutput` each command is told of twice,
  through `Request::tell`: `starting <command>` and `<duration> for
  <command>`, the command with `GOROOT`, `GOPATH`, `GO111MODULE`,
  `GOPROXY` and `PWD` as it sees them in front.

## Decisions

- `list` returns the bytes `go list` printed. Reading them as
  packages is the next step of gopls's load and is not built: the
  server treats output that holds anything as not built.
- A load is not cancelled. gopls loads a new view on a context of its
  own, with a limit of ten minutes that is not kept here.
