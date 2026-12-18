---
name: gocheck slice 11b-1, calls of functions and append
description: Read before slice 11b-2 (statements) or a recording; Go facts on calls, arguments, multiExpr
---

Thread "Build the Go type checker", 2026-12-11, Opus 5.5 medium. Slice 11b-1: calls of functions, method values and expressions, function values, `append`, `f(g())`, package-level `var a, b = f()`. `Unchecked::BuiltinCall` and `FuncCall` are gone. `crates/gocheck/src/CLAUDE.md` ("Calls of functions") holds the design. gocheck-funcs.md has 11a, gocheck-plan.md the order.

Code: `src/arguments.rs` (multi_expr, expr_list, generic_expr_list, Params, arguments, spread, count_error, Last, types_summary), `src/appends.rs` (append, slice_elem, string_into_bytes), `call.rs::func_call`, `expr.rs::single_value`, `assign.rs::init_vars` (Go's initVars for one value), `builtins.rs::{Made, record_made}`, `operand.rs::{StandIn, written}` (StandIn::OkValue / Result(n) replaced `ok_of`). Recorder: `invoked.go` (hand), `calling.go` funcCallees/funcUses/callingDecls; built.go has only the UTF-8 tag rule left in built/mayDecline.

Go facts:
- The type of an invalid operand is now visible: the count error of `arguments` prints `have (...)` with every argument's type (invalid = `unknown type`). Go's `selector` Error label sets typ Invalid; indexExpr of a type keeps `varType(e)`; a call with no result keeps the fun's type (record writes `()`); builtins keep args[0]'s type.
- typesSummary of a variadic slice param writes the elem with plain type text (`...invalid type`), not the summary words.
- `new(x)` uses exprOrType, so singleValue applies (`multiple-value f() in single-value context`).
- genericExprList checks an IndexExpr arg twice (indexExpr first): errors twice.
- multiExpr stand-ins sit at e.Pos(); genericExprList's single-arg tuple keeps expr = the call.
- builtins count values (exprList), not written args; Go's x after a builtin gets x.expr = call, so a stand-in is dropped (`expr_internal` clears `stand_in`).

PR 123 (`feat(gocheck): check calls of functions and append as go/types does`). Proof: 1,310,139 of 1,310,140 records; breaks 187 -> 5 pass, all explained; check/calls 5.9x faster than Go; old cases +0.1 to +2.1% instructions (builtins +2.1%: exprList/multiExpr; computing the stand-in place eagerly had cost +3%).

Scratch (lost with the container): `/tmp/s13/cmp.sh file` (compare + diff the shortest), `/tmp/s13/count.py`, `/tmp/brk/gen12.py`. one.sh now runs Go under `timeout 60` (a `silent` record hangs it).

Known difference (also on main): a seed-3 package where Go 1.27 runs for minutes (recorded `silent`) and rgopls declines as `overflow` (aliases and embedded structs, composite literals).
