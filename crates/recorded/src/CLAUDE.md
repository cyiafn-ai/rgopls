# crates/recorded/src

- `wire.rs` is `Wire`, a writer whose writes a test reads from a
  channel, for a test that is the other end of a connection.
- `lib.rs` is the rest of the crate: `compare` checks records held in memory,
  which is how a test reads the seed answers committed beside it,
  `compare_on` does the same on several threads, for answers that take
  seconds when they are wrong, and
  `compare_file` checks the file an environment variable names, which is
  how a test reads the 100,000 answers a Go program writes outside the
  gate. `compare_among` is for what Go does not answer the same every
  time, such as what depends on the order it walks a map in: the record
  holds every answer Go was seen to give, with a line `or` between two,
  and any of them is right. `file` reads the file an environment
  variable names, for a test that compares it so. `scratch` makes an
  empty directory for a test that writes files.

With `RECORDED_SHORTEST=<file>` in the environment, `compare_file` also
adds the shortest record that differs to that file. It is for breaking
code on purpose: where the seeds let a break pass and the large file
catches it, the kept record is the seed to add.

All return the number of records, or a report of the first few that
differ, and leave the assertion to the test. A record that cannot be
unquoted counts as different, so a damaged file fails instead of passing
with fewer records.
