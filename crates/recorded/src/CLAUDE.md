# crates/recorded/src

- `limit.rs` is `within`, which runs the work of a test on a thread and
  gives up after a limit, so that work that never ends fails the test
  instead of holding the gate. `compare_within` is `compare` under such
  a limit: use it where a wrong answer can be a loop that does not end.
- `partial.rs` is `compare_partial`, `compare` for code that declines
  some inputs: an answer of `None` is counted, not compared, and the
  test asserts how many there may be. `compare_file_partial` does it
  for the file an environment variable names and asks for
  `Partial::enough` records and answers.
- `words.rs` is `unescape`, the bytes of a word of a recorded program,
  for the recorders whose inputs are programs.
- `program.rs` is `program`, which writes a shell script that a test
  then runs, such as a stand-in for the `go` command. A shell writes
  the file, so that no thread of the test holds it open while another
  starts a process: that is the "text file busy" failure. What is at
  the path goes first, so a link there is replaced, never written
  through: a test that links to a program of the system once lost
  that program to a later test with the same directory.
- `scratch.rs` is `scratch`, which makes an empty directory for a
  test that writes files, one that was not there before.
- `wire.rs` is `Wire`, a writer whose writes a test reads from a
  channel, for a test that is the other end of a connection.
- `lib.rs` is the rest of the crate: `compare` checks records held in memory,
  which is how a test reads the seed answers committed beside it,
  `compare_on` does the same on several threads, for answers that take
  seconds when they are wrong, `compare_on_by` with a judge of each
  answer in place of equality, for code that answers some requests
  of a record otherwise, and
  `compare_file` checks the file an environment variable names, which is
  how a test reads the 100,000 answers a Go program writes outside the
  gate. `compare_among` is for what Go does not answer the same every
  time, such as what depends on the order it walks a map in: the record
  holds every answer Go was seen to give, with a line `or` between two,
  and any of them is right. `compare_file_among` reads a file of such
  records. `file` reads the file an environment
  variable names, for a test that compares it so, and `shorten`
  turns a long answer into its hash and its length, as a recorder does
  that keeps its file small.

With `RECORDED_SHORTEST=<file>` in the environment, `compare_file` also
adds the shortest record that differs to that file. It is for breaking
code on purpose: where the seeds let a break pass and the large file
catches it, the kept record is the seed to add.

All return the number of records, or a report of the first few that
differ, and leave the assertion to the test. A record that cannot be
unquoted counts as different, so a damaged file fails instead of passing
with fewer records.
