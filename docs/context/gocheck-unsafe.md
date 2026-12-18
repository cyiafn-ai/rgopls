---
name: gocheck slice 13b, package unsafe
description: Read before slice 14 (type parameters) or before wiring gocheck into the server
---

Thread "Build the Go type checker", 2026-12-12, Fable 5.2 high. PR 133 (`feat(gocheck): check package unsafe as go/types does`). After it only `import "C"` and type parameters are declined. Design: `crates/gocheck/src/CLAUDE.md` ("Package unsafe"); results, bench, breaks: crate `CLAUDE.md`.

For the server: an importer must answer the path `unsafe` with `store.universe.unsafe_pkg` (Go's importers give `types.Unsafe`); the checker has no special case, without an importer it is `could not import unsafe (Config.Importer not installed)`.

Code: `unsafes.rs` (add, size = Sizeof+Alignof, offsetof/offset_found, slice, slice_data, string, string_data, has_var_size/walked, is_simd), `cycles::on_the_path`, `index::IndexRule` (code, word, negative) for `is_valid_index`, `selector::qualified` gives `Mode::Builtin`, `conversion.rs` two rules, `delayed::check_embedded`. `gotypes::Store::var_sizes` is Go's `Named.varSize`, kept per store so an importing package gets the answer of the declaring one. Slice 14 must revisit `walked` (`Type::TypeParam => true` is there, instances are not).

Go facts:
- `Offsetof` evaluates no argument itself (like make/new); only `selx.X` is checked; the selector is still recorded (FieldVal, variable if X is one). `derefStructPtr` only for pointer to struct, so `*int` prints as `*int has no single field x`. Lookup is not addressable: a pointer method on a value is `has no single field`.
- `Add`/`Slice` go1.17, `SliceData`/`String`/`StringData` go1.20, version error before the argument errors. `Add` allows a negative constant; a typed constant too big is `length x (...) overflows int`, an untyped one fails in the conversion to int before.
- hasVarSize meets a type on the path only through a second type whose literal is complete (`type T struct{ a [unsafe.Sizeof(U{})]int }; type U struct{ t T }`). A literal of the incomplete type itself is `invalid recursive type` from isComplete, a variable of the type in its own declaration is an invalid value+type cycle from validCycle. To make the cycle start later in source, reach it from an earlier type (`type T0 struct{ x *T8 }`).
- A recursive type of another package has an invalid type under it once checked, so the walk never meets a foreign type twice; the `foreign` list is only a guard. But the declaring package's own cached answer is seen: `q.V` with `type V struct{ v V }` and `unsafe.Sizeof(V{})` inside q is `not constant` in p too.
- `error` and `comparable` are defined types without a right-hand side: constant size (found only by the 300k step).
- `_simd` rule: path exactly `simd` and name `_simd`.
- Objects of unsafe have no position: no `other declaration of` (two dot imports, a local name against a dot import). `unsafe.Pointer` prints with the qualifier, so `"unsafe".Pointer` when another package named unsafe is among the imports (also when the checked package is named unsafe).

Proof: 1,312,020 records seeds 1-5 agree from the first run (356,664 full answers name unsafe); hand gate 1,206 packages (recorded.tsv first 1,200 records unchanged, recorded2.tsv 787 kB of 1 MB: the next slice needs a third file soon); breaks 318 one-line + 86 by hand: 313 fail, 67 no compile, 24 harmless; check/unsafes 0.89 ms vs 7.89; old cases -0.00..+0.20% instructions (labels +0.20% not explained further).

Break lessons: run the 300k step in groups only for breaks on different lines (two groups failed to apply because two breaks edit one line; apply inside try/finally or restore the worker). `-D warnings` makes many one-line breaks not compile: write `if false { .. } else { .. }` forms from the start. A debug `eprintln!` in the suspected branch plus `cargo test -- --nocapture` shows fast whether a branch is reached at all.

Scratch (lost with container): recorder /tmp/gocheck-rec25, /tmp/s25 (q.sh, one.sh, cmp.sh, rec.sh, r/ records, t/ trial files), breaks /tmp/brk/gen25.py, run25.py, hand25.py, hand25b.py, hand25c.py, big25.py, callgrind /tmp/cg (all25.sh, delta.py misses inlined lines).
