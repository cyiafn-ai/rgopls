---
name: rgopls gate gotchas, part 2
description: More lints and limits of `cargo xtask check`, met while writing the Go parser; read with gate-gotchas.md
---

Learned 2026-12-08 on PR 26. gate-gotchas.md is the first part.

- The duplicate check fires on long equal `use` lists in two files. Import the modules under short aliases (`use super::{decls as d, exprs as e}`) and write `e::BadExpr` in tables.
- `wildcard_enum_match_arm` forbids `_ =>` on any enum, `Token` included. Use `if`/`else if` chains, `matches!` or `if let`.
- `variant_size_differences` on a two-variant enum: use a struct with an `Option` field.
- `useless_let_if_seq`, `naive_bytecount`, `option_if_let_else` (use `map_or_else`), `renamed_function_params` (`bitor(self, rhs)`).
- `let _ = x` on a value with a destructor is denied: write `drop(x)`.
- A `pub` static or const needs docs even in temporary instrumentation.
- In tests: `cognitive_complexity` counts each `assert!` (split a long test), `assert!(!v.is_empty())` is denied (write `assert_ne!(v, [])`), `(&str, &str, &str)` tables trip `type_complexity` (use `[[&str; 3]; N]` or two parallel arrays), `Vec<(usize, Vec<u8>)>` too.
- rustdoc: a link to a type that is only in scope under an alias needs the alias (`[`d::ImportSpec`]`).
- Context check: a backticked name that ends in `/` must be a directory beside the `CLAUDE.md`; write other directories in words.
- A dev-dependency cycle is fine for cargo (`gosyntax` tests use `goregexp`, which depends on `gosyntax`).
- A doc comment can push a file over 500 lines: the size check counts every line.
- From PR 31: `let _ = write!(text, ..)` is denied (`let_underscore_must_use`) and so is `format_push_string`: map each part to a `format!` and `collect::<String>()`. A raw string with no quote or backslash in it trips `needless_raw_strings`. A `match` on an `Option` that returns `Result` trips `option_if_let_else`: let the helper return `Result<(), String>` and use `?`.
