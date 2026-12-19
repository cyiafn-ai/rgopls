---
name: rgopls completion of packages the file does not import
description: Read before touching golang/goimports, completion/unimported.rs or serve/unimported.rs
---

Slice 3 of "Build code completion" (2026-12-19). gopls's
`unimportedPackages` and the import edits of its items.

Built:
- `golang/goimports`: gopls's `ComputeImportFixEdits` for one added
  import. It models the lines of the import declarations, lays out
  the new ones as goimports' printer would, formats with
  `gofmt::source` and diffs. Shapes it does not model are declined
  (`Declined::Unbuilt`), never guessed.
- `golang/stdlib/symbols.tsv` is now the whole x/tools manifest
  (Go 1.0 symbols as minor 0, path-only lines for packages without
  symbols); `stdlib::packages` and `has_package`.
- `completion/unimported.rs`: packages of the view first (sorted by
  relevance, then path), then Go's library, five at most.
- `serve/unimported.rs`: goimports' `go env -json` (12 variables),
  run once per view the first time a completion needs it, kept in
  `View::imports_env`. A completion that needs it first answers
  `Completion::Unread`; the server reads it and asks again.

gopls facts:
- `ProcessEnv.init` runs `go env -json GO111MODULE GOFLAGS GOINSECURE
  GOMOD GOMODCACHE GONOPROXY GONOSUMDB GOPATH GOPROXY GOROOT GOSUMDB
  GOWORK` in the view root, with the setting `env` and
  `GO111MODULE=<folder's or auto>`, unless the environment already
  sets all twelve. It retries after a failure. The resolver is
  GOPATH's when `GOMOD` is empty and `GOWORK` is empty or `off`,
  whatever the view type: the recorder's stand-in `go env` prints no
  `GOMOD`, so its sessions use the GOPATH resolver.
- The module resolver also runs `go list -m` and a vendor check:
  rgopls does not (only the go command log shows it).
- Relevance: std 7; GOPATH resolver 6 for the rest; module resolver
  main 6, direct dep 5, indirect 4, no module 3, plus major/1000.
- The std loop walks `stdlib.PackageSymbols`, a Go map: with more
  matches than the limit gopls's answer is random. rgopls takes them
  by path. Duplicate names are all offered.
- `seen` is not updated in the callback; the known loop returns at
  the limit before the callback is registered.

Proof: 30,120 recorded import edits (`record.sh importfix`): 15,651
equal, 14,469 declined, 0 differ. Seeds `completedu.tsv` (30 asks):
all answers and go command calls equal. verify-rgopls
`completion-unimported-same` equal. 999 random sessions: 2,201 of
gopls's 3,066 answers equal (472 of 552 with such packages); the
differences are refusals, 6 random std picks, 12 empty answers that
main gives too (older bug: e.g. a file whose package clause differs
from the package's, `package nildef`), one call snippet. Latency with
`str` typed, 2,000 functions: rgopls 4.5 ms median, gopls 7.7 ms
(noisy, recorder running). Marker: 25 of 71 completion/
tests pass (9 new).

`unimportedMembers` came next: see rgopls-completion-members.md. Still
open: the module resolver's scan of dependencies and the module cache.
