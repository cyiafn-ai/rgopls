# crates/rgopls/src/golang/mend

gopls's repair of a Go file with syntax errors: `parsego.Parse` in
`internal/cache/parsego/parse.go`. gopls answers every question about
a broken file from the repaired tree, and from the repaired text where
the repair added some.

- `mod.rs` is `parse`, the loop of `parsego.Parse`, `Mended`, what it
  gives, `Fix`, the kinds of repair, and `full`, one parse in gopls's
  mode.
- `text.rs` is `Text`, the text of a parse with its line starts, and
  the arithmetic of gopls's `safetoken` on it.
- `walk.rs` is the two walks: `fix_ast`, which changes the tree as it
  goes, and `fix_src`, which stops at the first text to add.
- `nodes.rs` is the repairs of the tree: `fixDeferOrGoStmt`,
  `fixArrayType`, `fixInitStmt`, `fixPhantomSelector` and
  `fixEmptySwitch`.
- `added.rs` is the repairs of the text: `fixMissingCurlies` and
  `fixDanglingSelector`.
- `snippet.rs` is `parseStmt` and `parseExpr`: a piece of the text
  parsed as a file of its own and grafted into the tree.
- `tests.rs` compares `parse` with gopls on `mended.tsv`, and with
  `RGOPLS_MENDED=FILE` on what `record.sh mended` wrote.
- `mended.tsv` is 24 files written for each repair, 9 files of
  gopls's source that random edits broke, cut down to what still
  shows a break of the port that the first seeds missed, and 300
  short files of gopls's source after random edits, each with the repairs
  gopls made, the text it ended with or `-`, and every node of its
  tree in preorder as its Go type, `Pos` and `End`, with the name of
  an identifier. `record.sh seeds` writes it.

## What gopls does, and this copies

- Parse with `AllErrors` and comments. On an error, repair the tree,
  then add text and parse again, at most ten times, repairing each new
  tree. The errors kept are those of the first parse.
- `fixAST` walks with `ast.PreorderStack`, which reads a field when it
  gets there: a node put in place of another is walked. A repair of a
  bad statement or array type walks the parent again first, and the
  walk does not go into a node it repaired. `walk.rs` keeps a stack of
  walks and reads the children of a node again after any change.
- A piece is parsed as `package fake;func _(){` + piece + `}` without
  `AllErrors`, and its positions are moved so it starts at the bad
  node, but never so far that its end passes the end of the file. A
  position past the end is clamped to it.
- A made-up `_` of gopls (a phantom selector, the condition of an init
  repair) is an `Ident` of length 0 here, whose name is `_`.
- `safetoken.Offset` accepts the position one byte past the end of
  the file, where Go's parser can end a bad expression, and answers
  the length of the file.

## Decisions

- When the tenth round still adds text, gopls logs `fixSrc loop -
  last diff` and answers from that tree. `Mended::stuck` says so, and
  the server refuses such a file instead.
- The test dump prints an empty name after `File` for a file without
  a package clause, since Go's parser gives it an `Ident` 0-0 that the
  tree here does not hold.

## Differences from gopls

A name is read from the text at its position. A piece that gopls moved
away from where its text is, by trimming blanks in `fixArrayType` or by
keeping it inside the file in `parseStmt`, has Go's positions and the
wrong names. One of 30,323 recorded files shows it: positions agree, a
name differs. Selection ranges read no names.

## Proof

On 2026-12-10 `parse` agreed with gopls on 30,322 of 30,323 files of
`record.sh mended`, the one above being the exception. One more
difference was a bad expression that ends one byte past the file,
which `safetoken` accepts; a seed has it now.

Of 42 deliberate breaks the first seeds caught 19. Eleven more changed
answers in the recordings of `record.sh mended` and `record.sh
selection`; each of those files was cut down line by line to the
smallest that still showed the break, and the 9 distinct ones are
seeds now, so the gate catches 30. The other 12 change no answer in
the 30,323 recorded files: the order of three checks, the place of a
call's parentheses, which no answer here reads, and where the walk goes
after four of the repairs.

## Speed

Measured 2026-12-10 over a pipe, a one-character change then
selection ranges at five places, median of 200 rounds, best of five
runs, rgopls against gopls. 2,000 functions: no error 1.52 ms against
5.09, a `defer x.` that only the tree repair touches 1.40 against
4.48, an `x.` that adds text and so parses twice 3.12 against 8.88.
100 functions: 0.16, 0.17 and 0.37 ms against 1.16, 0.98 and 1.32.
The second parse is the cost of added text, in both servers.
