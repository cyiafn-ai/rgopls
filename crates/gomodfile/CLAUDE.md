# crates/gomodfile

`go.mod` and `go.work` files as Go reads and prints them: a port of
`golang.org/x/mod/modfile` at v0.41.0, the release gopls v0.24.0 is built
with. gopls parses these files for diagnostics, hover, links, code lenses
and formatting, and its test notes in them are found through the same
parser, so positions, error messages and printed output must be Go's.

The crate reads a file in two steps, as Go does. `parse` is the syntax
half, `read.go` and `print.go`: the tree, with nothing checked.
`File::parse` and `WorkFile::parse` are `rule.go` and `work.go`: they
read the directives off the tree, check them, and rewrite its tokens.
A `File` also has the three edits gopls makes, `drop_require`,
`add_replace` and `set_require`, and `cleanup`.

`File::parse` is Go's `Parse` with no version fixer, which is how
gopls reads a file. The `go` command reads the `go.mod` file of a main
module with a fixer of its own, and that changes one thing for a file
whose versions are all written in full: a `retract` directive needs a
`module` directive, and its versions must have the major version of
the module path. `File::parse_main` reads a file that way, for
`crates/golist`. The recorder of this crate cannot hold it, since the
fixer is the `go` command's: the recorder of `golist` does, with the
seeds of its `lines.txt`.

`File::parse_lax` is Go's `ParseLax` with no version fixer, which is
how the `go` command reads the `go.mod` file of a module that is no
main module. Only the `module`, `go`, `require`, `retract` and
`ignore` directives are read. Every other line or block is passed
over, known or not, and so is a `retract` directive whose versions do
not read. A Go version that is not in the form of the `go` directive
counts as the two numbers it starts with, `1.21` for `1.21.0-rc1`,
and the line is rewritten to say that much. `File::parse_main_lax` is
that reading with the `retract` directives held to the module path:
the `go` command reads the file of a main module that way when the
first reading has errors, and says that the file is for a newer Go
where the second reading is sound and its Go version is newer than
the toolchain. `crates/golist` asks that. Nothing reads the file of a
dependency with `parse_lax` yet.

- `Cargo.toml` inherits everything from the workspace. `gosyntax` quotes
  and unquotes strings as Go does, `gounicode` says which characters are
  printable or white space, `gosemver` completes a version, `txtar` is
  for tests only: it opens the marker tests, and `stopwatch` is for the
  benchmark only.
- `src/` holds the code.
- `examples/` holds the benchmark.
- `tools/gobench/` is the benchmark again, for Go's `modfile`. It is its
  own Go module too.
- `tools/gofixtures/` is a Go program that records what the Go package
  makes of 120,000 texts: the tree, with `-rules` the directives, or
  with `-edits` the file after an edit. It is its own Go module, because
  it imports `golang.org/x/mod`. Nothing in the gate builds it.

## Checking against Go

After changing the code, compare with the Go package itself:

```sh
(cd crates/gomodfile/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . \
    ../../../../third_party/xmod/modfile/testdata > /tmp/modfile.tsv)
GOMODFILE_FIXTURES=/tmp/modfile.tsv cargo test --release -p gomodfile fixtures
```

The test passes without the variable, so the gate does not need Go for it.
On 2026-12-08 all 120,000 answers agreed: 94,849 trees with every
position, token, comment and the formatted file, and 25,151 errors with
their positions.

After changing how directives are read, compare those too:

```sh
(cd crates/gomodfile/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -rules \
    ../../../../third_party/xmod/modfile/testdata > /tmp/modrules.tsv)
GOMODFILE_RULES=/tmp/modrules.tsv cargo test --release -p gomodfile rules
```

Each of these 120,000 texts is read as a `go.mod` file, as a `go.work`
file and as the `go.mod` file of a dependency, which is `ParseLax`. On
2026-12-09 every answer agreed: 26,951 sound `go.mod` files, 8,258
sound `go.work` files and 82,587 files that are sound for `ParseLax`,
55,636 of them with errors for `Parse`, with every directive, its line
and the file as `format` prints it after the rewrite, and for the rest
every error with its position and both of its texts.

The gate has a small part of this without Go. `src/tests/rules.tsv` holds
Go's answers for the 244 seeds of the recorder. The last 27 are for
`ParseLax`. Of 38 deliberate breaks of that reading, the seeds here
and those of `crates/golist` catch 36, and the other 2 change no
answer, see "Deliberate breaks" there. Write it again after
adding a seed, and never edit it:

```sh
(cd crates/gomodfile/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -rules -seeds \
    > ../../src/tests/rules.tsv)
```

After changing an edit, compare the edited files:

```sh
(cd crates/gomodfile/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -edits \
    ../../../../third_party/xmod/modfile/testdata > /tmp/modedits.tsv)
GOMODFILE_EDITS=/tmp/modedits.tsv cargo test --release -p gomodfile edits
```

Each of the 28,542 sound `go.mod` files among 120,000 texts gets five
questions. Four are one edit of each kind gopls makes: a requirement
dropped and the file cleaned up, one to three replacements added and the
file cleaned up, the requirements set, and the requirements set and the
file cleaned up. The fifth is two or three such edits one after another,
which is how an edit meets the lines that an earlier one made. On
2026-12-08 all 142,698 answers agreed: every directive with the tokens of
its line, the tree with every position, token and comment, and the
formatted file. 1,293 of them are the refusal of two versions of one
path, where Go panics.

The gate has the seeds of this too. `src/tests/edits.tsv` holds Go's
answers for 187 questions: five for each of 35 files, and 12 written out
in `editCases`, one for each deliberate break of the code that the others
let pass:

```sh
(cd crates/gomodfile/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -edits -seeds \
    > ../../src/tests/edits.tsv)
```

## Speed and memory against Go

After changing the lexer, the parser, the printer, the tree or an edit,
measure before and after, and against Go:

```sh
cargo run --release -p gomodfile --example bench > /tmp/rust.tsv
(cd crates/gomodfile/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . > /tmp/go.tsv)
join -t "$(printf '\t')" /tmp/rust.tsv /tmp/go.tsv
```

`../stopwatch/CLAUDE.md` says how to read the lines. The small file has 24
requirements and the large one 2,000. `parse` is the tree alone and
`rules` is `File::parse`, which is the tree and the directives. `drop`,
`replace` and `flip` are the three edits as gopls makes them, each from
the bytes of a file to the bytes of the edited one: `File::parse`, the
edit, `cleanup` for the first two, and `format`. Their file is in the
order the `go` command keeps one in, with every sixth requirement
indirect. `drop` takes out the requirement in the middle, `replace` adds
a replacement, and `flip` sets every requirement with the one in the
middle made indirect. The last
two lines are not times: they are the bytes of memory that the tree of a
file with 200,000 requirements holds, and that a `File` of it holds. Rust
reads them from the growth of the process and Go from the growth of its
heap after a collection.

Lowest medians of five runs on 2026-12-08, in nanoseconds, with the factor
by which this crate is better than x/mod v0.41.0 on Go 1.27. "Before" is
the first version of each: for the tree, one with a vector of tokens and
two vectors of comments in every line, and for the directives, the port
before it was tuned:

| Case | Before | Now | Go | Factor |
| --- | --- | --- | --- | --- |
| `parse/small` | 7,844 | 4,563 | 26,118 | 5.7 |
| `rules/small` | 13,368 | 7,426 | 44,199 | 6.0 |
| `format/small` | 1,100 | 1,127 | 12,441 | 11.0 |
| `parse/large` | 596,604 | 348,992 | 2,268,272 | 6.5 |
| `rules/large` | 1,065,918 | 579,694 | 2,876,665 | 5.0 |
| `format/large` | 76,945 | 65,114 | 926,789 | 14.2 |
| `drop/small` | | 7,091 | 39,750 | 5.6 |
| `replace/small` | | 7,346 | 41,873 | 5.7 |
| `flip/small` | 9,293 | 8,758 | 44,131 | 5.0 |
| `drop/large` | | 507,374 | 2,854,693 | 5.6 |
| `replace/large` | | 469,997 | 2,642,781 | 5.6 |
| `flip/large` | 692,573 | 645,289 | 3,186,929 | 4.9 |
| `retained/huge`, bytes | 80,257,024 | 23,621,632 | 62,654,488 | 2.7 |
| `retained/rules`, bytes | | 31,842,304 | 75,973,816 | 2.4 |

The machine is shared, and a run can be half as fast as the one before
it. The count of instructions does not move: reading the large file 50
times took 600 million before the directives were tuned and 349 million
after, under `valgrind --tool=callgrind`.

The tree holds 107 bytes for each line of that file, against 365 before
and Go's 285. Of the 107, 45 are the copy of the file, 36 the line, 17 its
tokens and 10 its comments. The directives add 37 bytes for each line:
28 for a requirement, 40 for a replacement, and what the allocator keeps.

Go's number for the tree was 52,634,896 until the Go program was fixed:
it let the collector take the text of the file before the second reading
of the heap, which subtracted the text from the tree.

What made the directives fast:

- A token with no quote, bracket or comma is its own value, which one
  pass over its bytes shows. Only other tokens are unquoted and tested
  for quotes character by character.
- A version is read once. Its major version is what is before the first
  dot, because it is already in full, and `+incompatible` is looked for
  as a suffix before the version is read again for its build.
- `// indirect` as the go command writes it is compared whole.
- `gounicode::decode_first` returns an ASCII byte at once, which also
  serves `format`.

An edit is nearly all reading and printing. Under callgrind, reading
and printing the large file takes 7.26 million instructions, dropping a
requirement and cleaning up adds 0.25 million, and setting all 2,000
requirements adds 2.16 million. That last edit is the one with work of
its own, a table of the wanted requirements by path. It hashed each path
three times, and now twice: the last pass, which adds the requirements
the file did not have, is skipped when the table is empty. That took it
from 2.77 million instructions. Hashing is nearly half of what is left.

The edit rows were measured later the same day, when the machine ran
the other rows about a quarter faster for both languages, so compare
them with each other and with Go, not with the rows above.

Making room for a block's lines ahead of time, and shrinking the lists
at the end, were tried and dropped: neither saved instructions worth
the code, and both raised the memory of the process.

The lax reading, `Kind::Lax`, cost the other readings nothing: 200
readings of the large file with `File::parse` run 1,447.07 million
instructions before and after it, and take 91 and 88 ms. The
benchmark itself showed every row 3% to 13% slower for the build
with it, `parse` and `format` too, whose code did not change, and
two runs of one binary differ by 5% on this machine. Count
instructions before believing such a row.

## What is left out

- `ModulePath`, which the `go` command uses and gopls does not.
- `Comments.After`. Nothing in x/mod or gopls ever fills it, so a node
  has `before` and `suffix` only.
- Version fixers, but for what `File::parse_main` and
  `File::parse_main_lax` take of the one of the `go` command. gopls
  calls `Parse` and `ParseWork` with no fixer.
- `module.CheckPath` and the rest of x/mod's `module` package. `Parse`
  does not check a module path beyond the major version at its end.
- Go's other edits: `AddRequire`, `AddGoStmt`, `AddExclude`,
  `SetRequireSeparateIndirect` and the rest, and every edit of a
  `go.work` file. gopls v0.24.0 makes three, and has the `go` command
  make the others. `src/CLAUDE.md` says how the three work on the tree.
