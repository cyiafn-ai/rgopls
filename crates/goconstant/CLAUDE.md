# crates/goconstant

The values of Go constants and the operations on them: a port of Go's
`go/constant`, at Go 1.27. The type checker computes every constant
expression of a program through it: `1 << 62`, `math.Pi / 180`,
`"a" + "b"`, a rune, an array length. What it answers decides whether a
program compiles and what it means, so each function is held to Go's own
answers, the form of a value included.

- `Cargo.toml` inherits everything from the workspace. `gobig` is the
  numbers and `gosyntax` the tokens and the text of literals. `recorded`
  and `hexcode` are for the tests and `stopwatch` for the benchmark.
- `src/` holds the code.
- `examples/` holds the benchmark.
- `tools/gofixtures/` is a Go program that records what `go/constant`
  answers for small programs it makes up: `main.go` runs a program and
  writes the records, `programs.go` makes the programs, and `observe.go`
  says what is recorded of a result. It is its own Go module. Nothing in
  the gate builds it.
- `tools/gobench/` is the benchmark again, for Go's `go/constant`:
  `main.go` is the program. It is its own Go module.

## Checking against Go

Upstream's own tests are ported in `src/tests/`, from the copy of
`value_test.go` under the third-party tree. Beyond them the gate compares
with Go's recorded answers for 10,332 observations, in
`src/tests/recorded.tsv`, without needing Go. After a change, compare on
a large recorded file too:

```sh
cd crates/goconstant/tools/gofixtures
GOTOOLCHAIN=go1.27.0 go run . -n 300000 > /tmp/goconstant.tsv
GOCONSTANT_FIXTURES=/tmp/goconstant.tsv cargo test --release -p goconstant recorded
```

That takes Go a minute and the comparison a few seconds. `-seed` picks
other programs and `-bits` another size of number. After changing the
recorder, record the gate's file again:

```sh
GOTOOLCHAIN=go1.27.0 go run . -gate > ../../src/tests/recorded.tsv
```

On 2026-12-08 all 793,256 answers of the command above agreed. The first
run had 11 that differed, all one mistake: Go negates a float into 512
bits, which rounds a float that `Make` was given with more.

## Benchmark

```sh
cargo run --release -p goconstant --example bench > /tmp/rust.tsv
(cd crates/goconstant/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . > /tmp/go.tsv)
join -t "$(printf '\t')" /tmp/rust.tsv /tmp/go.tsv
```

`../stopwatch/CLAUDE.md` says how to read the lines. Both programs must
print the same work.

Lowest medians of three runs each on 2026-12-08, in nanoseconds, on a
shared machine where numbers moved by a fifth between runs:

| case | Rust | Go 1.27 | Go / Rust |
| --- | ---: | ---: | ---: |
| `literal/int` | 14 | 13 | 0.9 |
| `literal/int/wide` | 214 | 486 | 2.3 |
| `literal/float` | 294 | 489 | 1.7 |
| `literal/float/pi` | 1,922 | 2,797 | 1.5 |
| `literal/float/huge` | 1,693 | 2,369 | 1.4 |
| `literal/imag` | 341 | 542 | 1.6 |
| `literal/char` | 14 | 8 | 0.6 |
| `literal/string` | 100 | 95 | 0.9 |
| `int/add` | 7 | 10 | 1.4 |
| `int/add/overflow` | 47 | 48 | 1.0 |
| `int/mul` | 7 | 10 | 1.4 |
| `int/mul/wide` | 48 | 80 | 1.7 |
| `int/quo` | 60 | 104 | 1.7 |
| `int/quoint` | 8 | 10 | 1.2 |
| `int/rem/wide` | 83 | 113 | 1.4 |
| `int/shl` | 36 | 59 | 1.6 |
| `int/neg` | 3 | 13 | 4.3 |
| `int/cmp` | 4 | 6 | 1.5 |
| `int/i64` | 1 | 3 | 3.0 |
| `rat/add` | 1,220 | 1,895 | 1.6 |
| `rat/mul` | 1,609 | 2,075 | 1.3 |
| `rat/square` | 74 | 155 | 2.1 |
| `rat/quo` | 1,141 | 1,697 | 1.5 |
| `rat/cmp` | 64 | 138 | 2.2 |
| `rat/toint` | 3 | 7 | 2.3 |
| `rat/f64` | 114 | 224 | 2.0 |
| `rat/string` | 471 | 699 | 1.5 |
| `rat/exact` | 415 | 554 | 1.3 |
| `rat/tofloat` | 20 | 5 | 0.2 |
| `float/add` | 72 | 92 | 1.3 |
| `float/mul` | 121 | 142 | 1.2 |
| `float/quo` | 280 | 418 | 1.5 |
| `float/string` | 332 | 306 | 0.9 |
| `complex/add` | 970 | 1,589 | 1.6 |
| `complex/mul` | 4,788 | 7,791 | 1.6 |
| `complex/quo` | 3,200 | 4,686 | 1.5 |
| `string/add` | 137 | 118 | 0.9 |
| `string/chain` | 100,900 | 65,379 | 0.6 |
| `string/cmp` | 43 | 31 | 0.7 |
| `string/show` | 47 | 62 | 1.3 |

Go is ahead where a value is only handed on: `rat/tofloat` and the
string cases copy an `Arc`, which is two atomic operations where Go
copies a pointer. The 6 ns of `literal/char` were not profiled.
`string/chain` joins 1,000 pieces one at a time and reads the
result once: Go's collector frees the links, here each link is counted
and let go. `src/CLAUDE.md` says what a value costs.

## Deliberate breaks

410 one-line breaks of the sources were run against the tests of the
crate on 2026-12-08: 174 fail a test, 225 do not compile, and 11 pass.
The 11 change nothing that can be observed: the bounds of two shortcuts
that give the answer of the long way (`decimal` in `src/literal.rs`,
`SHORT` in `src/text.rs`), the rank of the highest form, a mantissa
equal to the bound of `0.999_999_5`, and the answer of `whole` in
`src/show.rs` for a number no caller gives it. The first run had 26
that passed: `&&` and `||`, the rounding slack of `to_int` and the right
side of a chain of strings had no record or test, and two pieces could
not be reached and are gone.
