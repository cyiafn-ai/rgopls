---
name: gocheck, the type checker, slices 1 and 2
description: Read before the next slice of the checker (types, funcs) or before using gocheck::check
---

Thread "Build Go constants and checker types", 2026-12-09. `crates/gocheck` is Go's checker: PR 87 (main 7859a0c) packages of constants, PR 89 (merged 2026-12-09, main 728f46e) package-level variables and the init order; the lead thread was told of both. The crate's `CLAUDE.md` (numbers, benchmark, the 60 breaks that pass) and `src/CLAUDE.md` (design, "Variables", what is left out, Go facts) hold the design. Only what they do not say is here.

Use:
- `check(&mut store, &Config { go_version, sizes }, path, &[Source { name, src, parsed }]) -> Result<Checked, Unchecked>`; `Checked { pkg, errors, files: Vec<FileInfo>, init_order: InitOrder }`; `FileInfo::{type_of, def, use_of, scope, version}`; constant values via `store.objects.value(obj)`; `InitOrder::iter()` gives `Initializer { lhs, file, rhs }`.
- `Unchecked::{Syntax, BuiltinCall, Full, Deep}`: anything but `const` and `var` declarations of names, literals, parens, unary, binary, `*x`, conversions is declined. The recorder's `built.go` and `src/built.rs` must change together when a slice adds syntax.
- All checker logic is free functions taking `check: &mut Checker<'_>` (one inherent impl per type is the lint). Every step that leads back to itself goes through `deep::nested`.
- `var a, b = x` is one `Group` (Go's shared `declInfo`): the first declared name owns the deps, the step of the init order is written once.

Tools (scripts were in /tmp, lost with the container; rewrite when needed):
- Build the recorder once (`go build -o /tmp/gocheck-rec .`), then `-gate`, `-n N -seed S`, `-run "check v= <escaped file>"`.
- A diff script: run the comparison with `RECORDED_SHORTEST`, then `-run` for Go and `GOCHECK_ONE`/`GOCHECK_VERSION`/`GOCHECK_OUT` with the test `one_package_in_full` for Rust, and diff the two. Check the test really ran: "all agree" from a script that only looks for the file is also what a compile error gives.
- Break round: about 1,000 one-line breaks, 4 worker copies of the workspace (no rsync: `git ls-files -co --exclude-standard crates/gocheck | tar cf - -T - | (cd copy && tar xf -)`), `cargo test -q -p gocheck --lib` each, 240 s limit: 25 to 40 minutes. Never start a second run while one has jobs. Then run the survivors against a 300,000-record file in release (`a_recorded_file`): that found 6 observable ones in slice 1 and 3 in slice 2 that reasoning had called harmless. Do this second step before explaining survivors.
- Speed against main: a git worktree of main, a scratch crate per side, callgrind instruction counts. Remove the worktree before the commit.

Lessons:
- Survivors that reasoning accepts can still be real: a `return` after `x.mode = Value` looked redundant, but an operand that is no constant keeps a stale value (after a conversion to `any` or a shift by a variable), and folding it reports errors. Seeds with stale values on each side kill it.
- Go drops, after the first error, any error whose message contains `invalid operand` or `invalid type` past its start, even from a string literal of the source. A break that adds a second error naming an invalid operand is therefore invisible.
- A new slice can slow the old cases without touching them: a 3-part key in the init order's heap and a name read twice cost 5% for constants (a packed `u64` key fixed it), and losing the short way out of `init_order` cost 2 to 4% on small packages. Count the old cases against main before the PR.
- `Decl` must stay at 56 bytes: the group of a variable is an `Option<NonZeroU32>`.
- Go facts met in slice 2: go/parser gives a `var` spec without values a type (a BadExpr if none), so `missing type or init expr` cannot be reached; `var a, b T` checks T once per name (its error twice), `var a, b T = x` once; a value that does not implement the interface it is assigned to has code `InvalidIfaceAssign`, not `IncompatibleAssign`; names the scope refuses (`init`, `main` in package main) still are in their group. `types.ExprString` on a literal that is no UTF-8 gives raw bytes: the recorder writes it through `[]rune`.
- Memory: dhat on a scratch crate (`valgrind --tool=dhat`, leak the answer with `mem::forget`, subtract a parse-only run) gives live bytes; the bench's RSS growth agrees within 1%.
- callgrind showed 17% of a check in `gotypes::all_basic`/`under`/`unalias` making a `Compare` for basic types; a first-line short way for `Type::Basic` fixed it. Look for such costs in the public wrappers of gotypes when the checker grows.
- An eager `type_text` before a `match` cost one allocation per conversion: write message texts only in the error arm.
- clippy's `format_collect`, `string_add`, `let_underscore_must_use` hit bench programs that build Go source: make rows with `format!` in a closure and join them through one helper. `similar_names` refuses `vars` beside `vals`.

Next slices, in the order Go's checker needs them: type declarations and type expressions (brings back what `src/CLAUDE.md` lists as left out, and the other branches of `assignment` and `initVars`), built-in calls, functions and statements, imports. Go's own `internal/types/testdata` can become a test corpus once functions exist.
