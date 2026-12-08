# crates/goregexp/src

A pattern goes through three stages, each a port of its Go counterpart, and
the public API in `lib.rs` runs them.

- `lib.rs` is the public API: `Regex`, `Span`, `Captures`, `quote_meta`, and
  Go's loops for `FindAll` and `ReplaceAll`.
- `fault.rs` is `SyntaxError` and its `Code`, worded as Go words them.
- `ast.rs` is the syntax tree: `Node`, `Bounds` and `Assertion`.
- `class.rs` is a set of characters as ranges of code points, with Go's case
  folding and the Perl and POSIX named classes.
- `parse/` turns pattern text into a tree.
- `compile.rs` turns a tree into a program, and expands counted repetition
  as Go's `simplify.go` does.
- `program.rs` is the program: instructions, sets, and where a match can
  begin.
- `vm.rs` is the matcher, a Pike VM.
- `template.rs` expands `$1` and `${name}` in replacement text.
- `tests/` holds the tests.

## Why a Pike VM

Go's `regexp` promises time linear in the input, and gopls relies on it:
patterns come from settings and from test files. A Pike VM keeps that
promise for every pattern, and it reports the groups of the match a
backtracking matcher would find first, which is what Go defines. It is also
the engine Go falls back to, so its corner cases are Go's: the port keeps
the order of the two branches of every choice, and compiles `x*` as `(x+)?`
when `x` can match nothing.

Go has two faster engines for special cases, a one-pass matcher and a
bounded backtracker. They give the same answers, so they are optimisations
to add when a measurement asks for them, not behaviour to port.

## Speed

Three things keep the matcher off the slow path, and all three are in
`program.rs`. A pattern that must begin at the start of the text is tried
only there. A pattern that begins with literal characters is tried only
where those bytes occur, found eight bytes at a time. Any other pattern is
tried only at a byte that some match can begin with, unless that is every
byte. A set tests an ASCII character with one bit of a 128-bit mask.

A `Regex` keeps the memory of its last search and hands it to the next one,
so a search does not allocate once the first has run. A second thread that
searches at the same moment gets fresh memory instead of waiting.

## Invariants

- A code point is a `u32`, not a `char`: a pattern may name a surrogate.
- The haystack is bytes, decoded one character at a time as Go decodes: an
  invalid byte is U+FFFD and one byte wide.
- Assertions look at the bytes on either side of a position. That is exact,
  because only ASCII bytes are newlines or word characters.
- The matcher does not recurse. Following empty instructions uses an
  explicit stack, so a large program cannot overflow the thread's stack.
- The parser does not recurse either. The tree it builds is at most 1,000
  levels deep, which bounds the recursion of the compiler.
