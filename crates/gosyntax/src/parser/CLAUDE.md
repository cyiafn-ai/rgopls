# crates/gosyntax/src/parser

A port of `go/parser` for Go 1.27. `parse_file` is `ParseFile` and
`parse_expr` is `ParseExprFrom`. For every source they give the tree, the
positions and the errors that Go gives, so that the type checker and the
diagnostics built on them match gopls.

- `mod.rs` is the public side: `Mode`, `Parsed`, `parse_file`,
  `parse_expr`, the choice of stack, and the merging and sorting of errors.
- `state.rs` is `Parser`, the state every production shares: the current
  token, comment grouping, the error list, resynchronising after a
  mistake, the nesting count and the scratch stacks.
- `sets.rs` holds the token sets at which the parser resumes.
- `types.rs` parses identifiers and types.
- `structs.rs` parses struct and interface types and their fields.
- `params.rs` parses parameter, result and type parameter lists.
- `generic.rs` tells a type parameter list from an array length in
  `type T[...`.
- `exprs.rs` parses expressions.
- `stmts.rs` parses statements.
- `loops.rs` parses `for` statements.
- `switches.rs` parses `switch` and `select` statements.
- `decls.rs` parses declarations and the file.
- `tests/` holds upstream's tests and the comparison with Go.

## Structure

The gate allows one `impl` block per type, so a production is a free
function that takes `&mut Parser`. Each one is the Go function of the same
name in snake case. Keep that pairing: a reader with Go's `parser.go` open
must find the counterpart at once.

A production collects the children of a list on a scratch stack in
`Parser`, remembers where it started, and ends with `commit`, which moves
its part of the stack into the tree as one `List`. No production allocates
a `Vec` of its own.

Go's parser panics to leave a file it gives up on. Here `Parser::progress`
turns from `Parsing` to `GaveUp` or `OutOfStack`, every loop stops at the
next token test because the token reads as end of file, and `finish` in
`mod.rs` throws the tree away.

## Stack

The productions call each other as deep as the source nests, and Go allows
100,000 levels (`MAX_NESTING`). A Rust thread has no room for that, so the
parser counts two things:

- `nest_lev` is Go's count, kept the same way at the same places
  (`enter_loop` where Go counts inside a loop, `enter` and `leave` around
  a production that calls itself). Past the limit it reports Go's
  "exceeded max nesting depth" and gives up.
- `depth` counts real nesting of productions against `Budget::depth`.

`parse` first runs on the caller's stack with a depth of `SHALLOW_DEPTH`.
Source that goes deeper ends that attempt with `OutOfStack`, and the whole
parse runs again on a scoped thread whose stack is sized for the source: a
level needs at least a third of a byte of source, so the stack is
`STACK_BASE` plus `STACK_PER_LEVEL` for each level that the length allows,
up to Go's limit. If the thread cannot start, a last attempt on the
caller's stack reports Go's nesting error at the shallow depth.

Measured on 2026-12-08 with a temporary probe that recorded the lowest
stack address at each `enter`: one level takes at most 1,472 bytes in a
debug build (an interface method with type parameters) and 512 in a
release build. `STACK_PER_LEVEL` is 3,072, twice the worst case. A
production enters at most 3 levels before it reads a token. Over the 8,078
Go files of the Go 1.27 source tree the deepest nesting is 29, except for
one generated test file at 404, so real code never takes the second
attempt. Measure again after a change that adds locals to a production
that calls itself: a larger frame needs a larger `STACK_PER_LEVEL`.

## Errors

`Parsed::errors` is what Go's `ParseFile` returns as its `ErrorList`, in
the same order: the scanner's errors and the parser's, sorted by file name,
line, column and message after line directives are applied. Without
`ALL_ERRORS` an error on the line of the one before it is dropped while
parsing, and the parser gives up after more than ten. An error position
past the end of the source is moved to the end, as `go/token` does.

## Differences from go/parser

- Identifiers are not resolved. `DECLARATION_ERRORS` therefore reports only
  a package named `_`, and there is no `SkipObjectResolution` flag.
- `Trace` is not ported.
- A file that needs more than 2^27 - 1 nodes of one kind gets no tree and
  the error "file too large: the syntax tree has no room for its nodes" at
  offset 0. Go has no such limit. It takes more than 128 MiB of source.
- Errors that agree in file, line, column and message are in source order.
  Go's sort leaves their order open.
- A file name in a line directive is compared as written. Go cleans it and
  joins it to the directory of the file.
- A message that quotes source bytes that are not UTF-8 shows U+FFFD for
  each such byte, as the scanner's messages do.
