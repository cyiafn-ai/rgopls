---
name: Go parser and AST (gosyntax)
description: Read before using or changing gosyntax::parser or gosyntax::ast, or building the type checker on them
---

Thread "Build Go parser and AST", PR 26 merged 2026-12-08 as main 683be93. Final break tally: 808 breaks, 761 fail or hang the tests, 45 do not compile, 2 are not observable. The 15 that hang are loops that never reach end of file; the tests have no time limit for them. The repo's `crates/gosyntax/CLAUDE.md`, `src/parser/CLAUDE.md` and `src/ast/CLAUDE.md` hold the design, the differences from Go, the commands and the benchmark table. Only what they do not say is here.

- API: `gosyntax::parser::{parse_file, parse_expr, Mode, Parsed}`; `Parsed { tree, expr, errors, lines, directives }`. `gosyntax::ast::Tree` with `get`, `list`, `all::<T>()`, `ids`, `pos`, `end`, `file`, `heap_bytes`; `visit` + `Visitor` give every field under its Go name (use it for a walker or printer).
- Not built, for whoever needs them: identifier resolution (`Obj`, `Scope`, `Unresolved`), `File.GoVersion`, `CommentGroup.Text`, a public `Walk`/`Inspect`, `ast.FileExports`, the printer (`go/printer`, `go/format`).
- Proof used: Go recorder dumps `go/ast` by reflection and hashes it per mode; 320,000 texts x 9 modes all equal. `TestParseDepthLimit` is exact through `src/parser/tests/depths.tsv` (Go's smallest too-deep repetition per row): the port matched all 49 rows at first run.
- Deliberate breaks: script `gen.py`/`run.py` style (one-line operator, literal, string and dropped-statement edits; 808 of them). First run let 74 pass the gate's seeds although the 120k-text file caught them: the gate's seed list was the weak part, not the parser. Fix was 57 seeds, the exact depth rows, a 100,001-line flat file test (a nesting count not given back only shows in a long flat file), and deleting 3 unreachable pieces that Go's parser also has (`expectClosing` after loops that only end at the bracket, the default arm of `parseFieldDecl`).
- To find a seed for a surviving break fast: make the test write every differing text to a file, run the break against the short texts of the big fixture file, take the shortest.
- A break that makes a loop spin fills the tree until memory runs out: run break scripts with `start_new_session`, `RLIMIT_AS` and `killpg`.
- Stack: measured 1,472 bytes per nesting level in debug, 512 in release. Measure again if a self-calling production gets more locals.
- Benchmark limiter: the scanner is about half of a parse. A faster parse needs a faster scanner first (`Scanner::scan`, `Cursor::next`).
- Scanner change that others may trip on: `Scanner::errors` is in report order now, not sorted by position.
