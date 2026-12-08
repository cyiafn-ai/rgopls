# crates/gobig/src/tests

- `mod.rs` compares the crate with the records of `recorded.tsv`, and
  with a larger file when `GOBIG_FIXTURES` names one. `answer` reads the
  operation of a record and hands it to the module of its type.
- `int.rs` answers the `int.` operations.
- `rat.rs` answers the `rat.` operations.
- `float.rs` answers the `float.` operations, and has the one test of
  what Go cannot record: a precision of zero.
- `recorded.tsv` is what `../../tools/gofixtures` wrote with `-gate`:
  Go's answers for 7,685 operations.

A record is an operation and its operands, then Go's answer. An answer
longer than 64 bytes is recorded as `#`, its FNV-1a hash and its length,
and `recorded::shorten` does the same to the answer of this crate. Where
Go panics the answer is `panic`, and the crate must return `None` there.
Where Go returns an error the answer is `!`.

Every public function has an operation in the recorder, and a function
added to the crate gets one there. An answer checks more than the text
where the text cannot show a mistake: `float.cmp` asks `==` too, and each
float result is read back from its text and must be `==` to itself.

The comparison of the gate has 30 seconds, through
`recorded::compare_within`. A
mistake that makes a loop spin then fails the test instead of hanging it.

## What the deliberate breaks showed

One-line breaks of the sources were run against these tests on
2026-12-08, three times. The ones that passed added the records of
`edges.go` or removed code that nothing reached. In the last run, of
1,286 breaks, 872 failed the tests, 289 did not compile and 125 passed.
Those 125 were read one by one, and are of these kinds:

- A break that only makes an answer slower: the greatest common
  divisor falls back to Euclid's steps, a wrong guess at a word of a
  quotient is corrected by the step after it, a capacity is a hint, the
  length from which a product is squared. The benchmark is what notices
  these.
- A break of a shortcut whose slow path gives the same answer: the sum
  of two floats far apart near its threshold, the shortcuts for a
  fraction that is an integer, a boundary where both branches agree
  (the smallest normal float).
- The sign of a zero, which the constructors drop again.
- The power-of-five limit of `Rat::parse` by one: only `1e1000000` shows
  it, which the large file records and the gate does not, for its time.

