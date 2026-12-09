# crates/rgopls/src/settings

The settings an editor sends, as the `initializationOptions` of
`initialize` and as its answer to `workspace/configuration`: gopls's
`settings.Options` as far as a setting writes it, and `Options.Set`
with `setOne` and the readers under it, all of
`internal/settings/settings.go`, and the defaults of `default.go`.
The server reads them on `initialize`, and acts on `pullDiagnostics`
and `semanticTokens` alone so far.

- `mod.rs` is `Settings`, what the settings say, with a reader for
  each kind of value, and `Settings::set`, which reads a JSON value into
  it and returns the message gopls shows when it refuses a setting.
- `fields.rs` names what is kept: `Flag`, `Choice`, `Number`, `Text`,
  `List` and `Switches` each name the values of one type, and hold what
  they are before anything is set. `Links` is `linksInHover`.
- `table.rs` is every name gopls takes a setting by, 81 of them, and
  the `Kind` of each: how its value is read and where it is kept. Old
  names that gopls refuses as deprecated are in it too.
- `read.rs` reads a value of each simple kind and words the refusal as
  gopls does, with Go's name for the type that was sent instead.
- `special.rs` reads the kinds with rules of their own: `env`,
  `directoryFilters`, `templateExtensions`, `linksInHover`,
  `annotations`, `codelenses` and `staticcheck`.
- `tests/` compares all of it with gopls.

What gopls does, and this copies:

- A value is read strictly: `1` is no bool and `"true"` is none. A
  number is a `float64` to gopls, so a size must be whole and below
  2^63, and `9223372036854775807` is refused because it reads as 2^63.
- The words of a choice are taken in any case, as `strings.EqualFold`
  compares, and kept in gopls's spelling.
- Of a name with dots only what follows the last dot counts. Two names
  that end alike are both read, and the pair is refused as a duplicate.
- A refused setting changes nothing, with these exceptions: `env` keeps
  the variables before the wrong one, `staticcheck` is noted as given
  even when its value is no bool, and `importsSource`,
  `noSemanticString`, `noSemanticNumber` and `codelens` are read and
  then refused as deprecated.
- `codelenses` and `env` add to what is set. Every other setting takes
  the place of what was set, `annotations` too: one annotation in it
  drops the other three.
- The refusals are sorted as text and joined into one message. gopls
  means to show it as a warning when every refusal is a deprecation,
  and shows an error every time: it tests the error with `errors.Is`
  against a new `*SoftError`, and no two pointers are equal. So there
  is no kind of message here, and the caller shows an error.

Decisions:

- gopls walks Go maps, in an order Go picks anew each time. Which of
  two wrong members of an object is reported, and which of two
  spellings of one name is set last, differs from run to run there.
  Here the order is that of the text, by where a name comes first, with
  the value written last for it: `read::members`. It is the order of a
  Go map of up to eight entries in one walk out of eight.
- The values are kept in arrays by kind, and a field is named by a
  constant such as `Flag::GOFUMPT`. A struct with a `bool` for each of
  the 26 flags is what the gate refuses, and a table that says where a
  value goes needs places it can name. The constants are the only
  values of their types, so every place exists.
- gopls's counters for telemetry, which `Set` also returns, are not
  kept: nothing here counts.
- gopls finds that the settings of a folder changed by
  `reflect.DeepEqual` of its options, which tells a map that is nil
  from one that is empty. `Settings` keeps which maps are there
  (`made`), so that `==` says what gopls says. A setting makes its
  map, also with nothing in it. A list with nothing in it is always
  nil in gopls. gopls's `Options.Clone` encodes the options and
  decodes them, and a map with nothing in it comes out nil:
  `Settings::inherited`. gopls clones the options of the session
  before it reads an answer for a folder into them.
