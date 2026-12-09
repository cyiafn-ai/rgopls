# crates/gover

Go versions as the Go tools read and order them: a port of Go's
`internal/gover` and of `go/version`, which puts `go` in front. The
`go` command compares the go lines of modules with the first, and the
type checker reads its language version with the second, so the order
and the notion of a valid version must be Go's: `1.21` sorts before
`1.21rc1` and before `1.21.0`, while `1.20` is `1.20.0`.

- `Cargo.toml` inherits everything from the workspace. `gosemver` orders
  the versions of a module that is not Go itself.
- `src/` holds the code.

The tables of Go's own tests of both packages are the tests. Numbers
are compared as text, shorter first, and never converted, so a version
with a number too large for an integer still compares correctly.
