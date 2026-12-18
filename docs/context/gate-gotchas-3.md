---
name: rgopls gate gotchas, part 3
description: More lints of `cargo xtask check`, met while writing gotypes; read with gate-gotchas.md
---

Learned 2026-12-08 on PR 58 (gotypes). gate-gotchas.md, -2.md and -bins.md are the other parts.

- `multiple_inherent_impl`: one `impl` block per type, in tests too. Put helpers of a test type in free functions of another file.
- `option_option`: no `Option<Option<T>>`. Use a small wrapper type, or decide by the name of the word first and call one of two functions that each return `Option<T>`.
- `type_complexity` is strict: `PhantomData<fn() -> T>`, `Option<(ObjId, List<TypeId>)>` and `[fn(usize) -> String; 6]` all fail. Give the inner type a `type` alias.
- `renamed_function_params` also covers `Hasher::write_u32` and `write_u64`: the parameter is `i`.
- `too_long_first_doc_paragraph`: keep the first paragraph of a doc comment to about two lines and put the rest in a second paragraph.
- `redundant_test_prefix`: a test function is not named `test_..`, also for a port of Go's `TestX`.
- `trivially_copy_pass_by_ref` (limit 8 bytes), `similar_names` (`names` and `named`), `get_unwrap` (in tests: destructure a slice with `let [first, .., last] = *v.as_slice() else { panic!() }`), `return_and_then` (use `?`), `filter_map_next`, `some_filter`, `format_collect` (collect `&str` pieces), `string_add`, `or_fun_call`, `inconsistent_struct_constructor`, `partial_pub_fields`, `useless_let_if_seq`.
- `dropping_copy_types`: to ignore a `Copy` result, write the call as a plain statement. There is no `unused_results` lint.
- `cognitive_complexity` 12 counts every `assert!` of a test: split a long test and build its fixture in a helper that returns a small struct (a tuple of five trips `type_complexity`).
- Indexing a `Vec` in a test (`names[from]`) passes clippy here.
- The size check is 500 lines per file including docs: split before a file reaches 480.
- `cargo fmt --all` reflows lines, so a patch script that matches text must read the formatted file first.
- `u64::carrying_mul(rhs, 0)` gives both halves of a product without a cast or `u128`; `slice::as_chunks::<8>()` reads words without `unsafe`.

From PR 61 (gotypes identity), 2026-12-08:
- `multiple_inherent_impl` means the methods of a context type cannot be spread over files: keep one `impl` and write the rest as free functions that take `cx: &mut Compare<'_>`.
- `wildcard_enum_match_arm`: no `_ =>` over one enum. List the variants, or use `if let`/`matches!`. A match on a tuple of two enums may end in `_`.
- `excessive_nesting`: an `if` block inside a `for` inside a `for` fails; move the inner loop to a function.
- `too_many_arguments` is 5. `impl_trait_in_params`: write `<F: Fn(..)>`. `redundant_pub_crate`: `pub` in a private module. `unnameable_types`: a `pub` type in a private module that a public signature names must be exported or kept out of the public signature. `missing_debug_implementations`.
- `rustdoc::private_intra_doc_links`: the doc of an exported item may not link to an item that is not exported. Only `cargo xtask check` shows it, not clippy.
- `many_single_char_names`: no `let [a, b, c, d, e, f]` in a test.
- A lib-only accessor that tests alone use is dead code: mark it `#[cfg(test)]`.
- A `CLAUDE.md` in the crate root that names `compare.rs` in backticks fails: write `src/compare.rs` or no backticks.
- A Go recorder that uses `//go:linkname` into the standard library needs `-ldflags=-checklinkname=0` for `go run`, `go build` and `go vet`.
