---
name: golist retract, tool and ignore lines
description: Read before changing ignore.rs, gomodfile parse_main, the tool check in tidy.rs, or lines.txt
---

Thread "Build package loading", 2026-12-09. PR 101 `feat(golist): take the retract, tool and ignore lines of go.mod as the go command does`. Chosen by the survey of real modules (golist-survey.md). Decisions are mine, not confirmed by the owner. Go facts are in `crates/golist/CLAUDE.md`, "Retract, tool and ignore lines".

Go 1.27 facts (source `cmd/go/internal/modload`, `search`, each held by a seed of `lines.txt`):
- `retract` changes no listing, but the go command reads a main go.mod with its version fixer, so Go's `fixRetract` holds each version to the module path: no module line is `no module directive found, so retract cannot be used`, a wrong major is `retract <path>: version "v2.0.0" invalid: should be v0 or v1, not v2`, errors come after the others, position is the line start. A version not written in full (`v1.2`, `latest`, `+meta`) is asked of a server: `NeedsGo::Directive("retract")`. For a gopkg.in module the fixer looks at what follows the first `-gopkgin-` and asks no server if that is full.
- `tool` must pass `module.CheckImportPath`, else go stops (`malformed tool path`), after the module path check, before vendor. A loaded tool package is in `all`: for a pruned main (go >= 1.17) the modules of its imports must be roots. No such check for an old main or a workspace.
- `ignore`: `./x` is anchored at the module root, `x` matches any directory of that name, texts compared between slashes. `ignore .` hides the root only, `./` and `""` everything. Only pattern walks (`...`): a named directory and an imported package are still found. The module whose lines count is the last in go.work `use` order whose directory holds the start of the pattern, not the nearest. Lines of a module-cache module do not count.

Code: `gomodfile::File::parse_main`, `asks_about_retract` (`replace.rs`: `looked_at`, `is_full`, `refused`, `fix_retracts`); golist `ignore.rs` (`Ignores::hides`), `gomod::{tools, ignores, unhandled}`, `Module::{tools, ignores}`, `Walk::home` in `roots.rs`, `in_all` in `tidy.rs`. Tools: `tools/survey.sh`, `survey.txt`; `module.sh` prints why a module is left to go.

Proof: 692 seeds (47 in `lines.txt`), 119,995 edited records in four recordings (seeds 1011, 1021 `-base lines`; 1012 all; 1013 `-base work`), 63 breaks, 61 caught, 2 equivalent (member `tools` in a workspace, `home` for a walk outside the mains), marker loads 472 of 473, survey 30 of 38 equal, older cases within 0.08% of main in instructions, lazygit 497 packages 112.3 ms against 205.6 ms warm go list, 12.1 against 53.9 MB.

Lessons:
- A seed with `declined=` is not run through Go: the recorder writes the reason. Use it only where golist alone declines and no recorder rule finds the reason. Eight seeds where Go itself stops had it by mistake.
- The first recording found the retract rule (13 of 10,000). The break rounds found the gopkg.in rule: I had guessed "decline", Go lists. Check by hand what Go does before settling on a decline.
- A break that leaves a variable or import unused does not compile here (unused is an error): write breaks as `.take(0)`, `if true { low } else { high }`.
- The break directories `/tmp/breaks/repo0..2` are plain copies with their own `target`: no rsync on this machine, copy `crates` with `cp -r` (fresh mtimes, so cargo rebuilds).
- A background shell that ends kills its `&` children: end the command with `wait`.
- Known inexact reason, not fixed: a `require` of a path where `SplitPathVersion` fails gets gomodfile's text, the go command's fixer says `malformed module path`. Both are declines.

Next (order mine): `exclude` lines (4 of the 8 survey modules left), `replace` with a version (syncthing), the `toolchain` line with GOTOOLCHAIN=local (cli: gopls sets local, so NewerGo for a toolchain line alone may be too careful), vendor, go.work replace, `...` without modules, GOPATH packages, a cache of scanned directories.
