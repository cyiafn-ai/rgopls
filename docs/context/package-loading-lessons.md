---
name: package loading, tools and lessons
description: Read before recording, breaking or profiling gobuild or a crate proven the same way
---

From the thread "Build package loading", PRs 48 and 52, 2026-12-08. Adds to package-loading.md.

- The module index is internal to cmd/go. `crates/gobuild/tools/importfixtures/record.sh` hard-links the Go tree to `/tmp/rgopls-importfixtures/goroot`, copies the recorder in as a test of `cmd/go/internal/modindex` and runs `go test` there (`go test -overlay` refuses files under GOMODCACHE). Prefix recorder identifiers (`rec`): the package has its own names.
- Always record a second random seed (`RGOPLS_SEED=2`): the first 200,000 records agreed and the second run found two real bugs.
- `RECORDED_SHORTEST=<file>`: `compare_file` appends the shortest differing record. A break that the seeds let pass is rerun on the large file, and that input becomes a seed. Loops in the Go seeds file (one seed per character or verb) kill whole families of survivors.
- Break runs in parallel: copy the repo without `target` and `.git` to /tmp/w0..2 and run one runner per copy on every third break (a gobuild break takes about 5 s, 359 breaks under 15 minutes). Scratch runner `/tmp/breaks/run2.py <root> <spec.py> <log> <k> <n>` with `BREAKS = [(file, old, new)]`; it must restore the file in `finally` and kill the process group on timeout. A break that leaves a name unused does not compile: use `|| true`, `&& false`, `if false { .. } else { .. }`.
- Profiling: the release profile strips symbols and fat LTO inlines everything. Use a scratch crate in /tmp with a path dependency, `debug = 1` and `#[inline(never)]` driver functions, then `valgrind --tool=callgrind --toggle-collect='prof::scan'`. Instruction counts are steady where the container's clock is not.
- Found by the profile: `str::contains(char)` on a constant is a memchr call per character (use `matches!`); a `tree.pos(node)` walk is slower than reading the field; a path string per import was a fifth of judging a directory (keep the place, make the path on demand); a byte-at-a-time state machine over comments (search for the end instead).
- Never set `RUST_MIN_STACK` for a `cargo` command: rustc reads it too. rustfmt rewrites one-line `if/else` and long `matches!`, so break scripts must match formatted text.
- Gate: `similar_names` (`context` beside `content`), one `impl` per type, `partial_pub_fields`, `unnameable_types` (a pub impl that mentions a private type), `variant_size_differences`, `type_complexity` on a tuple in `Vec` or `Result` even in an example, 500 lines per file (inline a one-caller helper to get under).
- A rebase onto a main that another thread moved: conflicts were in `crates/gounicode` exports and its notes. Check main for a new export before adding one.
- Go quirks ported: `// +build` counts only before the last blank line of the leading comments; a NUL is an error only before the first syntax error of the header; go/parser stops at an error in the first token; the scanner reports a byte it cannot read when it reads ahead, which for the byte after a `/*line*/` comment is before the directive applies; `//line` without a column gives column 0 to everything under it; `ErrorList.Sort` uses the cleaned real path.
