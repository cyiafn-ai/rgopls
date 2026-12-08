# crates/recorded

Test support for the crates that are proven against Go. A Go program under
a crate's `tools/gofixtures` writes one record per line: an input and Go's
answer for it, each quoted by `strconv.Quote`, with a tab between them.
This crate reads such records and compares each answer with the one the
Rust code gives, so that every crate reports a difference the same way.
It also makes the scratch directory of a test that writes files, the
program of a test that runs one, the writer of a test that reads what
a connection sends, and the time limit of a test whose work may not
end.

- `Cargo.toml` inherits everything from the workspace. `gosyntax` unquotes
  the records. Other crates take this one as a dev-dependency.
- `src/` holds the code.

`crates/gomodfile` compared records of this form before this crate existed
and still carries its own copy of the loop among its tests. Move it
here when its tests are next changed. The fixture files of the other
crates have other forms (hexadecimal fields, several answers per line).
