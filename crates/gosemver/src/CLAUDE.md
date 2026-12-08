# crates/gosemver/src

- `lib.rs` is the whole package: `is_valid`, `canonical`, `major`,
  `major_minor`, `prerelease`, `build`, `compare`, `max` and `sort`.
- `tests.rs` is the table and the tests of Go's `semver_test.go`, and the
  comparison with a file of Go's answers.

The functions keep Go's shape, so that code ported from gopls reads the
same: each takes any string, and for one that is not a version it returns
the empty string, or orders it before every version. A result borrows from
its argument except where Go builds a new string, which is when a short
version such as `v1` is completed.

Numbers are compared as text, shorter first, and never converted, so a
version with a number too large for an integer still compares correctly.
