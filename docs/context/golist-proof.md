---
name: golist proof and break rounds
description: Read before adding seeds, recording or running deliberate breaks on crates/golist
---

Thread "Build package loading", 2026-12-08. Adds to golist.md.

What the first break round found (927 one-line breaks, 245 passed the 76 seeds). Writing a seed for each family that passed found four real differences from Go that 60,000 random records had not:
- A package that imports `simd` (on amd64, arm64, wasm) may import `simd/internal/bridge` although it is internal (`allowSimdInternalBridge` in `loadImport`).
- x/mod's `badWindowsNames` has no COM0 and no LPT0.
- `path.Match` refuses a class with a byte that is no UTF-8. `gounicode::decode_first` gives `None` only for empty input, never for a bad byte.
- A `vendor` directory at the module root is used by Go only when go.mod has a go line of 1.14 or later. Without it Go lists as usual, and a missing package reads `cannot find module providing package X: import lookup disabled by -mod=readonly\n\t(Go version in go.mod is unspecified, so vendor directory was not used.)` (`BuildModReason`; with an older line the version stands in place of `unspecified`).
- An import of a main-module path whose directory lies under a file fails with `open <dir>: not a directory` (`dirInModule` returns the error of reading the directory, and it wins over the standard library).
- The builder's "no non-test Go files" error (see golist.md) is not given to a package one of whose dependencies failed: its build never starts. Seen with a `package main` that has only a test file on arm, where the linker's `math` is missing.
- Once the new seeds were bases for the random edits, the 40,000 records found the last two. So after adding seeds, record the large file again.
So: random edits of seeds do not reach rare rules. Read the survivors by family and write a seed per rule.

Other Go facts met:
- Go's rules for `crypto/internal/fips140`, `testing/internal` with importer `testmain`, and importer `bootstrap/...` apply to a main module named that way (`module crypto/x` may import `crypto/internal/fips140/...`).
- `disallowVendor` runs only for imports (mode `ResolveImport`), never for a root.
- For a build with no flags `externalLinkingReason` is: android but arm64 and ios/arm64 give the platform, ios/amd64 gives "default PIE binary", nothing else.
- A toolchain line newer than the go line always differs from `go`+go version, so no extra check is needed.

Recorder facts:
- `go run . -n 40000 -seed 2` takes 11 minutes on 4 cores and writes its output only at the end. All recorders share the work dir `/tmp/rgopls-golist` (the Rust test has the same path fixed): never run two at once.
- A change to `src/tests/testdata/goroot.txtar` makes every recorded file stale. Decide the GOROOT packages first, then record.
- A cgo package of the made-up GOROOT is really given to the cgo tool: keep its C part trivial (no `#cgo` flags the local gcc lacks).
- The recorder cannot set up: a cwd outside `k0` other than `../goroot/...`, a file name with a line break or bad UTF-8, cgo for another system. Those are unit tests in `src/tests/edges.rs`.
- `/tmp/seedwork/show.py <fixtures>` (scratch) runs the fixtures test and prints a diff of the first differing record.
