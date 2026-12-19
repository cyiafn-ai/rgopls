---
name: rgopls inlay hints
description: Read before touching golang/inlay, serve/inlay.rs or the hinted recorder
---

Thread "Build remaining smaller LSP features", 2026-12-19.

Built: `textDocument/inlayHint` (`serve/inlay.rs`, `golang/inlay/`), a
port of gopls `golang/inlay_hint.go` and `mod/inlay_hint.go`.

gopls facts:
- Kinds come from the folder's `hints` map, keys spelt exactly
  (`rangeVariabletypes` in a marker test turns nothing on). The map is
  iterated in Go map order, so with several kinds the answer joins
  them in any order. Within a kind the order is the walk's.
- Order of work: FileOf, kind switch (go.mod: `mod.InlayHint`; other
  non-Go kinds: `null`), NarrowestPackageForFile (error is
  "getting file for InlayHint: ..."), then no kinds on: `null`, then
  the range, then the walk. No hints is `null`, never `[]`.
- The range is read only if `start.line < end.line ||
  start.character < end.character` (gopls's TODO calls it wrong);
  otherwise the whole file. RangePos errors are returned as they are
  ("line number 200 out of range 0-148", "column is beyond end of
  line").
- The walk is under `Cursor.FindByPos(start, end)`, the innermost node
  holding the range. For the whole file that is the file; a range
  starting before the package name also gives the file. A range inside
  one spec of `var` starts the walk at the spec, and gopls still asks
  the spec's parent whether it is `var` (`cur.Parent()`), so
  `assignVariableTypes` answers there; `constantValues` walks from the
  `GenDecl` and gives nothing at a spec.
- `labelPart` cuts a label over 31 bytes to 28 bytes plus `...`, by
  bytes: Go's JSON then writes each byte of a split character as
  U+FFFD.
- `compositeLiteralFields` edits carry the uncut labels and every hint
  of a literal has all its edits.
- `ignoredError` suppresses `fmt.Print*`/`Fprint*`, `bytes.Buffer` and
  `strings.Builder` writes, `io.WriteString`, `maphash.Hash` writes,
  and a call whose next comment group starts on its line and holds
  "ignore error", "discard error", "can't fail" or "cannot fail".
- go.mod: ParseMod errors are the answer; then AllMetadata (awaits the
  load), one hint per module whose replace or require version differs
  from the version the build list selects (the replacement's version
  if replaced). The modules come from a Go map: several hints come in
  any order.

Proof, 2026-12-19: all 5 inlayhints marker tests pass. Seeds:
`hinted`, `hinteda`, `hintedb`, `hintedc` (two kinds each, alone,
whole file, every other line, odd ranges) and `hintedx` (other files
and kinds, kinds off or misspelt, changes, go.mod). The recorder turns
one kind on per session so gopls's answers are steady.
- Random: source 26, kind 29 (`definedSession` with `hintMethod`),
  5,002 records: 5,001 equal. The first replay found one fault, a
  range inside a `var` spec answered `null` (fixed, seeded in
  `hintedx` as ranges inside every line). The other record is a known
  gap of the server: gopls logs "fixSrc loop - last diff" when it
  parses a file without comments (`parsego.Full &^ ParseComments`, in
  check.go for imported packages and symbols.go), where an
  unterminated `/*` no longer moves the inserted `{}` before it; rgopls
  mends only with comments and logs nothing.
- Break round: 67 breaks, 51 caught, 9 did not compile, 7 equivalent
  (const check on a var decl, break or continue past the last
  parameter, a one-result tuple, a type name as callee, the package
  level filter for functions, a bad const value, await_initialized for
  go.mod). Three survivors became seed cases: a generic call through a
  package name (`strings.Of`), `fmt.Fprintln`, a const spec with fewer
  or more values than names.
- Speed (/tmp/bench/inlaybench.py, edit then whole-file hints, one
  kind on, median of 100): 2.11 vs 6.81 ms at 100 funcs (300 hints),
  39.2 vs 149.9 ms at 2,000 funcs (6,000 hints), against gopls
  v0.24.0.

Recorder traps:
- The stand-ins for `fmt`, `bytes`, `strings`, `io` and `hash/maphash`
  live on disk under `defs/std/` (Go fixture map in `documents.go`,
  Rust copy in `serve/tests/defs.rs`). Opening them as overlays of
  files that are not on disk makes gopls log "diagnostics failed: stat
  ..." and load again, which rgopls does not copy.
- The whole-line ranges of every line made one group over 1 MB; the
  seeds ask every other line.
- A seed session past about 100 asks runs over 30 s, and gopls logs
  its background imports cache refresh with a time in it: two
  recordings differ. Keep sessions shorter.
