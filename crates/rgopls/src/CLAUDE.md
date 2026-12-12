# crates/rgopls/src

- `lib.rs` is the library: everything the binary does, so that tests and
  benchmarks can call it. Its `run` runs a command that is not the
  server.
- `main.rs` is the entry point. It hands the arguments to `cli::decide`,
  serves the editor if they ask for that or runs the command they name,
  prints what is left to print and exits with the code.
- `cli/` is the command line: which command an argument list runs, and
  the help and the errors that gopls prints instead of running one.
- `serve/` is the server on the standard streams: the session from
  `initialize` to `exit`.
- `gocommand/` runs the `go` command as gopls does and asks it for the
  Go environment of a folder.
- `settings/` is the settings an editor sends: what gopls keeps for
  each, and which it refuses in which words.
- `version/` is what rgopls says it is, the build of gopls v0.24.0, and
  the `version` command that prints it.
- `views/` is which views a session has for its folders and open
  files: gopls's zero-config algorithm.
- `load/` asks the `go` command for the packages of a view as
  `go/packages` does and gives what `packages.Load` gives gopls: the
  packages with their files, errors, modules and imports.
- `filters/` is which files of a folder a view leaves out: the setting
  `directoryFilters` and the module cache.
- `metadata/` is the packages of a view as gopls keeps them: what it
  makes of the packages of a load, and the graph they are in.
- `typecheck/` is the types of the packages of a view, checked with
  `gocheck` as gopls checks them with `go/types`, and what is wrong
  with a package: the errors of the parser and of the type checker.
- `golang/` is what gopls answers about the text of one Go file, a
  question at a time: so far the file as an answer reads it, repaired
  as gopls repairs a broken file, its folding ranges, its selection
  ranges and its symbols, which `serve/` answers requests with.
- `duration.rs` is Go's `time.ParseDuration`, with its three errors,
  and `Duration.String`. A flag and a setting can be a length of time.
- `oserror.rs` words an error of the system as Go does.
- `kind.rs` is the kinds of file gopls tells apart, by the language an
  editor names or by the name of the file.
- `platform.rs` is Go's names for the system and the processor that
  Rust names differently.

Give each concern its own module directory with its own `CLAUDE.md`, and
keep `main.rs` to argument handling and wiring.

Differences from gopls, in `main.rs` and `lib.rs`:

- Only `serve` and `version` run, and with no command the server runs
  too, as in gopls. Where gopls would run another command, `rgopls`
  prints `rgopls: the command '<path>' is not built yet` on the standard
  error and exits with 1. This goes command by command as each is built.
- An argument that is not UTF-8 is read with replacement characters. Go
  keeps its bytes. The same goes for the path of the program that a
  handshake reports.
- gopls dies of `SIGPIPE` when its standard output is a closed pipe.
  `rgopls` exits with the code it had decided on. Both ignore every other
  failure to write.
