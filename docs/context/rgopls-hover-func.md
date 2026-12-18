---
name: rgopls hover on functions, constants and labels
description: Read before the next hover slice (built-ins, types, doc links, std footer) or touching gotypes method_string
---

Lead thread, 2026-12-13. PR 152 (merged, main fe90397; plan doc rev 355). Rules and break account: `golang/CLAUDE.md` ("Hovers of functions..."), `golang/hover/CLAUDE.md`, `serve/CLAUDE.md`.

What is built:
- `hover/signature.rs` = gopls's `objectString`: Func via `gotypes::method_string` (receiver name, `) ` instead of `).`, `interface` for an interface-literal receiver); Const = ObjectString + ` = ` + declaration printed with `print_expr` (Config mode NONE, tabwidth 8, `File::source()` gives lines) and the value in ` // ` where they differ (strings: value only); time.Duration comment via `crate::duration::format`.
- `name.rs::described` handles Var, Func, Const, Label. Link recv: field = declaring type, method = `type_to_object(recv type)` (gopls typeToObjects), filtered to exported, else `enclosing`. ` // through` for fields and methods. Std refusal also for methods.
- `Unbuilt::Builtin` (pos NONE or Builtin/Nil kinds). `Unbuilt::Object` = types and package names.
- PR 154 (merged, main 0039c70), after gocheck PR 153 recorded function instances: `name.rs::inferred` = ObjectString with the instance type + (`\n` if > 60 bytes else ` `) + `// ` + generic TypeString; single_line keeps the generic text. Seed trap: gopls's infertypeargs analyzer publishes late, so an inferable explicit `F[int](x)` makes recordings differ run to run; record a group twice and `cmp` to check stability.
- gotypes: labels DO have a package (doc on `Object::pkg` fixed). Type checker thread told about method_string and the Instances gap.
- Recorder group `hoveredfunc` (4 sessions, 204 hovers). Seed traps: defs has type `E` and `T` in other files, so constants named E/T resolve to the type; a method with receiver type args (`func (g *G[T])`) makes gocheck decline the package.

Proof: 10,838 of 13,437 equal; refused 1,313 built-ins, 549 types/package names, 521 package clauses, 223 imports, 52 type-switch cases, 40 constant expressions. 20 breaks: 16 caught, 2 dead code removed, 2 need std (Duration, std methods). Speed 0.26 / 2.12 ms (100 funcs), 4.33 / 19.78 (2,000). Marker: hover/embeddedmethods passes (41 listed).

Built-ins (PR 156 gofmt `print_decl` merged a2dd517; PR 157 hover, see `git log`): `hover/builtin.rs` (`told`, `in_file`), `definition::builtin::decl`, `serve/definition.rs::standing_for` + `Lacking`, `Sources::built_in`, `Hover::Failed(Cow)`, `File::positions` (shared selection prologue). gofmt recorder has `decls` records (Doc nil, as gopls). `Unbuilt::Builtin` now means "view without package builtin". Seeds `hoveredbuiltin` (6 sessions): an opened builtin.go overlay replaces the disk one for gopls too, so a session can give its own builtin file. Trap: tab width shows only in a group whose names differ a lot in length (int vs complex128). Proof: 12,118 of 13,437; 21/21 breaks; 0.31 / 2.24 ms. Marker 52 (11 non-hover tests started passing after gocheck generics; listed in PR 157).

Next: types (`typeDeclContent` = format.Node of the TypeSpec with Doc/Comment nil, sizeOffset spliced in the first line, promoted fields table with tabwriter, IntuitiveMethodSet, alias rhs decl): needs a TypeSpec root in gofmt (add `specs` records beside `decls`); then package names, imports, type-switch cases, constant expressions.
