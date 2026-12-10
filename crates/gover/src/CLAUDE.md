# crates/gover/src

- `lib.rs` is `internal/gover`: `compare`, `lang`, `is_valid` and
  `from_toolchain` for versions without `go` in front, and what the
  `go` command adds for modules: `mod_compare`, `is_toolchain` and
  `lookup`, a line of a `go.mod` or `go.work` file read without parsing it.
- `version.rs` is `go/version`: `lang`, `compare` and `is_valid` for
  names such as `go1.21.3`.
- `tests.rs` holds the tables of Go's own tests of both packages and
  the tests of what the `go` command adds.

Each function takes any text. What is no version is the empty version:
it compares equal to the empty text and has no language version. A
result borrows from its argument except where Go builds a new string,
which is a major version other than 1 without a minor one.
