# crates/protocol/src

- `lib.rs` declares the modules and exports their items.
- `place.rs` is `Position`, `Range` and `Location`. Their derived order is
  gopls's `ComparePosition` and `CompareRange`.
- `mapper.rs` is `Mapper`, gopls's `protocol.Mapper`: byte offset to
  position and back, and `MapError` with gopls's messages.
- `uri.rs` is `uri_from_path`, `path_of` and `parse_document_uri`, with
  the path escaping of Go's `net/url`, and what gopls asks of a URI:
  `cleaned`, `dir_path`, and `base` for the name of a folder. Paths are
  cleaned by the `gopath` crate.
- `edit.rs` is `apply`, Go's `diff.Apply`, and `apply_text_edits`, gopls's
  `protocol.ApplyEdits`.
- `tests.rs` runs recorded answers of gopls's, and the whole output of the
  Go program when asked.
- `cases.tsv` holds those recorded answers, one line of the Go program's
  output each.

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
- `parse_document_uri` reads the URI of every document an editor names.
  It borrows the string when gopls would write it the same way, which is
  the usual case. gopls unescapes the path and escapes it again, so
  `%41` becomes `A` and `file://x` becomes `file:///x`. It takes the byte
  after the first slash for a drive letter when a colon follows and the
  byte is a letter as a character of its own, so the byte `E9` counts,
  and it writes that character in upper case.
- `cleaned` is the key gopls remembers a file under. It and `dir_path`
  give a URI without a path the working directory, as gopls does.
- A `Mapper` borrows the file and owns one `u32` per line. Converting
  allocates nothing, which matters because the server converts every
  position it sends.
