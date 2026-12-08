# crates/rgopls/examples

- `views.rs` times `Workspace::select`, the choice of the views of a
  workspace, on three workspaces held in memory. `dump/bench.go` in the
  `tools/gofixtures` directory of the crate has the same cases for
  gopls's `selectViewDefs`, and `record.sh bench` runs it.

```sh
cargo run --release -p rgopls --example views
crates/rgopls/tools/gofixtures/record.sh bench
```

A case added here is added to the Go program too, with the same name,
so that the two outputs join line by line, and the work column of the
two must agree. Both programs find a file by the cleaned path of its
URI, so a read costs the same kind of work in each.

Lowest medians of three runs on 2026-12-08, in microseconds for one
choice, rgopls against gopls v0.24.0: `views/work` 10 against 27,
`views/module50` 164 against 556, `views/ports` 49 against 341.
