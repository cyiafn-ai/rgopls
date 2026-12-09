# crates/rgopls/src/filters

Which files of a folder a view leaves out: the setting
`directoryFilters` and the place of the module cache. gopls's
`PathIncludeFunc` (`internal/cache/filterer.go`) and `View.filterFunc`.

- `mod.rs` is `Filters`, the rules of the setting, and `Folder`, the
  filter of one view.
- `tests.rs` gives the cases of `seeds.tsv` to both and compares. With
  `RGOPLS_FILTERS=FILE` it does the same for the cases
  `record.sh filters` wrote.
- `seeds.tsv` is 49 cases with what gopls says of each. A record is
  the folder, the module cache, the rules and the paths, with record
  separators between the four and unit separators inside, and after a
  tab two letters for each path: `i` or `x` for whether the rules keep
  it, `o` or `k` for whether the view leaves it out.

## What gopls does, and this copies

- A rule is `+` or `-` and a path below the folder. gopls cleans the
  whole rule as a path, sign and all, takes its first character for
  the sign and makes a regular expression of the rest: `^/`, then each
  part of the path, a part `**` as `.*`, and a slash after each part.
  A pattern that starts with `^/.*` loses that, so a rule that starts
  with `**` is about its rest anywhere in a path.
- A rule that is not `+` leaves out. That is every rule without a
  sign, and one that the cleaning took the sign from, such as
  `-a/../b`, which is `b`: no sign, and the path `` after the first
  character, which is every path.
- A path is asked about with a slash at both ends, and the last rule
  that is about it decides. No rule about it keeps it.
- The view adds one rule behind those of the setting when the path of
  the module cache starts with the path of the folder, also where no
  directory ends there: `-` and what follows the folder's path. It asks
  only about files in the folder (`views::in_dir`), with what follows
  the folder's path.

## Decisions

- No regular expression is built. A pattern is every path, one text at
  the start or anywhere, or texts with gaps between, and a gap is Go's
  `.*`, which stays on one line. Texts with gaps are matched by keeping
  the set of places a match can end at, so the time is the length of
  the path times the number of pieces whatever the pattern.

## Differences from gopls

- gopls takes the first byte of a cleaned rule for its sign. A rule
  that starts with a character of more than one byte leaves a broken
  character behind, and gopls dies of it when it compiles the pattern
  (`regexp.MustCompile`). Here the whole first character is the sign,
  which is a rule that leaves out.
