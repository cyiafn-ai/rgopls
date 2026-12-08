# crates/recorded/src

- `lib.rs` is the whole crate: `compare` checks records held in memory,
  which is how a test reads the seed answers committed beside it, and
  `compare_file` checks the file an environment variable names, which is
  how a test reads the 100,000 answers a Go program writes outside the
  gate. `scratch` makes an empty directory for a test that writes files.

Both return the number of records, or a report of the first few that
differ, and leave the assertion to the test. A record that cannot be
unquoted counts as different, so a damaged file fails instead of passing
with fewer records.
