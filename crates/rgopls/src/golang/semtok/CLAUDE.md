# crates/rgopls/src/golang/semtok

The semantic tokens of a Go file: gopls's `golang.SemanticTokens`
(`internal/golang/semtok.go`) once it has the package, and
`semtok.Encode` (`internal/protocol/semtok`). `tokens` takes the file,
what `gocheck` found in it, the store, the imports of the package and
the part asked for, and gives the tokens unsorted; `encode` sorts them
and writes the five numbers of each for the kinds and modifiers the
editor takes.

- `mod.rs` is `Kind` and `Mods`, in the order of gopls's legend
  (`crates/rgopls/src/serve/capabilities.rs` announces the same lists), `Token`,
  `encode`, `Imports` (gopls's `importByName` over all files of the
  package, and the package name of each import path), `Typed`, and
  `Scan`, the walk: the package clause, `ast.Inspect` over each
  declaration in the part with the nodes above on a stack, then the
  comments; `token`, which drops a token outside the part, empty or
  over two lines, `multiline` and `keyword` (gopls's `findKeyword`).
- `nodes.rs` is gopls's `inspect`: keywords and operators by node,
  literals, `formatString` (the directives of the format of a
  printf-like call, by `crates/rgopls/src/golang/fmtstr.rs`) and `importSpec`.
- `idents.rs` is gopls's `ident`: the kind and modifiers of an object
  (`object_kind`, `appendObjectModifiers`), of its type
  (`appendTypeModifiers`), `isShadowing`, and `unkIdent`, the guess by
  the parent node for a name the checker did not resolve.
- `comments.rs` is gopls's `comment` and `godirective`: doc links
  (the pattern of `docLinkRegex` written out, Go's `\pL` by
  `gounicode::is_letter`), what each part of a link names, and the
  `//go:` directives gopls knows.

## What gopls does, and this copies

- gopls's `unkIdent` asks whether the node two above a case clause is
  `ast.TypeSwitchStmt` by value, which a pointer never is, so a name
  in any case clause that the checker did not resolve is a variable.
- The rest of each comment line is a token whatever the links in it,
  because gopls compares with the length of the whole comment.
- Positions in a comment are counted in Go's text of the comment,
  without its carriage returns, as gopls does.
- gopls sorts the tokens with Go's unstable `slices.SortFunc`, so
  `encode` sorts with `gosort`: a repaired file can start two tokens
  at one place.
- The store's positions of a file are shifted by where the file's
  scope starts (`objects::shift`); a shadowing test looks up the name
  at the shifted position.

## Proof

See `../../serve/CLAUDE.md` under semantic tokens.
