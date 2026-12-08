# crates/buildconstraint

Go's `go/build/constraint` at Go 1.27: the build constraint of a
`//go:build` or `// +build` line. gofmt rewrites these lines so that the two
forms say the same, so the Go printer needs the package answer for answer.
gopls also reads constraints to tell which files a build leaves out.

- `Cargo.toml` inherits everything from the workspace. `gounicode` says
  which characters a tag may have and what white space is. `recorded` and
  `gosyntax` are for tests only: they read the file of Go's answers and
  quote strings as Go does.
- `src/` holds the code.
- `tools/gofixtures/` is a Go program that records what the Go package
  answers: `main.go` is the program. It is its own Go module, and nothing
  in the gate builds it.

## Checking against Go

The gate compares with Go's answers from `src/seeds.tsv`, without needing
Go. After a change, compare on random lines too:

```sh
cd crates/buildconstraint/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go run . > /tmp/constraint.tsv
BUILDCONSTRAINT_FIXTURES=/tmp/constraint.tsv \
    cargo test --release -p buildconstraint fixtures
```

`-n` sets how many lines and `-seed` picks others. `main.go` says what an
answer holds. To record `src/seeds.tsv` again after adding a seed, run it
with `-seeds`.

On 2026-12-08 the crate agreed with Go on 1,100,000 lines: the command
above, and `-seed 2 -n 400000` and `-seed 3 -n 400000`. 17,114 of the
first 700,000 are lines for which Go returns an expression beside an
error.
