# crates/rgopls/src/golang/wsymbol

Workspace symbols: the symbols of a file from its syntax alone
(gopls's `cache/symbols`) and the matching and ranking of a query
against them (`golang/workspace_symbol.go`). `crates/rgopls/src/serve/wsymbol.rs`
picks the packages and files of each view and writes the answer.

- `mod.rs` is `Symbol` and `of_file`, gopls's `symbolizeFile`: each
  function, method (named `Recv.Name` by x/tools' `UnpackRecv`), type,
  variable and constant at the top, and the fields and embedded types
  of struct and interface types by the path of names they are
  declared in, walked with a stack since types nest deeply.
- `matcher.rs` is `Matching`, the setting `symbolMatcher`, and
  `Matcher`, gopls's `buildMatcher`: the fields of a query, each a
  `^prefix`, `'exact`, `suffix$` (in lower case when the field has no
  capital, gopls's `smartCase`) or a fuzzy field by `gofuzzy`, and the
  whole query matched exactly for the two case matchers.
- `ranked.rs` is `Style`, the setting `symbolStyle`, `Space`, the
  package of a file, and `Ranked`, gopls's `matchFile` with its
  `symbolStore`: the shape of the name (bare, by package name, by
  path) and score by the symbolizers, the factors for packages
  outside the workspace, unexported names and depth, and the 100 best,
  best first, then shortest, then by name.

## What gopls does, and this copies

- A symbol whose score is 0 is left out at once. gopls stores it and
  drops it when it writes the answer; that changes no answer, since it
  ranks below every other.
- Offsets of a match are Go's: bytes for the exact forms and the fuzzy
  matcher, runes for the fast fuzzy one, compared with byte lengths of
  package names and paths as gopls compares them.
- Several fields multiply their scores and start at the least of
  their offsets and 0, so a match of several fields is never bare.

## Differences from gopls

- gopls matches on one goroutine per processor and merges what each
  found in the order they end, so symbols of one name and score come
  in any order, and which of them is the hundredth differs from run to
  run. Here the files are matched in order and `serve` sorts each run
  of one name by URI and place; the recorder sorts gopls's answers so.
