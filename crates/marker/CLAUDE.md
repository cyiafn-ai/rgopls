# crates/marker

The marker tests of gopls, for the runner that proves rgopls with them. The
408 tests are in `third_party/gopls/marker/testdata`. This crate is a port
of `gopls/internal/test/marker/marker_test.go`, one part at a time. So far
it loads a test. The runner itself, the markers and the pass list come next.

- `Cargo.toml` inherits everything from the workspace. `txtar` reads the
  archive, `expect` the notes, `json` the settings, and `gounicode` splits
  words as Go does. `fake` has the sandbox a test runs in, and the type of
  an environment variable. `gosyntax` is for tests only: it reads and
  writes Go string literals.
- `src/` holds the code.
- `tools/gofixtures/` records what upstream itself does. `dump.sh` copies
  gopls v0.24.0 out of the module cache, puts the `_test.go` files of a
  directory of this repository into a package of that copy and runs them
  there, which is the only place the unexported functions of the package
  can be called from. `crates/fake` uses the script too.
  `load_dump_test.go` writes what `loadMarkerTest` makes of every vendored
  test and of small archives.

## Checking against upstream

After changing the loader, or the cases in `load_dump_test.go`:

```sh
crates/marker/tools/gofixtures/dump.sh crates/marker/tools/gofixtures \
    internal/test/marker crates/marker/src/testdata
cargo test -p marker
```

The first run takes a minute to build gopls's test dependencies. The two
files it writes are committed, so the gate compares without Go.

## Differences from upstream, on purpose

- Upstream keeps files in Go maps. Here they stay in the order of the
  archive, so a run is the same every time.
- `---x` and `-=x` are refused as flags that do not exist, where Go's
  `flag` package calls them bad syntax. Either way the test does not load.
- Upstream prints a warning for a file with a line that starts with `-- `.
  It is not an error there, and nothing is printed here.
