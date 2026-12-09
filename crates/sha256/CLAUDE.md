# crates/sha256

The SHA-256 hash. The `go` command names what it trusts by it: a line
of `go.sum` is the hash of a module's files or of its `go.mod`, and the
command hashes every `go.mod` it reads from the module cache and
compares. `crates/golist` has to do the same to answer as the command
does, and the standard library of Rust has no hash of this kind.

`digest(data)` is the digest of a whole input. `Sha256` takes the input
in pieces with `update` and gives the digest with `finish`.

- `Cargo.toml` inherits everything from the workspace. `hexcode` and
  `stopwatch` are for the tests and the benchmark only.
- `src/` holds the code.
- `examples/` holds the benchmark.
- `tools/gofixtures/` is a Go program that records the digests of
  Go's `crypto/sha256`. It is its own Go module. Nothing in the gate
  builds it.
- `tools/gobench/` times Go's `crypto/sha256` on the cases of the
  benchmark. It is its own Go module.

## Checking against Go

The gate compares with the digests Go recorded for 267 inputs: every
length from nothing to 260 bytes, where the padding of the last block
takes every form, and six longer ones. To record them again:

```sh
(cd crates/sha256/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . \
    > ../../src/testdata/digests.tsv)
```

## Deliberate breaks

On 2026-12-09, 42 one-line breaks of `src/lib.rs` all failed the
tests: every rotation and shift count, a word of the schedule taken
from one place off, the three logical functions, one digit of the
first and last constants, the padding, the byte orders, and the
bookkeeping of `update`.

## Benchmark

```sh
cargo run --release -p sha256 --example bench
(cd crates/sha256/tools/gobench && GOTOOLCHAIN=go1.27.0 go run .)
```

On 2026-12-09, median of one run of each, in microseconds:

| input | this crate | Go |
| --- | --- | --- |
| 1 KiB | 3.9 | 0.6 |
| 16 KiB | 59 | 8.6 |
| 1 MiB | 3,821 | 548 |

Go is seven times faster because it uses the SHA instructions of the
processor, 1.9 GB a second against 275 MB here. Rust reaches those
instructions only through `unsafe`, which this workspace forbids. For
the `go.mod` files of a module cache that is a few microseconds each.
Hashing the text of every source file at this speed would show, so a
caller that only needs a key of its own should not take this hash.

Building the 64 words of a block's schedule in one array first made
the hash 2.2 times faster than keeping 16 of them in a ring that
turns once a round (8.5 ms for 1 MiB before).
