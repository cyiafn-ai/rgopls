# crates/stopwatch/src

- `lib.rs` is the timing: `time` measures an operation and returns a
  `Timing`, and `report` prints it as one line under a name.
- `memory.rs` is for a case that is a number of bytes: `memory` reads one
  number of the memory of the process from Linux, and `weigh` prints the
  line of such a case, with the bytes in all three columns of a time.
- `process.rs` is what the benchmark of a crate does around its cases:
  `grow` prints how much the peak of the memory rises while an operation
  runs, and `files` walks the files named on the command line.
- `sample.rs` is input that benchmarks of more than one crate share:
  `go_file`, the text of a Go file with a given number of functions.

An operation returns the work it did, such as matches found or bytes
printed, and the line ends with it. The result also goes through
`black_box`, so the compiler cannot drop the operation.

A sample runs the operation a power of two times, doubled until twice as
many would take longer than `SAMPLE`. Sizing a sample from one run does
not work for an operation of a few nanoseconds, because reading the clock
takes longer than the operation. Seven samples give the median, the lowest
and the highest time of one operation.
