# crates/golist/src/tests

Comparisons with what the `go` command answered, and tests of what its
answers cannot show. The crate's `CLAUDE.md` says how the answers are
recorded.

- `mod.rs` holds `Memory`, a file system in memory, and turns a record
  into a request: the made-up GOROOT of `testdata/goroot.txtar` under
  the directory the recorder worked in, the files of the record beside
  it, the module cache in the directory `mc` among them, and the build
  of its first line, which also has GO111MODULE. GOPATH is the
  directories `gopath` and `gopath2` among the files, in that order. `limited` runs a test under a
  time limit, for every test of the crate that walks or matches: a
  mistake there may be a loop without end. Its thirteen tests compare
  `list` with the twelve files of seeds and, when `GOLIST_FIXTURES`
  names a file, with the records of that file. The mode of a record
  has GOWORK after `,work=` where the recorder set it, and
  `,proxy=off` or `,proxy=dir` for a `Proxy` that is off or the
  directory `proxy` beside the files.
- `edges.rs` tests what no record shows: that `Disk` gives what `Memory`
  gives for the same files, what `Disk` makes of links and of the times
  of files, that a file or directory that cannot be read and an entry
  that is no file are left to the `go` command, and that imports nested
  3,000 deep and an embed pattern of 4,000 elements load on a stack of
  128 KB. It also holds what the recorder cannot set up: a file name
  that is no UTF-8, a file whose path from the working directory is as
  long as its full path, a program and the tests of a package for a
  system that only links with cgo, a directory with a line break in
  its name, and a GOROOT without a package that every test program
  imports.
- `toolchain.rs` tests what GOTOOLCHAIN changes, which the records,
  made with `local`, cannot show: a `go` command that may switch
  leaves a newer `go` or `toolchain` line to the `go` command.
- `outside.rs` tests what no record shows of a listing without
  modules: the error for a package that is nowhere with no GOPATH and
  with two entries, the entries of GOPATH that the `go` command
  refuses, entries inside each other, a link that a pattern of
  packages may match, a GOROOT without commands, and a `go.mod` file
  in the directory for temporary files.
- `named.rs` tests what no record shows of Go files on the command
  line: a NUL byte at the top of a file, which stops the `go` command
  only with modules, a link named as a Go file, and that the entries
  of GOPATH count with modules too.
- `godebug.rs` holds the table of GODEBUG settings against Go's own
  (`testdata/godebugs.tsv`): every setting is judged as the `go`
  command judges it, and every name of the table is one of Go's. It
  also tests what no record shows: with a toolchain of another Go the
  `godebug` lines and `//go:debug` lines are left to the `go`
  command.
- `workspace.rs` tests what no record shows of a workspace: the order
  of `Listing::modules` and the place `Owner::Main` holds, which file
  each setting of GOWORK names, a `go.work` file above GOROOT, a
  module of the workspace inside GOROOT or the module cache, that a
  stop comes before such a reason, and a toolchain older than Go 1.21
  with a module for a newer Go.
- `testdata/` holds `goroot.txtar`, a standard library of a few tiny
  packages that the recorder gives the `go` command as GOROOT,
  `seeds.tsv`, Go's answers for the seeds of `seeds.txt`,
  `outside.tsv`, the ones for the seeds without modules of
  `outside.txt`, `gopath.tsv`, the ones for the seeds with
  packages in GOPATH of `gopath.txt`, `work.tsv`, the ones for the seeds with a
  `go.work` file of `work.txt`, `files.tsv`, the ones for the
  seeds with Go files on the command line of `files.txt`,
  `godebug.tsv`, the ones for the seeds with `godebug` lines and
  `//go:debug` lines of `godebug.txt`, `replace.tsv`, the ones
  for the seeds with `replace` lines of `replace.txt`,
  `unpruned.tsv`, the ones for the seeds with requirements under a
  go line older than 1.17 of `unpruned.txt`, `lines.tsv`, the
  ones for the seeds with `retract`, `tool` and `ignore` lines of
  `lines.txt`, `exclude.tsv`, the ones for the seeds with
  `exclude` lines and with a `go.mod` file that has errors and is
  for a newer Go of `exclude.txt`, `depmod.tsv`, the ones for
  the seeds for the `go.mod` file of a dependency of `depmod.txt`,
  and `vendor.tsv`, the ones for the seeds with a vendor directory
  of `vendor.txt`. They are twelve files because
  the gate takes no file over a megabyte into a test.
  `godebugs.tsv` is what the `go` command of Go 1.27 says of every
  setting of its own table as a `godebug` line of `go.mod`, written
  by the recorder with `-godebugs`. Never edit one: record it again. A
  change to `goroot.txtar` changes every answer. The packages under
  `odd` there are for the listing without modules: `vendor`
  directories, one of them without Go files, a path with a version,
  imports that are nowhere, and import comments. `dotted.example/d`
  is a directory that `std` passes over, and
  `cmd/vendor/golang.org/x/tools/cmd/prog` a program that `cmd`
  passes over. `odd/_claimed` has
  an underscore so that no pattern with `...` lists it: its import
  comment is one of the two answers of `NeedsGo::ImportComment`.
