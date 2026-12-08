# crates/goregexp/src

A pattern is parsed, compiled and matched, each by a port of its Go
counterpart, and the public API in `lib.rs` runs the three stages.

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
- `memory.rs` is what a search allocates and the choice of matcher: the
  backtracker first, the Pike VM from where the backtracker stops.
- `backtrack.rs` is the matcher for short searches, a bounded backtracker.
- `vm.rs` is the matcher for the rest, a Pike VM.
- `template.rs` expands `$1` and `${name}` in replacement text.
- `tests/` holds the tests.

## Two matchers

Go's `regexp` promises time linear in the input, and gopls relies on it:
patterns come from settings and from test files. A Pike VM keeps that
promise for every pattern, and it reports the groups of the match a
backtracking matcher would find first, which is what Go defines. Its corner
cases are Go's: the port keeps the order of the two branches of every
choice, and compiles `x*` as `(x+)?` when `x` can match nothing.

The Pike VM pays for that with a set of capture slots for every thread and
a queue to fill at every position, which is most of the cost of searching
one line. So the backtracker of Go's `backtrack.go` goes first. It follows
one way through the pattern at a time with one set of slots, and one bit
for each pair of instruction and position stops it from trying anything
twice, which keeps it linear. It runs programs of at most 500 instructions
and has 32 KiB of bits, both Go's limits.

Go uses its backtracker only when the whole haystack fits in the bits. Here
the bits cover a window of positions from where the search starts, so the
backtracker also finds the short matches of a long haystack, such as each
word of a file. When a match would reach past the window, the backtracker
stops and names the first position where a match can still begin, and the
Pike VM searches from there. The two give the same answers, so the choice
changes speed and nothing else. The work the backtracker did before it
stopped is lost, and it is never more than the Pike VM does on the same
positions, so a search costs at most twice what the Pike VM alone would.

Go also has a one-pass matcher for patterns that never need to choose. It
is an optimisation to add when a measurement asks for it.

## Speed

Three things keep both matchers off the slow path, and all three are in
`program.rs`. A pattern that must begin at the start of the text is tried
only there. A pattern that begins with literal characters is tried only
where those bytes occur, found eight bytes at a time. Any other pattern is
tried only at a byte that some match can begin with, unless that is every
byte. A set tests an ASCII character with one bit of a 128-bit mask.

A `Regex` keeps the memory of its last search and hands it to the next one,
so a search does not allocate once the first has run. A second thread that
searches at the same moment gets fresh memory instead of waiting. The
memory is bounded: the backtracker clears only the bits a search set, gives
back a stack deeper than 4,096 jobs, and the Pike VM's queues are made only
when a search first reaches it.

## Invariants

- A code point is a `u32`, not a `char`: a pattern may name a surrogate.
- The haystack is bytes, decoded one character at a time as Go decodes: an
  invalid byte is U+FFFD and one byte wide.
- Assertions look at the bytes on either side of a position. That is exact,
  because only ASCII bytes are newlines or word characters.
- Neither matcher recurses. Each keeps an explicit stack, so a large
  program cannot overflow the thread's stack.
- The backtracker may answer `Beyond(pos)` only if no match begins before
  `pos`. The Pike VM trusts that when it takes over.
- The parser does not recurse either. The tree it builds is at most 1,000
  levels deep, which bounds the recursion of the compiler.
