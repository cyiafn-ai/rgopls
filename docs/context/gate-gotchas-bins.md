---
name: rgopls gate gotchas for binaries, test files and generated code
description: Read before adding a binary, a tests/ directory or generated Rust in rgopls
---

Learned 2026-12-08 on PR 28 (rgopls command line). Adds to gate-gotchas.md.

- A binary crate fails `dead_code` on fields that only tests read. Make it a library plus a thin `main.rs` (as `crates/rgopls` is now).
- Public types that could be `Copy` must derive it (`missing_copy_implementations`).
- A result cannot be thrown away with `.ok()` (`unused_result_ok`) or `let _ =` (`let_underscore_must_use`). `drop(result)` passes; say why in a comment.
- A file under `crates/<name>/tests/` needs its `#[test]` functions inside `#[cfg(test)] mod tests { .. }` (`tests_outside_test_module`), and the directory needs a `CLAUDE.md`. The binary under test is `env!("CARGO_BIN_EXE_<name>")`.
- Generated Rust goes through the duplicate check like any other file. A table that repeats the same items (flags shared by five commands) fails: have the generator write each item once as a `const` and refer to it.
- `match_overlapping_arm`: `0 => .., ..1_000 => ..` overlaps, write `1..1_000`. `suboptimal_flops` wants `mul_add`. `format_push_string` also fires on `push_str(&format!(..))`.
- The duplicate check compares function bodies across crates up to names and literals: a second copy of a small Go helper (`strconv.ParseBool`) must move to a shared crate (`gosyntax::literal::parse_bool`).
- A `CLAUDE.md` may name `../../x` paths only if they resolve; a path to a directory without Rust sources can fail, so name it in words.

From PR 30 (jsonrpc queue), 2026-12-08:
- `significant_drop_tightening` fires on a `MutexGuard` that is moved into a helper on one branch only, and its suggestion does not compile. Make the hand-over unconditional, or let one helper own the guard from lock to unlock.
- `dropping_copy_types`: `drop(sender.send(()))` fails because the result is `Copy`. Branch on `.is_err()` instead.
- `unwrap_in_result`: no `unwrap` in a test helper that returns a `Result` (a `Reply` alias counts). `assertions_on_result_states`: no `assert!(x.is_err())`, compare with the expected error value.
- A deliberate break that leaves a variable, import or constant unused does not compile here (warnings are errors): break with `|| true`, `&& false` or `if false { .. }` so the name stays used.
- `excessive_nesting` counts `mod tests`, the test fn, a closure and a loop: an `if` inside a closure inside a spawned closure fails. Move the closure body to a named fn.

From PR 33 (rgopls serve), 2026-12-08:
- The context check does not resolve `..` in a backticked path of a `CLAUDE.md` and reads paths relative to the file's directory or to the repository root: name another crate's directory from the root (`crates/rgopls/src/serve/tests/`).
- `struct_excessive_bools`: at most two `bool` fields in a struct. `bool_to_int_with_if`: write `u8::from(cond)`. `match_same_arms`: join arms with `|`. `unused_trait_names`: `use std::io::Write as _` when only methods are used. `renamed_function_params` also covers `Read::read` and `Write::write` (`buf`).
- Widening a field of an error type can push it over the 64-byte `result_large_err` limit in every function that returns it (a `Place` of two `&'static str` did). Pack two `Box<str>` into one with a `u32` split.
- A channel writer for tests exists: `recorded::Wire::new()` returns the writer and the receiver of its writes.
- A test that sends on a channel the server's reader thread owns must not assert the send: the thread may have ended.

From PRs 37 to 40, 2026-12-08:
- `needless_collect` fires on collect-the-spawned-handles-then-join: push the handles in a `for` loop. `redundant_closure_for_method_calls`: pass `Method::kind` or `ScopedJoinHandle::join` by name.
- A third `bool` in a struct: model the flags as a bit set over an enum (`serve/options.rs`).
