# crates/protocol/src

- `lib.rs` declares the modules and exports their items.
- `place.rs` is `Position`, `Range` and `Location`. Their derived order is
  gopls's `ComparePosition` and `CompareRange`.
- `mapper.rs` is `Mapper`, gopls's `protocol.Mapper`: byte offset to
  position and back, and `MapError` with gopls's messages.
- `uri.rs` is `uri_from_path` and `path_of`, with the path escaping of Go's
  `net/url` and the cleaning of `filepath.Clean`.
- `edit.rs` is `apply`, Go's `diff.Apply`, and `apply_text_edits`, gopls's
  `protocol.ApplyEdits`.
- `tests.rs` runs recorded answers of gopls's, and the whole output of the
  Go program when asked.

## What the code alone does not show

- A column counts UTF-16 code units. A byte that is not UTF-8 counts as
  one unit going from offset to position, and is an error going back.
- An offset between the `\r` and the `\n` of a line end is reported as the
  position before the `\r`. gopls does this so that a position never points
  into a line end.
- The line after the last line exists at character 0 only: it is the end
  of the file. gopls accepts it because editors send it.
- `path_of` borrows the path from the URI when the URI has no escape and
  no drive letter, which is the usual case, so the server reads the path
  of each request without allocating.
- A `Mapper` borrows the file and owns one `u32` per line. Converting
  allocates nothing, which matters because the server converts every
  position it sends.
