# crates/stopwatch

The timing that every benchmark of the workspace shares, so that each one
measures the same way and prints the same line. A benchmark is an example
of the crate it measures, with a Go program beside it for the Go original,
and the two outputs are joined line by line.

- `Cargo.toml` inherits everything from the workspace and has no
  dependencies. Other crates take this one as a dev-dependency.
- `src/` holds the code.
- `tools/gostopwatch/` is the same thing as a Go package, `stopwatch.go`
  in its own module. A Go benchmark program imports it as
  `rgopls.local/stopwatch` with a `replace` directive that points there.

Change the two together: the sample time, the number of samples, the way a
sample is sized, the line format and the text of `go_file` must stay the
same in Rust and Go, or the numbers stop being comparable.

## Reading the numbers

The machine these run on is shared. Two runs of one case can differ by
half, and a whole run can be slow. Run each program at least three times
and compare the lowest medians. The work column of the two programs must
agree, or they did not do the same thing.
