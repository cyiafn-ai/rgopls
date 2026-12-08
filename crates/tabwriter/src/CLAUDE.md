# crates/tabwriter/src

- `lib.rs` is `Writer`, `Layout`, `Sink` and `ESCAPE`, and the half of the
  writer that reads text: where a cell ends, what an escape hides, how wide
  a cell is.
- `flags.rs` is `Flags`, with the values of Go's constants.
- `format.rs` is the half that writes: how wide each column is, and the
  padding of each cell.
- `tests.rs` compares with Go's answers.
- `seeds.tsv` is Go's output for the cases of its own test and for 400
  random texts, recorded by `tools/gofixtures` in the crate's directory.

## Differences from text/tabwriter

- The output is a `Sink`, which cannot fail, where Go has an `io.Writer`.
  Go turns a failed write into a panic and back into an error. A caller
  here that writes to a file collects the output in a `Vec` first.
- The layout is a `Layout` value where Go's `NewWriter` takes five
  arguments. Widths are unsigned, so Go's panic for a negative one has no
  counterpart.
- Go's `format` calls itself once for each column of a line. A line can
  have any number of cells, so here the calls are `Block` values on a
  stack in the writer, and a line of 200,000 cells is formatted without
  deep recursion.
- The cells of all lines are in one vector, with the index where each line
  starts, where Go has a slice of cells for each line.
- Two things Go does at a flush are left out because nothing can observe
  them. Go ends an open escape before it closes the last cell, which only
  changes that cell's width, and the last cell of a line is in no column.
  Go writes the text of the open cell after the last line, and at that
  point the open cell is always empty.
