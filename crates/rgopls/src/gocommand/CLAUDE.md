# crates/rgopls/src/gocommand

The `go` command as gopls runs it: `internal/gocommand` of
`golang.org/x/tools`, and gopls's `FetchGoEnv`, which asks the command
about a folder before gopls makes a view of it.

- `mod.rs` is `Surroundings`, the variables of the server's
  environment. Its `run` runs one `Invocation` and returns a `Ran`:
  both streams and the `Failure`, if any, which `crate::load` reads
  as `go/packages` reads a failed `go list`. Its `go` returns the
  standard output or gopls's error text, and `seen` is the value of a
  variable as a command would see it.
- `look.rs` is `look`, Go's `exec.LookPath`, and the names Go has for
  signals.
- `env.rs` is `fetch`: the three commands that tell the Go environment
  of a folder, and how gopls reads each answer into a `views::GoEnv`.
  `RELEASE_TAGS` and `version` are the second of them, which a load
  asks again.
- `tests.rs` runs both against shell scripts that stand in for the
  `go` command. It is for Unix.

## What gopls does, and this copies

- A command gets the variables of the server, then those of the
  invocation, then `PWD=<dir>`, and runs in `dir`. Its standard input
  is empty. A folder whose URI is empty has no path: its commands run
  where the server does, without `PWD`.
- Every failure is one text: `err: <error>: stderr: <what the command
  wrote to its standard error>`. The error is `exit status <n>`,
  `signal: <Go's name of the signal>`, `context canceled` for a
  command that was killed because its request was cancelled, or why
  the command did not start: `go command required, not found: exec:
  "go": executable file not found in $PATH`, `exec: "go": cannot run
  executable found relative to current directory`, `chdir <dir>: <why>`
  for a directory that is not there, because Go looks at the directory
  before it starts anything, and `fork/exec <program>: <why>` for
  everything else, a directory that is a file included.
- A folder is asked three things, one after the other, and the first
  failure is the answer:
  1. `go env -json` with ten names in the order of a Go map, which is
     sorted here. The output is decoded as Go decodes a
     `map[string]string` (`lsptypes`, root `Go.Env`): `internal error
     unmarshaling JSON from 'go env': <Go's error>`. A name that is
     missing or `null` is empty, and the last of two counts.
  2. `go list -e -f {{context.ReleaseTags}} -- unsafe` with
     `GO111MODULE=off`. Output shorter than three bytes is `bad
     ReleaseTags output: <%q>`. Else the first byte and the last two
     go, the rest is split at white space, and the last word that
     reads as `go1.<number>` gives the version. Go's `Sscanf` reads
     the number: a sign is taken, what follows the digits is not
     looked at, a number past 64 bits is none. Without such a word:
     `no parseable ReleaseTags in [<the words>]`.
  3. `go version`, whose output is kept as it is.
- Every command also gets the variables of the setting `env`.
- `GOWORK` is the setting's, else the server's. The driver for
  `go/packages` is `GOPACKAGESDRIVER` of the setting, else of the
  server, where `off` is none, else a program `gopackagesdriver` in
  `PATH`.

## Decisions

- A command is waited for with two threads that read its streams and
  send what they read when the stream ends. The caller asks every 5
  milliseconds whether the request was cancelled, and hears of the end
  at once. Reading both streams at the same time is needed: a command
  that fills one pipe while the other is read would never end.
- `Surroundings::within` names the working directory of the server
  for the commands that run there. The binary names none, which is
  the directory of the process. A test names the directory of its
  session, because many sessions share the test process.
  `Surroundings::here` is that directory either way: gopls takes a
  folder without a path for it.
- Go's names for signals are those of Linux. Another system has
  other numbers for some.

## Differences from gopls

- gopls runs at most a fixed number of commands at a time, and takes a
  command that takes long for stuck and logs its stack. Here one
  request runs one command at a time, and nothing is logged.
- gopls sends a command it gives up an interrupt first and kills it
  five seconds later if it still runs. Here it is killed at once: the
  standard library sends no other signal. The answer is the same,
  `context canceled`, but a real `go` command gets no chance to stop
  the programs it started.
- Whether a file can be run is read from its mode bits, where Go asks
  the system for this user.
