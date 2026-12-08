# crates/gosyntax/src/parser/tests

The tests of `go/parser`, and the comparison with `go/parser` itself.

- `mod.rs` declares the files and holds what they share: where the
  vendored upstream tests are, `strings_of`, which reads a table of
  sources out of an upstream `_test.go` file by parsing it, and `preorder`,
  the nodes of a tree in the order of `ast.Inspect`.
- `dump.rs` writes a tree and its errors as text, line for line what
  `tools/gofixtures` writes for Go's tree.
- `fixtures.rs` compares the hash of that text with the hash Go recorded:
  for the seeds in `seeds.tsv` on every run, and for the file named by
  `GOSYNTAX_PARSER_FIXTURES` when that is set.
- `seeds.tsv` is Go's answer for each seed of `tools/gofixtures` in each of
  the nine modes. The tool writes it. Never edit it by hand.
- `errors.rs` is upstream's `error_test.go`: `TestErrors` over the vendored
  test data, and `TestValid` and `TestInvalid` over the tables of
  `short_test.go`.
- `ported.rs` is the tests of `parser_test.go` that need neither a file
  system nor identifier resolution.
- `depth.rs` is `TestParseDepthLimit`, made exact: for each row of
  `depths.tsv` the parser must call the nesting too deep at the very
  repetition at which Go does. It also tests a long flat file, the larger
  stack and the full tree.
- `depths.tsv` is the rows of upstream's `parseDepthTests` and five of
  this parser's own, each with the smallest number of repetitions that Go
  rejects. `tools/gofixtures -depths` writes it. Never edit it by hand.

The upstream files are read from `third_party/go/src/go/parser/` at test
time and never copied into a Rust table, so a new Go release is tested by
replacing those files.

`errors.rs` leaves out one kind of upstream expectation: an error that only
identifier resolution reports. `RESOLVER_ERRORS` lists them, and a test
checks that they are the only ones left out.

Add a seed to `tools/gofixtures/seeds.go` when a deliberate break of the
parser passes the gate, then record `seeds.tsv` again. The crate's
`CLAUDE.md` has the commands.
