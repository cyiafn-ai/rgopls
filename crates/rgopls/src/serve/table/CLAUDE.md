# crates/rgopls/src/serve/table

What gopls v0.24.0 is, as tables.

- `mod.rs` defines `Method` and `Module`, finds a method by name, and
  finds the type in `lsptypes` that the parameters of a method decode
  into.
- `methods.rs` lists the 76 methods that gopls's `serverDispatch` knows,
  each with the function that handles it, the Go type its parameters
  decode into, and whether gopls has it.
- `modules.rs` holds the Go release and the modules that
  `gopls version -json` reports for a build of v0.24.0.

`methods.rs` and `modules.rs` are written by
`tools/gofixtures/record.sh table` of this crate and never by hand.
