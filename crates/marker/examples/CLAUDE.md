# crates/marker/examples

- `run.rs` runs the marker tests of a directory against a language server
  and prints how each ended, then the counts. It ends with status 1 when a
  test failed. With go1.27.0 first in `PATH`:

  ```sh
  cargo run -p marker --example run -- third_party/gopls/marker/testdata \
      /path/to/gopls
  ```

  `RGOPLS_ONLY=hover` runs only the tests with `hover` in their name.
  Status 2 means the run could not start: no server named, no `go`
  command, or no such directory. The `marker-runner` recipe of the
  verify-rgopls skill drives it.
