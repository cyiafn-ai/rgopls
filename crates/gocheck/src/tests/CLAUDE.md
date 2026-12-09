# crates/gocheck/src/tests

- `mod.rs` names the test modules.
- `recorded.rs` compares the checker with Go's recorded answers:
  `the_recorded_packages_agree` on the file of the gate,
  `a_recorded_file_agrees` on the file that `GOCHECK_FIXTURES` names,
  and `one_package_in_full`, which writes the unshortened answer for
  the package of `GOCHECK_ONE` and `GOCHECK_VERSION` to the file of
  `GOCHECK_OUT`, to be put beside Go's `-run` answer.
- `render.rs` writes the answer of the checker as the recorder writes
  Go's: `answer` gives the five parts of a record.
- `recorded.tsv` is what the recorder wrote with `-gate`: Go's answers
  for 1,678 packages.
- `deep.rs` tests nesting past one stack: parentheses, chains of
  operators, constants that refer to the next one, pointer types, and
  the deepest chain that is checked beside the first that is not.
  `outcome` there checks one file and answers the errors and the value
  of the constant `a`.
- `order.rs` reads the order of the values of the variables as a
  caller does: the steps across two files, one step for variables that
  share a value, and no step for a package without values.
- `words.rs` tests what no record shows: the texts of `Unchecked`, the
  reason for a package outside the slice, Go's number and name of each
  `Mode`, and that many shallow constants are not counted as depth.

A record is `check`, `v=` and the Go version, and one word per file
(the source with `%xx` for every byte that is not a visible ASCII
character). The answer is `unbuilt` or five parts with ` | ` between
them: the errors (position, reach, code, soft or not, message), each
expression that has a record (reach, mode, type, value), the
identifiers that declare, the identifiers that use, and the scopes
with their objects, followed by the order of the values of the
variables (`init`, the variables, the place and the text of the
value). A part over 64 bytes is its hash and its length,
so a difference is found with `one_package_in_full`.
