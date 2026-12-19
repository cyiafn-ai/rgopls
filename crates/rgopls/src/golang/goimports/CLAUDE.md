# crates/rgopls/src/golang/goimports

The edits goimports makes to the imports of a Go file, as far as gopls
asks for them: gopls's `ComputeImportFixEdits` for one added import,
which reads the part of the file before its first declaration that is
not an import (`importPrefix`), adds the import with x/tools'
`AddNamedImport`, sorts and merges the import declarations as
`ApplyFixes` does, formats that part and diffs it against what it was.
A completion item that adds an import carries these edits.

rgopls does not run goimports' printer on a tree. It models the lines
of the import declarations (`read.rs`), lays out the new ones as the
printer would place them (`block.rs`), writes that text and formats it
with `gofmt::source`. Every shape it does not model is declined, never
guessed.

- `mod.rs` is `Prefix` (`read` and `add`), `Fixed` (the edits),
  `Declined` (`Unparsed` with gopls's words where the prefix does not
  parse, `Unbuilt` for a shape that is not modelled), and helpers the
  code action of imports shares: `import_decls`, `import_spec`,
  `path_of`, `group` (goimports' `importGroup` with no local prefix),
  `spec_pos`, `prefix_end`, `first_error` and `assumed_name`
  (`ImportPathToAssumedName`).
- `read.rs` is `Shape`, what the prefix holds: no imports, one
  declaration, or several that `AddNamedImport` merges into the first;
  each spec as a `Line` with its group, path, name and comment.
- `block.rs` is `added`: where `AddNamedImport` puts the new spec, the
  rows Go's positions put each spec on, and `render`, `sortImports`
  on runs of specs, the duplicates it drops, and the blank lines
  `addImportSpaces` and the printer leave between groups.
- `tests.rs` compares the edits with goimports on the records of
  `fixed.tsv`, and with `RGOPLS_IMPORTFIX=FILE` on those that
  `record.sh importfix` wrote.
- `fixed.tsv` is the seeds of the recorder: 120 files and imports.

Declined shapes: a carriage return, a prefix that is not the whole
file where gopls parses the whole file, comments on lines of their
own between specs, line comments in a file with several import
declarations, `import "C"` with several declarations, and a spec that
shares a line with another. On 30,120 recorded cases rgopls answers
15,651 as goimports does and declines the rest; none differ.

Traps:
- `AddNamedImport` moves the path of each merged spec to the first
  declaration's keyword and keeps its length, so its end, and the
  line Go thinks it ends on, come from the keyword's line.
- `sortImports` splits runs where a spec starts more than one line
  after the previous one ends, by Go's positions, not by the text.
- `addImportSpaces` puts a blank line before the first line whose
  path is in the next group, by a regular expression over the
  printed text, once per group break, in order.
