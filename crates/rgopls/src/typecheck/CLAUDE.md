# crates/rgopls/src/typecheck

The types of the packages of a view: what gopls's `typeCheckBatch`
(`internal/cache/check.go`) does with `go/types`, done with `gocheck`.
Nothing here knows a session or a request: `serve::checking` asks
for the packages a diagnosis is about and turns the findings into
diagnostics, and asks for the package of a request about a file.

- `mod.rs` is `Typed`, the checked packages of one view, and
  `Typed::diagnose`, gopls's `Snapshot.PackageDiagnostics` without
  what the `go` command said: what is wrong with each package asked
  about, checked after the packages it imports. `Typed::inspect` is
  gopls's `Snapshot.TypeCheck` of one package for a request: what
  `gocheck` found in each of its files, to read with `Typed::store`.
  `Texts` is where the
  files are read from, with a `Stamp` that tells one text of a file
  from another, and `Request` is what a check depends on besides the
  texts: the graph, the kind of view, the Go release, and whether the
  editor shows related places.
  `Typed::place` is the file and offset of a position of the store,
  for the place of an object. `Typed::pkg_of` checks a package and
  gives its package in the store, and `Typed::store_mut` lends the
  store to make methods of instances in, for a search across
  packages.
- `rows.rs` is `Rows`, where the files of a checked package lie in
  the store's row of positions: what Go's `FileSet` knows of them.
  Each check keeps its own.
- `version.rs` is `go_version`, the Go version a package is checked
  at.
- `findings.rs` is `Finding`, one thing wrong with a file, and `of`,
  gopls's `parseErrorDiagnostics` and `typeErrorsToDiagnostics`: the
  first syntax error of each file, and the errors of the checker with
  their ranges, codes and related places.
- `import.rs` is `Imports`, the `gocheck::Importer` of one package:
  gopls's importer in `typesConfig`, with its words for an import
  without a package.
- `tests/` tests, with texts and packages made up there, what
  stands and what is checked again, what is declined, that a package
  Go panics on leaves the others their answers, the words for
  imports, the Go version of a package and where an error ends.
  The sessions of `../serve/tests/typed.tsv` compare whole packages
  with gopls.

## What gopls does, and how it is done here

- A package is checked after every package it imports, at any depth.
  gopls checks dependencies without function bodies or reads their
  export data; here they are checked in full, which gives the same
  types (`gocheck` has no way to leave bodies out yet).
- All packages of a view are in one `gotypes::Store`, as gopls has
  one `FileSet` and shares types between packages. The store only
  grows, so `Typed` counts the packages of checks that no longer
  stand and starts a new store when they outnumber the standing ones
  by `SPARE`.
- A check that says `stuck` is where Go's checker panics, and gopls
  dies of it. Here the package is declined. The mark stays in the
  store and every later check there would say it too, so the
  packages whose turn comes later in the walk are passed over
  (`Outcome::Passed`), and before the next package that is asked
  about `Typed::renew` starts a new store and the walk is done once
  more. The checks that declined a package stand through that,
  because they left nothing in the store, so a package Go panics on
  is looked at once for as long as it and its imports stay as they
  are.
- A check stands while it read what is there now (`Pass::stands`):
  the same listed package (the same `Arc`, so a package listed anew
  is checked anew), the same `Stamp` for each file, and the same
  checks of its imports, by their serial numbers. A pass looks at
  each package once (`settled`).
- What the checker found in the files (`gocheck::Checked`) is kept
  for a package with an open file and for one a request asked for,
  and dropped for the others, whose findings are all a diagnosis
  needs. A check that kept nothing does not stand for a request
  about its package, which is then checked once more. The trees are
  not kept here: a check asks its `Texts` for each file parsed
  (`Texts::parsed`), and the session keeps the parse for the text,
  so a request about the file walks the tree the check walked, or
  one parsed again from the same text, in which the identifiers
  mean the same.
- The package gets the name `go list` gave it (`Config::name`): a
  file of another name, or without one, is `package X; expected
  package Y`, and a package whose files all have another name is
  still imported by its listed name.
- The Go version is `go` and the version of the module, or else
  `go1.<release>` of the view's `go` command, and nothing when that
  is not a plain version or is newer than gopls's own Go 1.27
  (`go_version`, gopls's `validGoVersion`).
- Package `unsafe` is not checked: the universe has it.
- An import is answered from the listed imports of the package
  (`DepsByImpPath`). One that is not listed is `missing metadata for
  import of "<path>"`; one without a package is worded by the kind of
  view (`import::missing`, gopls's `missingPkgError`); a package that
  is internal to another tree is `invalid use of internal package`,
  unless a driver lists the packages.
- A file with a syntax error gets its first error, at an empty range
  in the text as gopls mended it, with the source `syntax`, and what
  the checker says of that file is left out. The other files of the
  package keep their errors.
- An error of the checker with a start and an end keeps them and its
  code. One with only a place loses its code, and its end is found
  as gopls's `typeErrorEndPos` finds it (`end_of`): after the token
  at the place, of which an operator counts for nothing, and on to
  the next of `` \n,():;[]+-*/`` unless that byte comes first.
- Errors whose words start with a tab continue the one before. Each
  part is a finding of its own with the words of the first and
  `(this error: <part>)`, or `(see details)` for an editor that shows
  related places; the first points to each later part with that
  part's words, and each later part points back with no words.
- A part without a place, or in a file of another package, is left
  out, as in gopls.

## Declined

`Typed::diagnose` answers nothing for a package it cannot check, and
`serve::checking` then logs that types are not checked:

- `gocheck` declines the package (today `import "C"` and an
  interface of more than twelve methods two of which share a name),
  or a package it imports is declined.
- A file for the compiler cannot be read, or there is none, or an
  assembly file of the package cannot be read: gopls reads those in
  a check too (`parseAsmFiles`) and fails every request about the
  package with Go's error. A check stands by the texts of both.
- The first syntax error of a file is where a line directive names a
  file (`File::displaced`). gopls looks for the place of the error in
  the file of that name, which fails with a log message or puts the
  error into another file of the package.
- A check says `stuck`: Go's checker panics there, and gopls with
  it.

## Differences from gopls

- gopls's analyzers are not run, see `../serve/CLAUDE.md`.
- Two findings of one file with the same range and words keep the
  order of the checker. gopls sorts what it walked a map for with a
  sort that is not stable, so there the order differs from run to
  run.

## Proof

The seed sessions of `../serve/tests/typed.tsv` compare whole
sessions with gopls v0.24.0 in the gate, and `record.sh typed` records
random ones (`../serve/tests/CLAUDE.md`). `tests/` holds what no
session shows.
