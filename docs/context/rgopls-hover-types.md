---
name: rgopls hover on types
description: Read before the next hover slice (package names, imports, type-switch cases) or touching hover/typename.rs
---

Lead thread, 2026-12-13. PR 159 (merged, main 7b8d7ee): gofmt `print_type_spec` (Root::TypeSpec, Doc/Comment nil; recorder `specs` records, mode 1073741830 = format.Node's config). Type hover PR 161 (merged, main 19b5118; plan doc rev 361; 63 marker tests pass). Breaks 33/36 caught (survivors: printer tab width with blank padding, the stack check that only saves lookups). Bench `/tmp/hv/bench_type.py` (lost with container): 0.43 / 2.53 ms. Rules: `serve/CLAUDE.md`, `golang/hover/CLAUDE.md`.

What is built:
- `hover/typename.rs::shown` -> `Shown { decl, signature, methods, promoted }`: decl = "type " + print_type_spec (USE_SPACES|TAB_INDENT|NORMALIZE_NUMBERS, tab 8) with " // size" spliced before the first '\n'; signature = decl + "\n" + methods (alias rhs NOT in it); alias of a Named adds "\n\n" + that type's decl to decl only.
- Methods = objects of IntuitiveMethodSet: method_set for interface or pointer-to-concrete, else new `gotypes::pointer_method_set` (Go's NewMethodSet(NewPointer(T)) without making a pointer in the shared store). Filter accessible (exported or same pkg) and names of single-name explicit interface methods. Rendered with `method_string`.
- Promoted table: tabwriter crate (now an rgopls dep), "// Embedded fields:\n" + rows "name\ttype\t// through a.b\t\n" + flush + "\n". Cycle check by `references::origin` (now pub).
- `size.rs::wasted`: struct fields sorted desc by Sizeof with `gosort::sort_by` (Go's sort.Slice), compact = last offset + last size; shown " (N% wasted)" when >= 20.
- `Told` has type_decl, methods, promoted_fields (not in Structured JSON); `Told::text` = formatHover's three sections with `push_part`.
- `Unbuilt::Object` renamed `Unbuilt::PkgName` ("hovers of names of packages").
- Seeds `hoveredtype` (5 sessions, 185 hovers, stable on two recordings). First try equal: 185/185; random 12,540 of 13,437 (all 422 type hovers). Left: 521 package clauses, 223 imports, 127 package names, 52 type-switch cases, 40 constants.

gocheck PR 160: `Config { ignore_func_bodies }` exists (typecheck passes false). gopls uses IgnoreFuncBodies for non-workspace dependencies? Check before turning on.

Packages (2026-12-14, PR 162, merged main 3bd8238, plan doc rev 364): `hover/package.rs` (clause = hoverPackageName with footer " - Package path/Module/Language version", version via `gover::version::lang` NOT `gover::lang`; import = hoverPackageRef, range of the path, error `no package data for import "p"`; PkgName = same + link, error `no package data for <uri>`). Packages have no SingleLine. `Told.footer`. `Sources::{here, own, imported}`; `serve/around.rs` holds `Around` (hover.rs hit 500 lines). Seeds `hoveredpkg` (8 sessions). Random 13,397 of 13,437; left: 52 type-switch cases, 40 constant expressions. Marker 66. Bench `/tmp/hv/bench_pkg.py` 0.32 / 1.84 ms.

Type-switch cases and constant expressions are done (PR 163): see rgopls-hover-cases.md for what is next.
