---
name: golist go.work workspaces: slice A built (PR 78), plan for slice B
description: Read before wiring golist workspaces into the server or building workspaces with requirements
---

Thread "Build package loading", 2026-12-09. Decisions are mine, not confirmed by the owner.

Slice A, PR 78 `feat(golist): list a go.work workspace as the go command does`: a workspace whose modules have no `require` lines. The briefing `crates/golist/CLAUDE.md` has the rules ("What is done here", "A workspace in the recorder").

API after PR 78: `Request::work: WorkFile` (Auto, Off, At(file)) is GOWORK. `Listing::modules: Vec<Module>` replaces `Listing::module` (empty without modules, `use` order in a workspace). `Owner::Main(usize)` is the place in it. `Module` has no `build_mod_reason` any more and its `go_version` may be empty. New `NeedsGo`: `WorkStops` (go.work or a go.mod it names stops the go command; always named before any other reason), `WorkDirective(verb)` (replace, godebug, toolchain, and `use` for an absolute path that is not clean), `WorkWithoutModules`, `WorkRequires`; a module of a workspace can also give `Directive`, `InGoroot`, `InModuleCache`, and a vendor directory beside go.work with go >= 1.14 gives `Vendor`.

What the server must do: pass GOWORK (a GOWORK that is no absolute path stops the go command, never pass one on), still run the go command when GOFLAGS is set. GO111MODULE=off ignores go.work.

Proof: 337 seeds (237 seeds.tsv, 32 outside.tsv, 68 work.tsv; recorder `-seeds work`, `-base work` edits workspace seeds only), 79,998 edited seeds and 26,000 edited workspaces equal. Marker loads 451 of 471 equal (439 before): of the 21 workspace loads 12 are answered, 4 are `WorkRequires`, 3 a `replace` in a module, 2 `godebug` in go.work. Remaining declines overall: 5 Go files as patterns, 5 godebug or `//go:debug`, 4 WorkRequires, 4 replace, 1 Unpruned, plus the cgo difference. Speed: workspace of 227 packages 44.3 ms against 68.2 ms warm go list, 7.7 against 31.9 MB; other cases the same instruction counts as before.

Lessons:
- Unused imports and constants are compile errors here, so a break that removes the one use does not compile: 20 of 108 breaks were lost that way. Write such breaks so they keep the name used.
- A quarter of the workspace seeds stop the go command, so half of the edited workspaces are stops. Accepted.
- `tools/gobench` and `tools/module.sh` take GOWORK from the environment now (`GOWORK=auto crates/golist/tools/module.sh <dir> <patterns>` checks a real workspace).
- No `rsync` on the machine: copy `crates` with `cp -a` for break runs.

Slice B, workspaces with requirements: built in PR 86, see golist-workspace-requires.md. `WorkRequires` is gone. The marker workspaces `require` another workspace module at a made-up version (`example.com/b v0.0.1`) or an unused module (`example.com v1.0.0`), with GOPROXY off, so 3 of those 4 loads are `Download` until `Request` can say that no server is asked. `Session::main()` is now only for the go.mod check of one main module.
