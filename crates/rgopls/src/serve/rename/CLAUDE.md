# crates/rgopls/src/serve/rename

`textDocument/prepareRename` and `textDocument/rename`: gopls's
`internal/server/rename.go`, and what its `golang.PrepareRename` and
`golang.Rename` read besides the file asked about. What the requests
do is in `../CLAUDE.md`, under "Questions about a file".

- `mod.rs` holds both requests: the package clause, the narrowest
  package to prepare in, the package with the most files to rename
  in (`ordinary`, gopls's `renameOrdinary`), `Files`, the files of a
  checked package as `crate::golang::rename` reads them, and the
  refusals by name.
- `package/` is the renaming at the name of a package clause, which
  moves the package (gopls's `checkPackageRename` and
  `renamePackage`).
- `global.rs` is `renamed`, the renaming of a name that other
  packages name: the packages it goes through (gopls's
  `typeCheckReverseDependencies`) and the renaming in each, with the
  objects one package takes along for the next (`renameExported`).
- `written.rs` is what the requests write: the placeholder,
  `Pending`, the edits of the packages gathered by file, sorted and
  each once, the lines of the conflicts, and the `WorkspaceEdit`
  with the files and directories a renaming moves or deletes
  (`Operation`). The changes, their writer and `Operation` are
  visible to all of `serve`, since code actions write edits too.

## Decisions

- Nothing passes from one package to the next but text: the package
  path and object path of each object to rename there, and the edits
  by their offsets in each file. A check of one package may start a
  new store, which leaves the objects of the one before behind.
- Two packages of one file (the package and its test variant) edit
  it alike; `Pending` keeps each edit once.
