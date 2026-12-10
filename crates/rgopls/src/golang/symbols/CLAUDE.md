# crates/rgopls/src/golang/symbols

The symbols of a Go file: gopls's `golang.DocumentSymbols`
(`internal/golang/symbols.go`), which reads the repaired syntax tree
and nothing else. `../../serve` writes them as a tree or a flat list.

- `mod.rs` is `symbols`, which gives `Symbols`: every `Symbol` in one
  list, with the indexes of the top ones and of each symbol's
  children. `Kind` is the LSP's `SymbolKind` as gopls uses it.
- `tests.rs` compares `symbols` with gopls on `symbols.tsv`, and with
  `RGOPLS_SYMBOLS=FILE` on the 30,000 files that `record.sh symbols`
  wrote (`dump/symbols.go` of the recorder).
- `symbols.tsv` is 14 files written for the symbols, the files of
  `../folding.tsv` and 300 short files of gopls's source after random
  edits, half of them broken, each with gopls's answer: a line per
  symbol, children after their parent with a dot more in front, then
  the kind, the quoted name and detail, the range and the selection
  range. `record.sh seeds` writes it.

## What gopls does, and this copies

- A function named `_` has no symbol, nor has any other name `_`. A
  function with a receiver is a method, named `(<receiver type>).<name>`
  by Go's `ExprString` when the receiver list has a field, else by its
  name alone. The detail of a function is `ExprString` of its type.
- A type is a struct (detail `struct{...}`, or `struct{}` without
  fields), an interface (`interface{...}` or `interface{}`) or else a
  class, whose detail is `ExprString` of the type. The fields of a
  struct and the methods and embedded types of an interface are its
  children, and a field whose type is a struct or interface type has
  children of its own. A struct under a pointer or in a slice is a
  class without children.
- A field with names is one symbol per name, sharing detail and
  children, with the field as its range. An embedded field is named
  by the identifier it embeds, seen through `*`, type arguments and a
  package name; otherwise its name is its detail.
- Constants and variables are one symbol per name, with the spec as
  range, and a detail only when the spec has a type.
- A declaration that has no place in the file is left out. A child
  without one gets the range `0:0-0:0`.

## Decisions

- Children are indexes into one list, and the symbols of one type
  expression are made once (`details`, a map by expression): gopls
  makes a new list for each name of a field, which the editor gets as
  copies anyway.
- The walk of the type expressions is a loop: a type can nest deeper
  than a stack allows.

## Proof

On 2026-12-10 all 30,400 records of `record.sh symbols` and the seeds
agreed. Of 18 deliberate breaks the seeds caught 14. The others change
no recorded answer: the number of `Class`, which the dump writes by
name and the server sessions check, a test of `var` that equals the
one of `const`, and two checks that the parser never reaches.
