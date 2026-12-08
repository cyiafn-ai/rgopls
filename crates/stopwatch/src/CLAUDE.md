# crates/stopwatch/src

- `lib.rs` is the whole crate: `time` measures an operation and returns a
  `Timing`, and `report` prints it as one line under a name.

An operation returns the work it did, such as matches found or bytes
printed, and the line ends with it. The result also goes through
`black_box`, so the compiler cannot drop the operation.

A sample runs the operation a power of two times, doubled until twice as
many would take longer than `SAMPLE`. Sizing a sample from one run does
not work for an operation of a few nanoseconds, because reading the clock
takes longer than the operation. Seven samples give the median, the lowest
and the highest time of one operation.
