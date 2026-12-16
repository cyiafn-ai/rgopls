# crates/rgopls/src/serve/rename/package

`textDocument/rename` at the name of a package clause: gopls's
`checkPackageRename` and `renamePackage`. A new name moves the
package to a directory of that name beside its own; a new path moves
it to that path in its module.

- `mod.rs` is `renamed`: the narrowest package of the file, the
  checks, the edits mapped and gathered by file, and the answer.
- `check.rs` is `moving`, gopls's `checkPackageRename`: where the
  package goes and its new name and path, or gopls's words for why
  it cannot (ignored files, a relative path, another module, a
  directory that is not empty, a name that is not its directory's).
- `clauses.rs` is `declared`, gopls's `updatePackageDeclsAndImports`:
  the package clauses of the package, its test outside it and, with
  `renameMovesSubpackages`, the packages below, and in each package
  that imports one of them the path of the import and, when the name
  changes, the name its imports without one give it.
- `files.rs` is the rest: the `replace` lines of the `go.mod` files
  of the view that name a moved directory (gopls's `updateModFiles`),
  and the renamings of files or of the directory and the deletion of
  the old one.

## Decisions

- Edits to package clauses, import paths and `go.mod` files are made
  by byte offsets in the text as read (`Edited::texts`); the renaming
  of import names goes through a checked package (`Pending`), as any
  other renaming. Both are mapped and merged by file at the end.
- The resource operations follow the edits, as gopls writes them:
  one directory renaming when the packages below move, else each file
  of the directory by name and a deletion of the directory unless the
  new one is inside it or it holds directories.
