# crates/gosemver

Semantic versions as the Go tools read and order them: a port of
`golang.org/x/mod/semver` at v0.41.0, the release gopls v0.24.0 is built
with. gopls compares module versions with that package, and so does the
`go.mod` parser, so the order and the notion of a valid version must be
Go's: a leading `v` is required, `v1` is short for `v1.0.0`, and a build
such as `+incompatible` does not count.

- `Cargo.toml` inherits everything from the workspace. `gosyntax` is for
  tests only: it unquotes the strings of the fixture file.
- `src/` holds the code.
- `tools/gofixtures/` is a Go program that records what the Go package
  answers for thousands of strings. It is its own Go module, because it
  imports `golang.org/x/mod`. Nothing in the gate builds it.

## Checking against Go

After changing the code, compare with the Go package itself:

```sh
(cd crates/gosemver/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . > /tmp/semver.tsv)
GOSEMVER_FIXTURES=/tmp/semver.tsv cargo test -p gosemver fixtures
```

The test passes without the variable, so the gate does not need Go for it.
On 2026-12-08 all 68,000 answers agreed: 8,000 strings, of which 5,891 are
versions, and 60,000 pairs.
