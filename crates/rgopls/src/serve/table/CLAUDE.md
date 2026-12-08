# crates/rgopls/src/serve/table

The methods of gopls v0.24.0, as a table.

- `mod.rs` defines `Method`, finds a method by name, and finds the
  type in `lsptypes` that the parameters of a method decode into.
- `methods.rs` lists the 76 methods that gopls's `serverDispatch` knows,
  each with the function that handles it, the Go type its parameters
  decode into, and whether gopls has it.

`methods.rs` is written by `tools/gofixtures/record.sh table` of this
crate and never by hand.
