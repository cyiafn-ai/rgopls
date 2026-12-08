# crates/tabwriter

Go's `text/tabwriter` at Go 1.27: text in tab-terminated cells comes out as
aligned columns. gofmt's layout is this algorithm, so the Go printer needs
it byte for byte, and so does every table gopls prints on the command line.

- `Cargo.toml` inherits everything from the workspace. `gounicode` counts
  the characters of a cell as Go does. `recorded` and `gosyntax` are for
  tests only: they read the file of Go's answers and quote the output.
- `src/` holds the code.
- `tools/gofixtures/` is a Go program that records what `text/tabwriter`
  writes: `main.go` is the program. It is its own Go module, and nothing in
  the gate builds it.

## Checking against Go

The gate compares the writer with Go's output from `src/seeds.tsv`, without
needing Go: the cases of the table in Go's `tabwriter_test.go`, and 400
random texts, because the table alone let through 17 of 100 one-line
mistakes tried on the writer. After a change, compare on more random texts:

```sh
cd crates/tabwriter/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go run . > /tmp/tabwriter.tsv
TABWRITER_FIXTURES=/tmp/tabwriter.tsv cargo test --release -p tabwriter fixtures
```

`-n` sets how many texts and `-seed` picks others. Each text is up to 40
pieces drawn from the bytes that mean something to the writer, with a
random layout, a third of them the layout gofmt uses. To record
`src/seeds.tsv` again, run it with `-seeds`: it reads the table from
GOROOT and stops if Go does not write what the table expects.

On 2026-12-08 the writer agreed with Go on 1,000,000 texts: the command
above, and `-seed 2 -n 400000` and `-seed 3 -n 400000`.
