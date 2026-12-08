# crates/doccomment

Go's `go/doc/comment` at Go 1.27, as far as gofmt uses it: the parser of a
doc comment and the printer that writes it back in the standard form.
gofmt runs every doc comment through the two, so the Go printer needs them
answer for answer. The Markdown, HTML and text printers of the package are
not here.

- `Cargo.toml` inherits everything from the workspace. `gounicode` says
  what a letter, white space and punctuation are. `recorded` and
  `gosyntax` are for tests only: they read the file of Go's answers and
  quote bytes as Go does.
- `src/` holds the code.
- `tools/gofixtures/` is a Go program that records what the Go package
  answers: `main.go` is the program. It is its own Go module, and nothing
  in the gate builds it.

## Checking against Go

The gate compares with Go's answers from `src/seeds.tsv`, without needing
Go. After a change, compare on random texts too:

```sh
cd crates/doccomment/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go run . > /tmp/doccomment.tsv
DOCCOMMENT_FIXTURES=/tmp/doccomment.tsv \
    cargo test --release -p doccomment fixtures
```

`-n` sets how many texts and `-seed` picks others. `-std` records every
doc comment of the standard library in place of random texts. To record
`src/seeds.tsv` again after adding a seed to `main.go`, run it with
`-seeds`.

On 2026-12-08 the crate agreed with Go on 1,300,000 random texts (the
command above, and `-seed 2 -n 500000` and `-seed 3 -n 500000`) and on the
159,076 comments of `-std`.

A new seed goes into `more` in `main.go`. The 400 random texts at the end
of `seeds.tsv` start from Go's testdata alone, so they stay the same.

A comment prints the same whether `[os]` in it is a doc link or plain
text. A link shows only in what is around it: text is scanned for URLs
and quotes in the pieces between links, so `http://h/[os]''` ends in a
right double quote if `[os]` is a link and is one URL if not. Seeds that
are about links are written that way.
