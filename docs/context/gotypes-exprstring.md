---
name: gotypes text of an expression
description: Read before using expr_string of gotypes, writing deep recursion in Rust here, or starting the checker
---

Thread "Build Go constants and checker types", 2026-12-09. PR 79 on `crates/gotypes` (Go's `exprstring.go`; merged 2026-12-09, main 733be18; the lead thread was told). The crate's `CLAUDE.md` (numbers, benchmark rows, break tally) and `src/CLAUDE.md` ("The text of an expression", differences, Go facts) hold the design. Only what they do not say is here.

Use:
- `expr_string(tree: &Tree, src: &[u8], x: Option<ExprId>) -> String` and `write_expr(out: &mut Vec<u8>, tree, src, x)` (appends Go's raw bytes). `None` is Go's nil: `(ast: <nil>)`.
- Inside the crate: `exprstring::write_within(deep, out, (tree, src), x)` puts the list at another depth; tests write every record by recursion and by the list at depths 0 to 3.
- Not built: Go's `types.ExprString` on a node that is no expression, nothing else of the checker.

Recorder:
- Record `expr`: the program is one word, the source escaped with `%xx`. Answer: the text of the top expression, then the sorted texts of every expression under it, joined by `\n`. `tools/gofixtures/exprs.go`, random stream 35, `-gate exprs > src/tests/exprs.tsv` is the eighth gate file (2,024 records, 123,725 bytes). `-run "expr <escaped source>"` asks Go one question.
- A full recording draws from 1,008,638 distinct expressions of Go's own source (`fromGo`), so it needs the Go tree at `runtime.GOROOT()`.

Go facts:
- `ParseExprFrom` gives nil only on bailout: more than 10 errors on distinct lines, or nesting past 100,000. Errors on one line are dropped, and an argument list stops at its first error.
- A 3-index slice with a missing index gets a BadExpr from the parser, so `Slice3` and "has a third index" are the same.
- Identifier names are always valid UTF-8; literals are not (also an unterminated raw string). Go writes one U+FFFD per invalid byte, `String::from_utf8_lossy` writes one for a cut-off encoding: use `gounicode::lossy`.

Lessons:
- A work list for every piece was 1.4 to 1.8 times slower than Go (7 to 8 allocations). Recursion down to a fixed depth and a list only below it is 1.6 to 2.5 times ahead with one allocation. Stack per level: about 250 bytes in release, 1.2 KB in debug, so 160 levels are safe in a test thread.
- Validating UTF-8 per name was a quarter of the time: copy bytes, validate once at the end.
- Code shape alone moves instruction counts by 6 in 100 here. Three ideas for the deep case were measured with callgrind and dropped, each made the common cases worse.
- `RUST_MIN_STACK` also changes rustc's own threads: build first, then run the test binary with it.
- A break verdict "does not compile" from the break script can be a stack overflow abort: read the log.
- Where a writer has two ways (recursion, list), let the test choose the way through a parameter and compare both on every record. That found what random input could not.

Next: the checker itself. It needs operands (mode, type, constant value), Go's error codes, constant representability, then type expressions, declarations, expressions, calls with `infer`, statements. The recorder should become source-driven (`types.Config.Check` on a file, errors and `Info` as the answer). Whether the checker is its own crate is not decided.
