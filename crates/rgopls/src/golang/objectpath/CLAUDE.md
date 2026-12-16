# crates/rgopls/src/golang/objectpath

The name of an object within its package: `objectpath.For` of
x/tools. gopls finds the uses of an object in other packages by it,
because each package it checks has objects of its own for what it
imports, and the same goes for the test copy of a package.

- `mod.rs` is `of`, the path of an object or nothing, and the walk
  that finds it.
- `decode.rs` is `object`, the object a path names in a package or
  nothing: `objectpath.Object`, which a renaming finds a name by in
  each package that can name it. It takes only paths that `of`
  wrote, so it lacks Go's errors for a path that does not parse or
  that leads out of its package.
- `tests.rs` compares `of` with Go on `objectpath.tsv`, and with
  `RGOPLS_OBJECTPATH=FILE` on what `record.sh objectpath` wrote, and
  checks that every path leads back to its object with `object`.
- `objectpath.tsv` is seven packages written by hand, the seeds of the
  highlights, the folding ranges and the enclosing paths, and 200
  short files of gopls's source after random edits. A record is the
  length of the text of a package `q` that the file can import, a
  line feed, that text and the text of the file; the answer is a
  word for each identifier that has a name, in the order of
  `ast.Inspect`: the name, `=` and the path of its object, `-` for
  an object without a path and `?` for an identifier without an
  object. `record.sh seeds` writes it.

## What Go does, and this copies

- A path is a name of the package scope and then steps, each a
  letter and for some a number: `.` from an object to its type, then
  `U` under a defined type, `a` behind an alias, `E` and `K` to an
  element and a key, `P` and `R` to parameters and results, `T`, `r`
  and `C` to type parameters, those of a receiver and a constraint;
  and to an object again with `F` a field, `A` a parameter or
  result, `M` a method and `O` the name of a type parameter.
- An object of the package scope is its name, if it is exported or a
  type. A constant, a label, the name of an imported package, a
  local variable, a type that is local and an object of the universe
  have no path. A function of package `unsafe` has one: its name.
- A method of a defined type that is no interface is `T.M` and its
  place among the methods of `T` in the order of the source, by the
  name of the type and not of an alias (`concreteMethod`).
- Every other object is searched for: first from each type name of
  the scope in the order of the names, through its type parameters
  and what is under it or behind it, then from each exported object
  that is no type through its type, and from each type name through
  the methods of the defined type it names. The first way found is
  the path. So the parameter of a method is named through an alias
  that comes before the type by name, though the method is not.
- The walk stops at a defined type and at a basic one, and takes a
  method of an interface and the name of a type parameter once. The
  methods of an interface are all of its type set in the order of
  their ids, the embedded ones too; a method and a type parameter of
  another package is left out, but a method keeps its number. The
  receiver of a method is not walked to, so it has no path.
- A field of a struct that only a local variable, a variable that is
  not exported or a local type holds has no path.

- `object` takes what is behind an alias before each step, so the
  step behind an alias does nothing and the type parameters of an
  alias are those of what it stands for: a path to one of them
  leads nowhere, in Go too.

## Decisions

- The walk keeps the steps to take in a list where Go recurses: a
  type can be nested as deep as the text is long. A step keeps how
  long the path was before it.
- Go has a second way to the same answers that builds an index of a
  whole package, which gopls's index of references uses. It gives an
  object the first path the same walk finds, so `of` is both.
- A field or a method of an instance of a generic type has no path:
  the walk stops at a defined type, so it comes to the parts of the
  generic type and never to those of an instance. gopls therefore
  finds no reference to such a field from another package.
- A method declared on a generic type has a receiver that is an
  instance; like Go's `concreteMethod`, `of` finds its index among
  the methods of the generic type.
- `Unbuilt` is left for a walk that comes to the methods of an
  instance through an alias, and to an interface without a type
  set.

## Proof

On 2026-12-13 `of` agreed with Go for every identifier of the 301
records of `objectpath.tsv` that `gocheck` checks (14 declined, with
generic functions) and of 28,772 of the 30,314 records of
`record.sh objectpath` (1,542 declined, none by `Unbuilt`).

A round of 55 deliberate breaks of `mod.rs` left 35 caught by the
seeds, after a seventh seed was written for five that nothing caught
(an alias inside a type, a method that the key and the element of a
map or the parameters and the results of a function type both lead
to, a receiver named by an alias that comes first by name). Two
showed code that did nothing and is gone: a test of exported names
beside the one `gotypes` has, and a test for defined interfaces
before their methods are listed, of which they have none. One broke
nothing. The 17 others change no answer in the 30,314 records
either: the walk takes a method of an interface and a type parameter
once and leaves those of other packages out, which saves steps and
finds no other first way; a signature has no type parameters of its
own and of a receiver at once; what is under a defined type is
settled when a check ends; nothing checked has an instance yet; and
the answers `of` gives before it walks, for local objects and the
like, are those the walk would give later.
