# crates/goregexp

Regular expressions with the syntax and the matching rules of Go's `regexp`
package. gopls matches text with that package, and its tests use it to find
positions and to check diagnostics and messages, so the test runner and the
server both need an engine that accepts the same patterns and reports the
same matches and groups.

- `Cargo.toml` inherits everything from the workspace. `gounicode` supplies
  Go's case folding, letter and digit classes and UTF-8 decoding. `gosyntax`
  and `txtar` are for tests only: they read the vendored marker tests and
  the fixture file. `stopwatch` is for the benchmark only.
- `src/` holds the code.
- `examples/` holds the benchmark.
- `tools/gofixtures/main.go` is a Go program that records what Go's `regexp`
  answers for thousands of patterns and texts.
- `tools/gobench/main.go` is the benchmark again, for Go's `regexp`. It
  is its own Go module, because it imports the Go twin of the `stopwatch`
  crate, which times both programs the same way.

## Checking against Go

The behaviour to match is Go 1.27's. After changing the parser, the compiler
or the matcher, compare with Go itself:

```sh
GOTOOLCHAIN=go1.27.0 go run crates/goregexp/tools/gofixtures/main.go > /tmp/regexp.tsv
GOREGEXP_FIXTURES=/tmp/regexp.tsv cargo test --release -p goregexp fixtures
```

The test passes without the variable, so the gate does not need Go for it.
It answers every record four times, with the backtracker limited to 0, 64,
512 and all of its bits, so that both matchers and the passing of a search
from one to the other are compared with Go. On 2026-12-08 all 1,341,900
answers agreed: 18,394 patterns, of which 8,023 fail to compile, with
276,366 searches and 40,715 replacements. Every Unicode category, script and
alias is among the patterns, searched over the first and last character of
each of its ranges and over every character that has a case variant.

## Speed against Go

After changing the matchers or the compiler, measure before
and after, and against Go:

```sh
cargo run --release -p goregexp --example bench > /tmp/rust.tsv
(cd crates/goregexp/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . > /tmp/go.tsv)
join -t "$(printf '\t')" /tmp/rust.tsv /tmp/go.tsv
```

Each line is a case, then the median, lowest and highest nanoseconds of one
operation over seven samples, then the work one operation did. The work of
the two programs must agree. On a shared machine the samples of one case
spread by a fifth and a whole run can be half as fast again, so run each
program three times and compare the lowest medians.

Measured that way on 2026-12-08, in nanoseconds, with the factor by which
this crate is faster than Go 1.27:

| Case | What it is | Before the backtracker | Now | Go | Factor |
| --- | --- | --- | --- | --- | --- |
| `line/literal` | `didOpen` in one line | 311 | 106 | 118 | 1.1 |
| `line/groups` | three groups in one line | 1,247 | 266 | 458 | 1.7 |
| `line/anchored` | `^func .*\{$` on one line | 3,409 | 789 | 908 | 1.2 |
| `line/miss` | three groups, no match | 4,215 | 2,449 | 4,321 | 1.8 |
| `file/words` | every `\w+` in 16 KiB | 520,591 | 164,641 | 764,699 | 4.6 |
| `file/issues` | every issue link in 16 KiB | 621,798 | 316,100 | 1,182,619 | 3.7 |
| `big/words` | every `\w+` in 1 MiB | 36.6 ms | 18.5 ms | 117.9 ms | 6.4 |
| `big/hard` | Go's `Hard` on 1 MiB | 29.1 ms | 29.4 ms | 35.6 ms | 1.2 |
| `big/easy0` | Go's `Easy0` on 1 MiB | 355,437 | 381,990 | 246,111 | 0.6 |
| `runs/beyond` | 17 matches of 60,000 bytes | 36.4 ms | 42.8 ms | 39.0 ms | 0.9 |

Compiling, measured the same way after Unicode classes were added, where
"before" is folding one character at a time:

| Case | What it is | Before | Now | Go | Factor |
| --- | --- | --- | --- | --- | --- |
| `compile` | three groups | 2,213 | 2,362 | 5,603 | 2.4 |
| `compile/fold` | `(?i)[\x{80}-\x{10FFFF}]` | 1,698,304 | 158,083 | 2,932,685 | 18.6 |
| `compile/unicode` | `(?i)[\p{L}\p{M}\p{N}]+` | | 207,653 | 107,112 | 0.5 |

Three cases lose to Go. `big/easy0` is a plain literal, where Go searches
with assembly. `runs/beyond` is the worst case for the backtracker: every
match is longer than its bits cover, so it works for nothing before the
Pike VM starts, which costs a fifth here and can cost at most as much again
as the Pike VM alone. `compile/unicode` folds three large classes by
walking the case variants of each member, where Go has a table of the
variants of each category ready.

Not built, because no measurement asks for them yet: a one-pass matcher, a
search that skips the matcher when the whole pattern is a literal, a
vectorised byte search, and one shared set for classes that are equal,
which a pattern with many copies of `\pL` would gain from.

## Differences from Go, on purpose

- The limits on nesting depth (1,000) and program size are Go's, measured on
  this crate's syntax tree. Go factors common prefixes out of alternatives
  before it measures, so a pattern within a few levels of a limit can fall
  on the other side of it.
- `Regexp.Longest`, the POSIX syntax, and the `Reader`, `Func`, `Literal`
  and `Split` methods are not ported. Document links will need `Longest`:
  gopls finds URLs with `mvdan.cc/xurls`, which asks for the longest match.
