# crates/gocheck/src/tests

- `mod.rs` names the test modules.
- `recorded.rs` compares the checker with Go's recorded answers:
  `the_recorded_packages_agree` and `the_random_packages_agree` on
  the files of the gate, `a_recorded_file_agrees` on the file
  that `GOCHECK_FIXTURES` names,
  and `one_package_in_full`, which writes the unshortened answer for
  the package of `GOCHECK_ONE` and `GOCHECK_VERSION` to the file of
  `GOCHECK_OUT`, to be put beside Go's `-run` answer.
- `render.rs` writes the answer of the checker as the recorder writes
  Go's: its `Writer` writes each of the nine parts of a record.
- `loading.rs` is the packages of a record: `groups` reads them from
  the words, and `answer` checks them into one store, the last
  first, with an importer that knows the ones checked and package
  `unsafe`, and gives the nine parts for the first, or one of the
  words below.
- `sets.rs` writes the seventh part, the type sets of the interface
  types as written: `type_sets`.
- `made.rs` writes the ninth part, the instances of generic types
  that the source writes: `written` finds them, `unders` asks for
  the type under each, which expands it as the recorder's question
  does, and `instances` writes them.
- `ring.rs` is `names_ring`, the recorder's rule for the packages on
  which Go may never end.
- `recorded.tsv`, `recorded2.tsv`, `recorded3.tsv` and
  `recorded4.tsv` are what the recorder wrote with `-gate hand`, the
  first 1,200 records, the next 800, the next 600 and the rest: Go's
  answers for the 1,558 packages written by hand, each at two Go
  versions, and for 3 at a version of their own. `random.tsv`,
  `random2.tsv` and `random3.tsv` are what it wrote with `-gate
  random`, 400 each of 1,200 random packages. `bodiless.tsv`,
  `bodiless2.tsv` and `bodiless3.tsv` are what it wrote with `-gate
  bodiless`, in thirds: the packages by hand at the newest version and
  400 random ones, checked without function bodies. They are ten
  files because one may not pass a million bytes.
- `deep.rs` tests nesting past one stack: parentheses, chains of
  operators, constants that refer to the next one, pointer types, and
  the deepest chain that is checked beside the first that is not.
  `outcome` there checks one file and answers the errors and the value
  of the constant `a`, `checked` reads the answer for one file
  with any reader, and `nodes` gives the nodes of a tree in the order
  of the source.
- `stuck.rs` tests the packages that Go does not answer: a ring of
  names behind parentheses gets its errors, the three packages on which
  Go panics are `stuck` and still answered, a name that is looked
  for in two structs that embed each other is reported as missing,
  where Go never ends, the one on which its stack overflows is
  declined for its depth, and a package that Go answers is not.
- `order.rs` reads the order of the values of the variables as a
  caller does: the steps across two files, one step for variables that
  share a value, and no step for a package without values.
- `shapes.rs` tests what no record shows of struct, function and
  generic types: a function type keeps the scope of its parameters,
  and a field and a type parameter belong to the package that writes
  them.
- `faces.rs` tests what no record shows of interface types: when a
  check is done, the store notes nothing more of the type sets that
  are computed.
- `selects.rs` tests what no record shows of selectors: a method
  value is the method's function type without its receiver, and a
  method expression has a parameter of its own for the receiver, of
  the package and at the place of the receiver.
- `switches.rs` tests what no record shows of type switches: the
  variable that a clause declares belongs to the package.
- `imports.rs` tests what no record shows of imports: a check
  without an importer, also of package `unsafe`, which an importer
  gives from the universe, a package that the importer gives before it is
  checked to its end, how often an importer is asked, where a second
  package stands in the row of positions, the package name of each
  import spec, an importer that checks the package when it is
  asked, and a package that is handed a name, which leaves out the
  files of another.
- `words.rs` tests what no record shows: the texts of `Unchecked`, the
  reason for a package outside the slice, that a package inside it is
  not declined, Go's number and name of each `Mode`, and that many shallow constants are not counted as depth.

A record is `check`, `v=` and the Go version, and one word per file
(the source with `%xx` for every byte that is not a visible ASCII
character). A word that starts with a colon is the import path of a
package whose files are the words after it: the packages before it
can import it, the packages are checked from the last to the first,
and the answer is the one for the first. A place in the file `b` of
the second package is written `1b` and the offset. Each package must
be answered: the word for the first that is not is the word of the
record. The answer is one word or nine parts. The words are
`unbuilt` for a package outside the slice, `endless` for one on which
Go may never end (`names_ring` here says the same without checking),
`overflow` for one on which Go's stack overflows, which is what
`render.rs` writes for a package declined for its depth,
and `panic` where Go panicked, which is what `render.rs` writes for
an answer that is `stuck`. A package that Go did not answer within
five seconds is recorded as `silent` with `panic` as a second answer:
the recorder waits no longer, and the checker is `stuck` on it too.
Go's panic on a package that has what the
checker declines when it reaches it (a call of something named like
a built-in function or of what may be a value of a function type, a
tag that is no UTF-8) is recorded with `unbuilt` as a second answer,
because nobody knows whether Go would have reached that place. The
nine parts have ` | ` between them: the errors (position, reach, code,
soft or not, message), each expression that has a record (reach,
mode, type, value), the identifiers that declare, the identifiers
that use, the scopes with their objects, each followed by the scopes
inside it (where it is, whether it is the scope of a function, its
names, each with the place from which it is seen) and then the order of the values of the variables (`init`,
the variables, the place and the text of the value), and last the
fields that declare a variable without a name and the function types
with their scopes, then the type set of every interface
type that is written with an element (where it is written, its
methods in order with their places, its terms or `all`, and whether
it is comparable), then what every selector expression
selects (its reach, Go's text of the selection, the object, the way
to it and whether a pointer was followed), and at the end the
instances of generic types (where the name of the generic type
stands, the type arguments, the instance, and the type under it or
`panics` where Go panics for it). A variable is written with the number of its kind
(`kind=4` is a parameter, 5 a result, 6 a field) and `embedded`. A
part over 64 bytes is its hash and its length, so a difference is
found with `one_package_in_full`.
