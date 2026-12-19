---
name: rgopls workspace symbols
description: Read before touching golang/wsymbol, serve/wsymbol.rs or the sought recorder
---

Thread "Build remaining smaller LSP features", 2026-12-19.

Built: `workspace/symbol` (`serve/wsymbol.rs`, `golang/wsymbol/`), a
port of gopls `golang/workspace_symbol.go` and `cache/symbols`.
`gofuzzy` already had both matchers (`Matcher`, `SymbolMatcher`);
`gounicode::lower_str` is Go's `strings.ToLower`.

gopls facts:
- An empty query answers `null` before any load. No match is `null`
  too, never `[]`.
- `symbolMatcher` and `symbolStyle` come from the session's options;
  `symbolScope` and `directoryFilters` from each view's folder.
  The filter is `PathIncludeFunc` of the folder's rules alone (no
  module cache rule), on the file path with the folder path cut off
  as a plain string prefix.
- Packages: workspace packages, or all with `symbolScope` `all`, less
  intermediate test variants, sorted workspace first then by more
  compiled files; each file URI belongs to the first package that
  lists it, across all views in order.
- gopls ranks on GOMAXPROCS goroutines and merges their stores in the
  order they finish, so symbols with equal score, length and name
  (one name declared in two files, `Alias` in d.go and e.go) come in
  either order. The recorder (`steadySymbols`) and rgopls sort each
  run of one name by URI and place. Which of several tied symbols is
  the 100th is random in gopls too.
- A symbol of score 0 is stored by gopls and dropped when written;
  rgopls skips it at once, which changes no answer.
- Combined fields (`out meth`) start at min(0, offsets), so the name
  is never bare; `'exact`, `^prefix` and `suffix$` lower the text when
  the field has no capital.

Proof: all 6 marker workspacesymbol tests pass. Seeds `sought`,
`soughtc`, `soughtq`, `soughtf`, `soughtx` (41 sessions; split so each
file stays under 1 MB) equal gopls on the first try after the tie
sort. Random group `sought` (source 25, kind 28, `definedSession`
with `soughtMethod`, random settings and queries cut from the texts):
5,012 sessions, 45,716 answers equal; one session lost step in the
replay while 8 replays ran at once and agrees alone.
Break round (`/tmp/brk/ws.py`, lost with the container; debug
`cargo test -p rgopls --lib sought`, about 4 s a break): 56 breaks,
36 caught, 6 no compile. Two seeds came from it: a hundred functions
that an exact query matches best in a scrambled order with thirty
fields below them (the cut at 100 and the order by name; a tie at the
cut would be random in gopls), and names of built-ins against
unexported workspace names. Survivors change no answer (the order of
fields in a file, the start offset of a query with no fields, the
package sort, which only decides between a package and its test
variant that share path and name) or need score coincidences (the
factor for unexported names outside the workspace survived 1,500
random sessions too), or need a `command-line-arguments` package,
which no seed has.

Speed (three runs, `/tmp/bench/wsbench.py`, lost): keystroke then
query 0.7 ms against gopls 1.5 (one file of 100 types with methods and
functions), 10.1 against 15.9 (20 such files; the check of the
package after the keystroke dominates), 15.6 against 20.3 (one file
of 2,000); the query alone over 20 files 1.4 against 1.7. Keeping the
symbols with each parse (`File::workspace_symbols`, a `OnceLock`)
took the query alone from 3.8 to 1.4 ms: the walk of 12,000 symbols
cost 2.1 ms a request, as gopls keeps them in its file cache.
