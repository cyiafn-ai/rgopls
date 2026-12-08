# crates/marker/src

- `lib.rs` declares the modules and exports their items.
- `archive.rs` is `Test`: an archive with each file's `Kind`, the skip
  reason, flags, settings, environment and notes. `Test::load` is
  upstream's `loadMarkerTest`.
- `flags.rs` is `Flags`: the words of the `flags` file read as Go's `flag`
  package reads a command line.
- `fault.rs` is `LoadError`.
- `suite.rs` is `names`, which lists the tests of a directory.
- `tests.rs` compares with the answers of upstream's loader.
- `testdata/` holds those answers: `vendored.tsv` for the 408 vendored
  tests, `cases.tsv` for 75 small archives, 31 of which upstream refuses.

## What the code alone does not show

- A test file is classified once, by name, into `Test::kinds`. Everything
  else is a view of the archive through that list, so no file is copied.
- `Flags` keeps the flags as written and answers by scanning them. A test
  has a handful, and three kinds of flag with thirteen names would
  otherwise be thirteen fields.
- A flag that takes a value takes the next word whatever it is: `-min_go
  -cgo` sets `min_go` to `-cgo`, as in Go.
- The settings keep a key that is written twice. `json::Object::get` gives
  the later value, which is what Go's map holds.
- An empty `skip` file does not skip the test, as upstream.
