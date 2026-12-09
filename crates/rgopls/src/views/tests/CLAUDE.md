# crates/rgopls/src/views/tests

- `mod.rs` declares the test modules.
- `agree.rs` compares with gopls: the views of the cases in `views.tsv`
  and what is kept of the files in `constraints.tsv`, in the gate, and
  200,000 workspaces and 300,000 files more when `RGOPLS_VIEWS` and
  `RGOPLS_CONSTRAINTS` name the files that
  `tools/gofixtures/record.sh views` and `record.sh constraints` wrote.
- `zero.rs` is gopls's `TestZeroConfigAlgorithm` with its 18 cases and
  what upstream expects of each, on a tree in memory.
- `build.rs` tests what no recording holds: a gopls on another system
  or with `CGO_ENABLED`, `GOOS` or `GOARCH` set, the two tables, a
  `GOWORK` that does not start at the root, and Go's `InDir` on paths
  that no URI gives.
- `memory.rs` is `Memory`, a file tree in memory with open files over
  it. It words a failed read as the recorder's tree inside gopls does.
  The replay of `crate::metadata` uses it too.
- `views.tsv` holds the 18 cases of upstream's test and 35 more for
  what it leaves out: ports, the language of an open file, the
  environment, `go.work` files that cannot be read, replaced modules,
  folders in folders, `vendor`, other spellings of a URI, the root and
  a Windows drive as folders, and which of several views holds a file. It is
  written by `record.sh seeds`, never by hand.
- `constraints.tsv` holds 41 files whose build constraints are read in
  ways that differ. Written by `record.sh seeds` too.

A record is two Go string literals with a tab between. In `views.tsv`
the first is a case as JSON: `files` by path, `overlays` as a URI, a
language id and a text each, `folders` with the two settings and six
variables that count, the `open` URIs and the `probes`. The second has
a paragraph for each view, with its folder, its type, its root, its
`go.mod` and `go.work` files, its modules or the error for them and
what it adds to the environment, and then a line for each probe with
the views that may hold that file and the one that builds it, by their
places. In `constraints.tsv` the first is a language id, a path, a text
and extra ports, and the second is what gopls keeps of the text, quoted,
and a line with a `1` or a `0` for each extra port and then for each
port of the table. A language without build constraints has a dash.
