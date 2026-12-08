# crates/gobig

Numbers of any size as Go computes them: a port of the parts of Go's
`math/big`, at Go 1.27, that the constants of a Go program need. The Go
type checker evaluates constant expressions exactly through `go/constant`,
which stands on `big.Int`, `big.Rat` and `big.Float`. An answer that is one
digit off Go's changes what a program means, so every operation here is
held to Go's own answers.

- `Cargo.toml` inherits everything from the workspace and has no
  dependencies. `recorded` is for the tests and `stopwatch` for the
  benchmark.
- `src/` holds the code.
- `examples/` holds the benchmark.
- `tools/gofixtures/` is a Go program that records what `math/big` answers
  for operations on numbers it makes up: `main.go` makes the numbers and
  writes the records, `int.go`, `rat.go` and `float.go` hold the
  operations, and `edges.go` holds the numbers picked by hand, at the
  limits where a wrong branch shows. It is its own Go module. Nothing in
  the gate builds it.
- `tools/gobench/` is the benchmark again, for Go's `math/big`: `main.go`
  is the program. It is its own Go module.

## Checking against Go

The gate compares with Go's recorded answers for 7,685 operations, in
`src/tests/recorded.tsv`, without needing Go. After a change, compare on a
large recorded file too:

```sh
cd crates/gobig/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go run . -n 1000000 > /tmp/gobig.tsv
GOBIG_FIXTURES=/tmp/gobig.tsv cargo test --release -p gobig recorded
```

The numbers of that file have up to 150 words. `-seed` picks other
numbers and `-words` another size. The comparison takes half a minute,
most of it on a few texts that edits gave an exponent of hundreds of
thousands: see "Sizes" in `src/CLAUDE.md`. `-gate` leaves those out, by
the length of Go's answer, so that the gate stays under a second.

After changing the recorder, record the gate's file again:

```sh
GOTOOLCHAIN=go1.27.0 go run . -gate > ../../src/tests/recorded.tsv
```

On 2026-12-08 all 1,004,692 answers of the command above agreed.

## Benchmark

```sh
cargo run --release -p gobig --example bench > /tmp/rust.tsv
(cd crates/gobig/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . > /tmp/go.tsv)
join -t "$(printf '\t')" /tmp/rust.tsv /tmp/go.tsv
```

`../stopwatch/CLAUDE.md` says how to read the lines. The work of a case is
the bits or the bytes of its result, and both programs must print the same
work.

Lowest medians of three runs each on 2026-12-08, in nanoseconds, on a
shared machine where Go's numbers moved by a fifth between runs:

| case | Rust | Go 1.27 | Go / Rust |
| --- | ---: | ---: | ---: |
| `int/add`, 256 bits | 18 | 43 | 2.4 |
| `int/mul` | 22 | 55 | 2.5 |
| `int/quo` | 105 | 237 | 2.3 |
| `int/parse` | 188 | 358 | 1.9 |
| `int/mul/4096`, a square | 1,641 | 1,469 | 0.9 |
| `rat/add/small` | 82 | 161 | 2.0 |
| `rat/add/pi` | 1,186 | 2,319 | 2.0 |
| `rat/mul/pi` | 1,523 | 2,377 | 1.6 |
| `rat/parse/pi` | 1,050 | 1,478 | 1.4 |
| `rat/mul/4000`, a square | 3,194 | 2,993 | 0.9 |
| `float/parse` | 1,677 | 3,089 | 1.8 |
| `float/add` | 46 | 66 | 1.4 |
| `float/add/far` | 43 | 1,646 | 38 |
| `float/mul` | 123 | 124 | 1.0 |
| `float/quo` | 265 | 352 | 1.3 |
| `float/text` | 284 | 283 | 1.0 |

The two squares of 64 words are where Go is ahead: its inner loop is
assembly. What made the rest fast is no allocation where Go has none:
the greatest common divisor swaps two buffers, and a float is rounded in
the memory of its digits.
