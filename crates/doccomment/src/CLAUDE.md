# crates/doccomment/src

- `lib.rs` is `Doc`, the parsed comment, with `comment`, which prints it,
  and the blocks and pieces it is made of.
- `parse.rs` is `parse`: the first pass, which makes the blocks, and the
  call of the second.
- `lines.rs` says what a line is: `unindent`, `is_heading`,
  `is_old_heading`, `list_marker`, `link_def`.
- `spans.rs` is `spans`, which cuts the lines into paragraphs, headings,
  code blocks and lists.
- `text.rs` is `Linker`, the second pass: the text of a paragraph cut
  into plain text and links, with ` `` ` and `''` turned into quotes.
- `url.rs` finds URLs, Go identifiers and import paths in text. Its test
  pins where a URL ends with Go's answers, because the seeds cannot: see
  below.
- `stdpkgs.rs` is the list of standard library packages that a doc link
  may name without a path.
- `print.rs` writes a `Doc` in the standard form or as Markdown: the
  blocks are the same in both, the text of a paragraph and of a heading is
  not.
- `markdown.rs` is that text as Markdown: the escapes, the links and the
  URL of a doc link as gopls makes it.
- `synopsis.rs` is `synopsis`, Go's `doc.Synopsis`: the first sentence,
  nothing for a notice, and the first paragraph on one line as Go's text
  printer writes it without a width. It is the only part of that printer
  here.
- `tests.rs` compares with Go's answers.
- `seeds.tsv` is Go's answers for the seeds, recorded by `tools/gofixtures`
  in the crate's directory, `markdown.tsv` Go's Markdown and `synopsis.tsv` Go's
  first sentence for the same texts.

## Differences from go/doc/comment

- A `Doc` holds what the two printers read and no more. A piece of a
  paragraph is plain text, a URL in it, the text of a link with the index
  of its definition, or the text of a doc link. Go also keeps the package,
  receiver and name of a doc link: `text::doc_link_parts` reads them from
  the text again, which holds nothing that the parser changes, because a
  doc link has no quotes.
- The Markdown printer is not Go's zero `Printer` but the one gopls sets
  up: no id after a heading, and its own URL for a doc link.
- The parser is Go's zero `Parser`: no `Words`, so no italics, and no
  `LookupPackage` or `LookupSym`, so a doc link needs a package, which is
  a path with a slash or one of `stdpkgs.rs`. gofmt and gopls both use the
  zero value.
- A `Doc` is six vectors, and everything in it is a range of one of them.
  Go allocates each block, each piece and each string.
- Text is bytes, because a Go string need not be UTF-8.
- Go's `parseText` skips the backticks after a run of three by an index
  into the wrong string, so it skips them only if the run starts at the
  beginning of the text. `convert` in `text.rs` does the same, on purpose.
- Go's `parseSpans` reads a line a second time when it turns out to start
  a list or code that was not indented, and it counts its rounds to panic
  on too many. `spans` adds a span in every round, so it needs no guard.
  Go also treats every line before `forceIndent` as indented. Only list
  items need that here (`bare_list_end`): the other lines get to the
  indented kind without it.
- Checks of Go that no text can reach are not here. The deliberate
  breaks found them, and 1,459,076 recorded texts came out the same
  without each: cutting blank lines from the end before the shared
  indentation is taken, a period at the end of an old heading (it must
  end in a letter or digit), white space alone after a list marker (the
  line is trimmed first), a link definition without a target (it has no
  scheme either), the length of a text before a scheme is looked for,
  and whether the first byte of a host is a host byte (an empty host has
  no end).

## What the printed comment cannot show

`Doc::comment` writes a URL as it is in the text, so a URL that ends a
byte early or late prints the same unless a quote is next to its end.
`url.rs` therefore has its own test with the lengths that Go's parser
gave for 28 texts. Four more one-line changes make no difference to any
text: taking `>= 1` for `== 1` paragraphs of a list item, the text for
the empty package of a name without a dot in `before_name`, searching
the colon of a scheme from the right, and reading the first line as the
line before itself in `is_old_heading`.

## Invariants

- `spans` gets lines from `unindent`: no line is white space alone, and
  the first and last are not empty.
- The first pass keeps the text of each paragraph in `raw` and cuts it
  only when all link definitions are known, because a definition at the
  end of a comment makes a link of `[text]` at its start.
- The paragraphs of a list item, and the items of a list, are next to
  each other in their vectors, so a range names them.
