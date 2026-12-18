---
name: rgopls gate gotchas
description: Read before writing Rust in rgopls; lints and limits that cost time
---

Learned 2026-12-08 while landing PRs 5 to 9. `cargo xtask check` denies all of these.

- Limits: file 500 lines, fn 60 lines (put test tables in `const`s), cognitive complexity 12, 5 params, nesting 4 (a closure body counts as a level).
- `multiple_inherent_impl`: one `impl` block per type in the whole crate. Split a big type by giving sub-modules free functions that take `&mut Parser`.
- `type_complexity` threshold is very low: a tuple with `Cow` plus `Option<..>`, `[(&[u8], &str); N]` and `Vec<(Lexeme, &[u8])>` all fail. Use small named structs.
- `as` conversions are denied even in `const fn`: use `u32::from`, `usize::try_from(..).unwrap_or(..)`, or `[char; 2]` tables converted at run time.
- `indexing_slicing`: use `.get()`. `string_lit_as_bytes`: write `b"..."`. `wildcard_enum_match_arm`: name the variants or use `matches!`.
- `variant_size_differences`: enum variants must be similar in size. `similar_names`. `must_use_candidate` on every pub fn. `unused_self`, `unnecessary_wraps`, `redundant_clone`, `too_long_first_doc_paragraph`.
- Also denied: `map_unwrap_or` (use `map_or_default`), `manual_is_multiple_of`, `impl_trait_in_params` (use a generic with `where`), `unnecessary_fold`, `print_stdout`/`print_stderr` (use `writeln!(io::stdout().lock(), ..)`), `max-fn-params-bools = 1`. `as` and string slicing (`&text[at..]`, use `split_at`) are denied in tests too.
- Sizes (clippy.toml): `Result` error type must be under 64 bytes (`large-error-threshold`; use `Box<str>` fields), enum variants may differ by at most 128 bytes (box the big one). `Result<Vec<u8>, Box<dyn Error>>` and `[(&[u8], usize); N]` trip `type_complexity`; `[[&[u8]; 2]; N]` and two parallel arrays pass.
- Nesting limit counts the `impl` block: inside a method, `loop { match { arm => { if .. {} } } }` is too deep. Move the inner `if` to a helper.
- `partial_pub_fields`: a struct's fields are all `pub` or none. `redundant_pub_crate`: in a private module write `pub`, not `pub(crate)`, for items. `renamed_function_params`: `fmt(&self, f: ..)` keeps the name `f`. `format_push_string`, `get_unwrap`, `zero_repeat_side_effects` also fire.
- The duplicate check fires on about 69 equal tokens, e.g. two similar loop prologues in one file.
- `dead_code` fires on unused `pub(crate)` methods.
- A type named `Error` that implements Error is denied (`error_impl_error`); a type must not repeat its module's name.
- Doc links to a name that is both fn and module need `()`.
- Never `assert_eq!` large byte buffers (output floods).
- Run `cargo fmt --all` before `cargo xtask check`. Hooks need `cargo xtask install-hooks` in a fresh clone.
- The duplicate check also compares test code across crates.
- Context check: every backticked path in a `CLAUDE.md` must exist, and each Rust file beside it must be named.
- A scratch crate outside the repo needs a copy of `rust-toolchain.toml` or cargo picks an unsupported rustc.
- The duplicate check also fires on two structs with the same run of fields (a builder mirroring its result: let the builder hold the result) and on two tests with the same body up to names (merge into one helper that takes the differences).
- An error struct of exactly 64 bytes fails `result_large_err`: three `Box<str>` plus three `u32` pad to 64. Join two strings into one `Box<str>` with a `u32` split point.
- `needless_pass_by_value`, `missing_const_for_fn` (examples too), and `type_complexity` on `fn(&[u8]) -> String` as a parameter (name it with `type`).
- From PR 21: `assert_is_empty` (write `assert_eq!(x, b"")`), `or_fun_call`, `map_err_ignore` (no `|_|`), `semicolon_if_nothing_returned`. Nesting counts `mod tests` too: three nested `for` loops in a test fail, use a closure or helper for the inner one. A closure cannot be called in a `const fn`.
