# crates/rgopls/src/golang/references

The references to what a selection names: gopls's
`golang.References` (`internal/golang/references.go`) as far as one
file and what `gocheck` found in it say. `crate::serve::references`
works out which packages to search, checks them, and asks here about
each file.

- `mod.rs` is the three steps of gopls's `ordinaryReferences`:
  `subject`, what the selection names; `declared` and `uses`, the
  object found again at the offset of its declaration and its uses in
  a file of a package that has that file; and `External`, the uses in
  a file of a package that imports the declaring one, which is what
  gopls's index of cross-references (`internal/cache/xrefs`) holds,
  for the object and, for a method, the methods that correspond.
- `methods.rs` is what only a method has: `Receivers`, which tells
  whether a used method corresponds to it through interfaces in a
  package of its file, and `owned`, the uses of the methods that
  correspond in a package that declares one of them.

It has no tests of its own: its rules are compared with gopls by the
sessions of `../../serve/tests/referenced.tsv`, by those of
`swept.tsv` and `sweptlib.tsv`, which ask at every token of eight
files, and for methods by those of `referencedm.tsv`,
`referencedma.tsv` and `referencedml.tsv`.

## What gopls does, and this copies

- The subject is the first object of `objectsAt` (`objects::at`). An
  object without a position, of the universe or of package `unsafe`,
  has no references: `references to builtin "<name>" are not
  supported`.
- Nothing passes between packages but text and offsets. Each check
  of a package makes its own objects for what it imports, and so
  does the copy of a package that a test sees. So the declaring
  package is searched by the file and the offset of the declaration,
  where `objectsAt` finds the object again, and an importing package
  by the path of the declaring package and the object path
  (`../objectpath`) of the object.
- In a package of the declaring file an identifier is a use when it
  is written as the object is named and what it uses is one of the
  objects found, each taken back to the object it was instantiated
  from (`Origin` of a variable or function). The name of a type
  switch finds the variables of all its clauses, so each use in a
  clause counts. The declaration is the node `objectsAt` names: the
  identifier, the name of an import, or the whole import without a
  name.
- Other packages are searched only for an object that is exported
  and has an object path. There an identifier is a use when it is
  written as the object is named and the object it uses has the
  package path and the object path looked for; a method of an instance is taken back
  to the method it was made from first. gopls's index holds exactly
  the identifiers that use an object of another package, and a
  package searched here never has the path looked for. An
  identifier without a place in the file is left out there, and is
  an error in the declaring package.
- An object is of the package scope when the scope of its package
  has it under its name. Only the direct importers can name such an
  object; a field or a method is reached through any number of
  packages.

## Decisions

- A method widens the search, as gopls's `expandMethodSearch` and
  `localReferences` do. In a package of its file a use of a method of
  the same name counts when either receiver implements the other, by
  `implementation::local::implements`, a pointer to a defined type
  that is no interface standing for it. When the method is exported
  and has an object path, `crate::serve::correspond` searches the
  method sets of the user's own packages, as `implementation` does,
  in both directions: each method found adds its package path and
  object path to what importers look for, and its package is searched
  for uses of those methods of its own scope (`owned`), and its
  importers through any number of packages. A method of `error` has
  no package and is left out.
- `External` remembers for each object it meets whether it is the
  one looked for, so an object path is worked out once per object
  and file, not once per identifier.
- A field of an instance of a generic type has no object path, in
  Go too. So it is searched for in the packages of its file only,
  where a use counts through its origin, and a use of it in another
  package is not found from the generic type either: gopls's
  behaviour, which the last seed session holds. `Lost::Generic` is
  for what `objectpath::Unbuilt` is left for.

## Proof

On 2026-12-13 the server agreed with gopls on the 22 sessions of
`referenced.tsv`, `swept.tsv` and `sweptlib.tsv` and on all 5,010
records of `record.sh referenced`, recorded on a machine that did
nothing else: 17,025 answers with places, 717 empty lists and the
errors of gopls. The random sessions list no package with a method or
a type parameter, so none is declined; the refusals are tested with the
seeds of `crate::serve`.

A round of 139 deliberate breaks of this directory,
`golang::header`, `golang::objects` and the request in `serve`
(`serve::references`, `serve::package_references`,
`serve::dependents`, `serve::location`, `lookup::with_text`,
`Packages::variants`) left 112 caught by the
seeds and the tests, after the seeds were given what nothing caught
before: an empty answer, an import without a name and one asked
about at its path, a type switch without a clause, a package that
reaches the library only through another, a field named like a name
of the package scope and used that far off, two packages with one
name, and after files are closed a field no other package can name,
a name they can, a package asked about by its name and a test
without a package under test, and a field of a type with a
parameter through two instances. Unit tests
came for `dependents` and for the order of `Packages::variants`,
and a refusal test for assembly in a package that imports the
declaring one. Code that did nothing is gone: a package the
external search compared each object with, a filter on the imports
of a file without a package clause, and the name of an import as
the node `objects::at` answers. One break does not compile. The 26
others change no answer in 2,000 of the random sessions either:

- they need a method of an instance of a generic type or an alias
  of an instance, which `gocheck` does not check yet: the origin of
  a method in another package and `Lost::Generic`;
- all objects found are at one place: the first or the last of the
  clause variables, a use of one of them, the kind in `is_method`,
  a selection of one byte at the declaration;
- they cost time only: the name filter and the memory of the use
  search, the files without the name, the declaring file read
  twice and the packages between a test and its package, where an
  equal location is dropped, the order of the packages to search,
  the lines of an open file;
- no session reaches the state: an identifier without a place in an
  importing file, an object declared in no file of its package, a
  declaring file without a package or without a parse, a file that
  cannot be read after its package was checked;
- they follow from how the `go` command lists tests: the two
  conditions on a test file in `package_references::asked_about`
  and what it answers for a test without a package under test.

Measured against gopls v0.24.0 with `go1.27`, a one-character change
and a references request until the answer, median of 100, best of 5
runs, each change a text the session has not had before: a
parameter in 100 functions 0.24 ms against 1.77, in 2,000 functions
2.89 ms against 16.45, a function in 20 files of 100 functions
2.12 ms against 9.91; a name of a library that 20 packages of 100
functions use, after a change to one of them 0.79 ms against 2.39,
asked again without a change 0.58 ms against 0.98, and after a
change to the library 2.56 ms against 6.97. Peak memory is 6 to
21 MB against 75 to 259. Before the session kept parsed files the
six were 0.33, 4.17, 3.15, 1.75, 4.25 and 1.46 ms. A change that
types one of ten texts in turn measures gopls's cache on disk
instead: gopls then answers the library case in 1.35 ms.

Where the texts to search pass what the session keeps parsed, every
file is parsed for every request: a name that 300 packages of 400
functions use takes 108 ms against 43 for gopls, at 149 MB against
690. gopls reads an index of the uses in each package there. Such
an index, made when a package is checked, is the next step.
