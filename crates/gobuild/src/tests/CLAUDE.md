# crates/gobuild/src/tests

Comparisons with what Go answered. The crate's `CLAUDE.md` says how the
answers are recorded.

- `mod.rs` compares `Context::match_file` with the records of
  `tools/gofixtures`, and tests what the records cannot: that a file is
  opened only when its name does not decide, that only a Go file is
  parsed, release tags, and the kind of a file name.
- `import.rs` compares `Package::import` and `DirImports::scan` with the
  records of `tools/importfixtures`. It writes both answers down as the
  recorder does, and for a record of a directory on disk it reads that
  directory. Three tests are not from a record: a file that cannot be
  opened, which the recorder cannot make, and the two readers of Go
  files named on a command line, `Package::import_named` and
  `Raw::read`, which the records of `golist` compare with Go.
- `testdata/` holds Go's answers for the seeds of the two recorders,
  `match.tsv` and `import.tsv`. Never edit them: record them again.
