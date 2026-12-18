# crates/gofuzzy

gopls's fuzzy matchers, from `internal/fuzzy` of gopls v0.24.0: how well a
name matches what the user typed. Completion scores every candidate with
`Matcher`, and workspace symbols use `SymbolMatcher` or `Matcher` by the
`symbolMatcher` setting. Editors sort by these scores, so they are Go's to
the bit.

- `Cargo.toml` has one dependency, `gounicode`, for Go's `unicode.ToLower`.
  `recorded` is for the tests only.
- `src/` holds the code.
- `tools/gofixtures/` records Go's scores: `main.go` makes the random
  patterns and candidates and answers them, and `record.sh` runs it with a
  copy of gopls's `internal/fuzzy` taken from the module cache, because Go
  will not import an internal package from outside its module. The copy
  goes to the directory fuzzy beside `main.go`, which git ignores. It is its own Go
  module, and nothing in the gate builds it.

## Checking against Go

```sh
sh crates/gofuzzy/tools/gofixtures/record.sh -seeds > crates/gofuzzy/src/fuzzed.tsv
sh crates/gofuzzy/tools/gofixtures/record.sh > /tmp/gofuzzy.tsv
GOFUZZY_FIXTURES=/tmp/gofuzzy.tsv cargo test --release -p gofuzzy fixtures
```

On 2026-12-18 both matchers and `best_match` agreed with Go 1.27 on the
3,000 seeds and on 300,000 random records (seeds 1 and 2). Of 18 deliberate
mistakes the seeds caught 17. The one they let pass, comparing the byte
before the first byte of a symbol match without Go's `uint8` wrap, changes
no answer: the first byte of a symbol always starts a segment, which sets
its score anyway.

Speed, measured once against Go on the 8,193 names of `net/http`, six
patterns, five runs: `Matcher` 1.8 ms against Go's 2.2 ms, `SymbolMatcher`
3.5 ms against 4.8 ms, with the same sums of scores.
