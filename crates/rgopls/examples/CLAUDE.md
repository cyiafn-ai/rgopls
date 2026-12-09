# crates/rgopls/examples

- `views.rs` times `Workspace::select`, the choice of the views of a
  workspace, on three workspaces held in memory. `dump/bench.go` in the
  `tools/gofixtures` directory of the crate has the same cases for
  gopls's `selectViewDefs`, and `record.sh bench` runs it.
- `load.rs` times `load::list`, a load of packages, against a shell
  script in place of the `go` command that prints a list held in a
  file: no package, which is what the three starts of the command
  cost, and 200 packages. `dump/bench.go` times `packages.Load` of
  go/packages, as gopls calls it, against the same script. Then it
  times what gopls makes of the 200 packages, `metadata::build` and a
  `Graph` of them (`graph/200`), that graph again when its last
  package comes anew (`regraph/200`), and the choice of the workspace
  packages of the graph in a view of the module of the packages with
  three files open (`workspace/200`), against gopls's own code for
  the three.

```sh
cargo run --release -p rgopls --example views
cargo run --release -p rgopls --example load
crates/rgopls/tools/gofixtures/record.sh bench
```

A case added here is added to the Go program too, with the same name,
so that the two outputs join line by line, and the work column of the
two must agree. Both programs find a file by the cleaned path of its
URI, so a read costs the same kind of work in each.

Lowest medians of three runs on 2026-12-08, in microseconds for one
choice, rgopls against gopls v0.24.0: `views/work` 10 against 27,
`views/module50` 164 against 556, `views/ports` 49 against 341.

Lowest medians of five runs on 2026-12-09, in milliseconds for one
load, rgopls against go/packages of gopls v0.24.0: `load/0` 2.6
against 3.0, `load/200` 3.7 against 4.4. Starting the script three
times is all of `load/0`, so the 200 packages cost 1.1 against 1.4.
The runs swing by a third on a busy machine. Read in the process, a
real list of 242 packages (`go list` of `net/http`, 258 KB) takes
2.1 ms, three fifths of it the decoding in `lsptypes`.

Lowest medians of five runs on 2026-12-09, in microseconds, rgopls
against gopls v0.24.0: `graph/200` 401 against 836, `regraph/200` 58
against 341, `workspace/200` 15 against 296. gopls's time has its collector in it, and rgopls's the
freeing of the graph before. Counted with callgrind, a graph of 200
packages is 3.4 million instructions, 2.3 of them for `build`, of
which two fifths are the URIs of the 1,000 files.
