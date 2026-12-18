---
name: golist go.mod files of dependencies (lax reading)
description: Read before changing summarise, depmod.txt, the recorder's parses, or the main go.mod version fixer
---

Thread "Build package loading", 2026-12-10. PR 106 `feat(golist): read the go.mod file of a dependency as the go command does`. Decisions are mine, not confirmed by the owner. Go facts are in `crates/golist/CLAUDE.md`, "The go.mod file of a dependency".

Go 1.27 facts (`rawGoModSummary`, `goModSummary` in `cmd/go/internal/modload/modfile.go`; held by `depmod.txt`):
- A module cache `.mod` file and a replacement directory's go.mod are read with `modfile.ParseLax(name, data, nil)`: only module, go, require, retract, ignore count. `go 1.16-beta` is 1.16 (and printed so as GoVersion), `go 1.99.0-x` is newer Go (stops). A go line in a block gives no version.
- What lax refuses too is a package error for a pruned main (`example.com/x@v1.0.0: parsing go.mod: go.mod:5: usage: require module/path v1.2.3`), and a stop under a go line older than 1.17. Not rendered: `NeedsGo::DependencyGoMod` / `Replacement` stay. Same for a cache file without a module line or with another module's.

Code: one call, `File::parse_lax` in `summarise` (`crates/golist/src/summary.rs`), used by `in_cache`, `in_directory` and `replace.rs` `lines`.

Recorder: `parses` in `replace.go` asks go itself: `go mod edit -json` ok means ok, else a scratch module requires a copy of the file through a replace line and `go list -m all` says `: parsing dep/go.mod: ` or not. `laxLines`, `laxGoLines`, `withLaxLine` in `mutatemod.go` (one dependency edit in four, one new replacement file in four). `wholeGoLine` no longer matches `go (`. New seed file `depmod.txt` (41 seeds, generator was `/tmp/depgen/gen.py`, may be gone), `-base depmod`.

Proof: 788 seeds, 109,996 edited records (seeds 1221 `-base depmod` 30,000; 1222 all 39,996; 1223 `-base replace`; 1224 `-base work`), 109,995 equal. 2 breaks caught by seeds (27 of 41, 1 of 41). Survey 31 of 38 (no gain: no real dependency needs it), marker loads 472 of 473, instruction counts within 0.05%.

Done in PR 107 (thread "Finish native go list edge cases", 2026-12-10): gomodfile `parse_main`/`parse_main_lax` run Go's fixer on every require/exclude/replace version (`word::Form::{Written, Full, Fixed}`, `Rules::fixer`, `replace::fix_version`): malformed path words, the right side of replace held to its major (`replace ../d: version "v2.0.0" invalid: should be v0 or v1`), gopkgin cut becomes the stored version. Recorder: 6 seeds at end of `lines.txt`, fixer lines in `wrongLines`, `replaced()` skips replace reasons when go.mod does not parse. 794 seeds, 79,996 edited (1301, 1302 `-base lines`, 1303) equal. The recorder takes `-work <dir>`: a scratch copy in /tmp with its own `-work` can run beside a real recording.

Lessons:
- A recording of 10,000 takes 3 minutes on a quiet machine: record small first.
- `git checkout <file>` to undo a break also undoes uncommitted edits of that file. Use a copy.
- The cloud environment can restart mid-recording: background commands die, files in /tmp stay.
