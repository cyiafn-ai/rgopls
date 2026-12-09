# crates/lsptypes/src

- `lib.rs` declares the modules and re-exports the public names.
- `schema.rs` is how the table is read: `TypeId`, the place of a type in
  it, `Type`, `Shape` and `Field`. `TypeId::named` finds a type that
  parameters are decoded into by its Go name.
- `table/` is the table: every type and field of gopls's, generated.
- `decode.rs` is `decode` and the `Decoder`: Go's `json.Unmarshal` for
  the shapes that `encoding/json` reads by itself.
- `special.rs` is the rest of the decoder: `any`, document URIs, times,
  and the three kinds of type for which gopls has a decoding method:
  the unions, `DocumentChange` and `InsertReplaceEdit`.
- `time.rs` is Go's `time.Time.UnmarshalJSON` as far as it can fail:
  whether a string is a time of RFC 3339 to Go, and the error of
  `time.Parse` when it is not.
- `stream.rs` is `Stream`: the values that stand one after the other in
  a text, read as Go's `json.Decoder` reads them.
- `tree.rs` is what a decode gives: `Tree`, the values in three flat
  vectors, and `Value`, the reader of one value in it.
- `fault.rs` is `Failure`, what a caller is told, and `Fault`, the
  error on its way out of the decoder, with the wording of Go's
  `UnmarshalTypeError`.
- `gofmt.rs` is Go's `%v`, `%q` and `%s` for a value decoded into an
  `any`. gopls's errors show such values, here, in `crates/jsonrpc` and
  in the settings of `crates/rgopls`.
- `tests/` holds the tests.

## What Go's decoding does, and this copies

The rules are those of Go 1.27's `encoding/json`, whose engine is the
one of `encoding/json/v2` with the flags of version 1.

- A member is read into the field with its name, and else into the first
  field whose name is equal under `strings.EqualFold`. A member no field
  takes is skipped.
- `null` leaves a `bool`, a number, a string, a URI and a struct as they
  were, and makes a pointer, a slice, a map, an `any` and a union nil.
- A member that comes twice is decoded twice into the same place. So the
  fields of a struct add up, also behind a pointer. An array is read
  into the elements the slice had, up to its old capacity, and those
  keep what the array does not set: `[{"a":1}]` and then `[{"b":2}]`
  gives one element with both. `[]` and `null` let go of the old
  elements. A key of a map gets a new value. An `any` is replaced.
- The first value that does not fit, in the order of the text, is the
  error. Go reads on to the end all the same, so what comes later is
  still decoded, and can still make gopls panic. An error of a decoding
  method counts like one of a wrong kind.
- The error names the way to the value: the type that was decoded into
  when it has a name, then the members and indices as the text spells
  them, with `~` and `/` escaped as in a JSON pointer. It says
  `Go struct field` unless the last step is all digits, which Go takes
  for an index, and `Go value` when there is no way to name.
- An `int32` takes an integer in its range and `-0`. A `uint32` takes
  no minus sign at all. Neither takes a fraction or an exponent, and a
  number that is refused is shown. A `float64` refuses a number beyond
  its range and reads one below it as 0.
- A string in a `time.Time` is a time when `time.Parse` with the
  layout of RFC 3339 takes it. Go asks a strict reader of RFC 3339
  first, which is not here: `time.Parse` takes all that it takes, and
  a comma before the fraction, an hour of one digit and an offset of
  up to 24 hours and 60 minutes besides. Go reads the string with its
  escapes resolved, and a byte that is no UTF-8 as U+FFFD. The error of
  `time.Parse` is the error of the decode, in the quotes of the `time`
  package: `\x` and two digits for every byte that is no printable
  ASCII. The text of a time is kept, the instant is not worked out.
- A stream is read as `for dec.More() { dec.Decode(&v) }` reads it:
  it ends at the end of the text and before a `]` or `}` where a value
  should start, without an error. What is wrong with the syntax of a
  value counts before what does not fit the type, and a text that ends
  inside a value is `unexpected EOF`. `Stream::value` is `Decode`
  alone, which `go env -json` is read with: at the end of the text it
  is the error `EOF`, and a `]` or `}` is no value to it.
  `Stream::more` is `More`, and `Stream::pos` says how far the text is
  read, so a reader can keep where the text of a value stands.
- `Value::nth` is a field of a struct by its number. A reader that
  knows the Go struct, as the load of `crates/rgopls` knows
  `jsonPackage`, compares no names with it.
- A string in a `DocumentURI` goes through `ParseDocumentURI`, also as
  the key of a map, where an entry with a refused key is left out.
- A union tries its alternatives in the order of gopls's source, each as
  a `json.Unmarshal` of its own, and holds the first that decodes with
  no error. So `{}` is always the first struct among them.
- `DocumentChange` reads the value into a map first, and words the error
  of that with no type name. An object with the member `textDocument`,
  spelled exactly so, is an edit. Else the last `kind` decides, and its
  value is shown with `%q` when it is none of the three.
- `InsertReplaceEdit` reads `insert` and `replace` into pointers and
  dereferences both unless both are nil. With exactly one of them gopls
  dies of a nil pointer: that is `Failure::Panic`.

## Invariants

- A `Tree` borrows from the text it was decoded from. A string that has
  no escape, a URI that gopls would write the same way, and the text of
  an `any` or a `json.RawMessage` are slices of it.
- A place is an index into `Tree::slots`. The whole value is place 0. A
  struct is a run of places, one for each field, made when the first
  member is read into it. A pointer has no place of its own: it shares
  the place of what it points to, and `Slot::Zero` there is nil.
- `Slot::List` keeps its capacity: the elements beyond its length are
  those Go would find again when the same slice is read once more.
- A union rewinds the tree when an alternative fails, so a failed
  attempt leaves nothing behind.
- `Decoder::fault` holds the first value that did not fit in the
  `json.Unmarshal` under way. A decoding method starts one of its own
  with `Decoder::apart`. An `Err` out of the decoder ends everything at
  once: that is only a panic.
- A value of a type that reads nothing from its shape (`Value::bool` of
  a string) is the zero value of what was asked. A reader never fails.
