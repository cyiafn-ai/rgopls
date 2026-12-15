# crates/rgopls/src/golang/definition

Where a selection in a Go file leads: gopls's `golang.Definition`
(`internal/golang/definition.go`). `of` takes the file, what
`gocheck` found in it and the store of its types, and gives a
`Target`: what the file and the types say. `crate::serve::definition`
reads the other files a target names, with the readers here.

- `mod.rs` is `of`, `Target` and `Unbuilt`, and the rules in gopls's
  order: imports, the package name, what is not built, `return`,
  `goto`, `break` and `continue`, and the object at the selection.
- `assembly.rs` is `in_assembly`, the `TEXT` line of a function in
  an assembly file: gopls's `nonGoDefinition`.
- `builtin.rs` is `place`, where a file that stands for Go's
  `builtin.go` or `unsafe.go` declares a name: gopls's `builtinDecl`,
  `decl`, the declaration around that name, which the hover of a
  built-in prints, and `type_spec`, the range of a type's name there,
  which implementations of `error` answer with.
- `tests.rs` tests the readers of `assembly.rs` and `builtin.rs` with
  texts no session has. The rules of `mod.rs` are compared with
  gopls by the sessions of `../../serve/tests/defined.tsv`.

## What gopls does, and this copies

- A definition (`definition::of`) is decided in gopls's order. An
  import path that holds the selection leads to the imported
  package, the last such import if two do. The name of the package
  clause leads to the package clause that has a comment. Then come
  a linkname line, an embed line and a doc link, none of which is
  built: any selection on one line that starts with `//go:linkname`
  or `//go:embed`, and any in a comment group with a `[`, is
  `Target::Unbuilt`, which is more than gopls takes for a directive
  or a link. Then the innermost node: a `return` leads to the result
  list of the innermost function around it and nowhere without one;
  a `goto` to the name of its label, `undefined label` without one;
  a `break` to the closing brace of the innermost loop, switch or
  select and a `continue` to the `for` of the innermost loop, or of
  the statement its label names when the label means one, and
  nowhere once a function is left. A labelled statement is found by
  the text of its name, as in gopls.
- Anything else leads to its object (`objects::at`). An embedded
  field leads to its type. When the selection is in the
  name of a function declared without a body, the object is not
  asked for its place and the assembly of the package is searched
  instead, but only after an object was found: a `return` in such a
  place cannot be.
- The regular expression for assembly, `TEXT\b.*·(name)[\(<]`, is
  read by hand: the first line with a `TEXT` that ends a word and a
  `·name(` or `·name<` after it, and of those the last, since `.*`
  is greedy.
- Go's parser resolves the names of `builtin.go` and `unsafe.go`
  (`builtin::place`): the first constant, variable, type or function
  without a receiver of a name declares it, `init` never, and in a
  list of names the last of that name is the one gopls points to.
  The method `Error` is the first name of the first element of the
  interface `error`; gopls dies where there is none.
- gopls reads the files of an imported package in header mode, which
  stops after the imports and mends nothing, because its repairs are
  all of statements and expressions. `super::header::header`
  therefore parses the text as given. A file whose package clause
  the parser gives up on has no header.

## Proof

On 2026-12-13 the server agreed with gopls on the 19 sessions of
`../../serve/tests/defined.tsv` and on 5,012 of the 5,016 sessions of
`record.sh defined`, recorded on a machine that did nothing else. It
declines the other four: three ask about a file whose package clause
does not parse, and one has a syntax error in a type argument list
that leaves the package unchecked.

A round of 151 deliberate breaks of this directory, `golang::objects`,
`golang::find::function`, `typecheck::rows` and the request in
`serve::definition` left 134 caught by the seeds and the tests here,
after two seed sessions and the tests of `tests.rs` and of
`typecheck::rows` were written for what nothing caught before (an
import path that is no string, a comment with `[`, directives in a
range of two lines, `break` to the outer of two labelled loops, to a
label that is not declared and inside a function literal, nested type
switches, a library of two files, two assembly files, a package with
two documented files, `TEXT` twice in a line). Code that did nothing
is gone: a root for the label search, a second way to say nothing in
`leaves`, a token filter in `builtin::declaring`, and the uses in
`objects::clause_var`. One break showed a difference from gopls,
which looks the package of a file up by the URI as the editor wrote
it; highlights had it too. The 17 others change no answer in the
5,016 sessions either: the first or the last of import specs, names
of an interface element and clause variables, where there is one or
all are at one place; carriage returns at the end of a comment group;
the walk that goes on after the label is found; guards that follow
from the parser or from the caller (a type assertion in a type switch
guard, a valid position, an object that ends past its file, the
`Read::Other` arm); files that cannot be read or mapped after their
package was checked; and the diagnosis steps due before a request,
which show only by time.

Measured against gopls v0.24.0 with `go1.27`, a one-character change
and a definition request until the answer, median of 100, best of 5
runs: 100 functions 0.27 ms against 1.59, 2,000 functions 3.10 ms
against 16.21, 20 files of 100 functions 3.11 ms against 9.80; peak
memory 6, 21 and 20 MB against 126, 181 and 159. The time is the
parse and the check of the package, which every request redoes.
