# Project context

This folder holds what the sessions that build rgopls have learned: the plan,
facts about gopls and Go that the code alone does not show, design decisions,
proof records, benchmark numbers, traps in the gate and the recorders, and what
comes next. Each `CLAUDE.md` in the tree says what its own directory is for;
these notes hold what spans directories or would be lost with a session.

## How to use it

- Read this index and [plan.md](plan.md) before starting work. Then read the
  notes whose line names what you are about to touch.
- Notes are working records written by the session that did the work. Treat
  them as context and check anything that may have changed against the code
  and `git log`.
- A session that learns a fact, a decision, a trap or a plan updates the note
  for that subject in the same pull request, or adds a note and a line here.
  Keep one note per subject and each note under about 4 KB; start a narrower
  note instead of growing one past that. Begin a new note with front matter
  that gives `name` and a one-line `description` of when to read it.
- Write nothing personal about anyone. Refer to the project owner as "the
  owner".

## Plan and progress

- Goal (the owner, 2026-12-18): finish rgopls. Parallel threads since then:
  the lead "Build rgopls server toward passing tests" (code actions), "Build
  code completion", and "Build remaining smaller LSP features" (semantic
  tokens, method references, workspace symbols, inlay hints, MCP mode).
- Threads and their subagents run on Opus 5.5 at medium effort.
- [rgopls port plan](plan.md): goal, tests-first rules, performance rules, phases, where the port stands.
- [gopls test port and TDD plan](gopls-port.md): upstream pin, how to fetch gopls and go1.27, tests-first rules, gate gotchas.
- [rgopls port progress](port-progress.md): which crates have landed, what is next, how each is checked and benchmarked against Go.
- [GitHub workflow for rgopls](github-workflow.md): how PRs merge, what repo settings a session cannot change, dependency and CI rules.

## The gate

- [rgopls gate gotchas](gate-gotchas.md): lints and limits in `cargo xtask check` that cost time; read before writing Rust here.
- [rgopls gate gotchas, part 2](gate-gotchas-2.md): more lints, met while writing the Go parser.
- [rgopls gate gotchas, part 3](gate-gotchas-3.md): more lints, met while writing gotypes.
- [gate gotchas for binaries, test files and generated code](gate-gotchas-bins.md): read before adding a binary, a `tests/` directory or generated Rust.

## Test support

- [marker runner and fake editor](marker-runner.md): expect, protocol and hexcode crates, LSP handshake facts, the runner.
- [MCP in the marker tests](marker-mcp.md): how gopls serves MCP, its test client, the `mcptool` marker, the client crate design.

## Go syntax, printing and constants

- [Go parser and AST](go-parser.md): gosyntax::parser and ast, what is not built, how they were proven.
- [gofmt printer](gofmt-printer.md): tabwriter, buildconstraint, doccomment and the printer crate; design and proof lessons.
- [Go constants and big numbers](go-constants.md): gobig and goconstant, Go quirks ported, speed and proof lessons.

## Package loading and golist

- [package loading](package-loading.md): gobuild and the native go list replacement; plan, design decisions, numbers.
- [package loading, tools and lessons](package-loading-lessons.md): recording inside the Go tree, parallel break runs, callgrind, Go quirks.
- [package loading, the go list graph](package-loading-graph.md): the go command's two walks, ScanDir, the `golist` plan.
- [golist crate](golist.md): the native go list: API, answers and declines, `-compiled` and the build cache, speed, lessons.
- [golist proof and break rounds](golist-proof.md): what breaks found, Go rules met, recorder facts and limits.
- [golist test variants](golist-tests.md): `go list -test`: how Go makes test packages, the build-cache decline.
- [golist required modules](golist-modules.md): what the go command needs from the module cache and go.sum, its errors.
- [golist required modules, design](golist-modules-design.md): Go's order of module resolution, decline reasons and their order.
- [golist and the go command's read-ahead](golist-readahead.md): Go's preload race, the `.info` rule, records with two answers.
- [golist with required modules](golist-required.md): PR 73: API and declines, test copies, cycles, parser errors.
- [what gopls asks go list in the marker tests](golist-marker-loads.md): loads by kind, where golist answers, the markerloads tool.
- [golist without modules](golist-without-modules.md): PR 76: folders without go.mod, two Go races and a Go crash.
- [golist go.work workspaces](golist-workspace.md): PR 78: API, what the server must do, Go facts.
- [golist Go files as arguments](golist-files.md): PR 81: `go list a.go`, cgo compiles for `-compiled`.
- [golist godebug lines](golist-godebug.md): PR 84: godebug lines with Go 1.27's table, the comment-scan speed lesson.
- [golist workspaces with requirements](golist-workspace-requires.md): PR 86: answers and declines, second reading, hash files.
- [golist replace lines](golist-replace.md): PR 91: directory replacements, API and declines, recorder lessons.
- [golist where no server can be asked](golist-noserver.md): PR 94, `Request::proxy`.
- [golist main modules older than Go 1.17](golist-unpruned.md): PR 98.
- [golist survey of real modules](golist-survey.md): 38 modules, `tools/survey.sh`.
- [golist retract, tool and ignore lines](golist-lines.md): PR 101.
- [golist exclude lines and the lax go.mod reading](golist-exclude.md): PR 103.
- [golist go.mod files of dependencies](golist-depmod.md): PR 106: the lax reading in `summarise`, `depmod.txt`.
- [golist replace lines with a version](golist-replace-version.md): PR 110: Target/Replacement, Go's GoVersion quirk.
- [golist toolchain line and GOTOOLCHAIN](golist-toolchain.md): PR 112: Toolchain::switches, gomod::select.
- [golist vendor directories](golist-vendor.md): plan and Go 1.27 facts for vendor mode.
- [golist go.work replace lines](golist-work-replace.md): PR 121: go.work lines first, recorder hash rules.
- [golist GOPATH mode](golist-gopath.md): PR 131: GOPATH and `...` patterns without modules.

## Types: gotypes

- [Go type representation](gotypes.md): the gotypes crate (store, ids, universe, type and object text), Go facts, lessons.
- [gotypes identity, type sets and predicates](gotypes-identity.md): identical, comparable, type sets, the environment design.
- [gotypes sizes and alignments](gotypes-sizes.md): Sizeof, Alignof, Offsetsof, SizesFor.
- [gotypes lookup, method sets and missing methods](gotypes-lookup.md): the lookup API, gate files, store forwarding.
- [gotypes instances and substitution](gotypes-generics.md): instantiate, expand and settled, recorder traps, speed lessons.
- [gotypes methods of instances](gotypes-methods.md): methods made on demand, lookup through instances, counting instructions with LTO.
- [gotypes implements, core types and validated instances](gotypes-implements.md): implements, satisfies, assertable, instantiate_checked.
- [gotypes unification](gotypes-unify.md): the Unifier, the `settype` word, reaching the checker's infer, lost inlining.
- [gotypes inference of type arguments](gotypes-infer.md): infer, Subst::for_call, two differences only breaks found.
- [gotypes text of an expression](gotypes-exprstring.md): expr_string, recursion with a list below a depth.

## The type checker: gocheck

- [gocheck plan](gocheck-plan.md): slices 11 to 14, their scope, what is next.
- [gocheck, slices 1 and 2](gocheck.md): PRs 87 and 89: API and declines, break and memory tools.
- [gocheck slice 3, type declarations](gocheck-types.md): PR 92: late types in gotypes, API changes.
- [gocheck slice 4, struct and function types](gocheck-shapes.md): PR 96: API changes, break-round traps on a busy machine.
- [gocheck slice 5, interface types](gocheck-faces.md): PR 99: type sets reported by `settle`, Go facts, speed lessons.
- [gocheck slice 6, selectors](gocheck-selectors.md): PR 102: FileInfo::selection, the recorder that survives Go's stack overflow.
- [gocheck slice 7, composite literals](gocheck-literals.md): PR 105: the lookup that never ends in Go, the recorder that kills a silent Go.
- [gocheck slice 8, index and slice expressions](gocheck-indexes.md): PR 109: Go facts, scratch tools.
- [gocheck slice 9, type assertions](gocheck-asserts.md): PR 111: Go facts, a flaky server test.
- [gocheck slice 10, built-in calls](gocheck-builtins.md): PR 119: built-ins but append, Env::call_or_recv, the Importer API.
- [gocheck slice 11a, function and method declarations](gocheck-funcs.md): PR 122: Go facts, the one known Go-panic difference, ddmin tool.
- [gocheck slice 11b-1, calls of functions and append](gocheck-calls.md): PR 123: Go facts, the one known difference.
- [gocheck slice 11b-2, bodies of straight-line statements](gocheck-bodies.md): PR 124: Go facts, ExprId and hash traps.
- [gocheck slice 11b-3, function literals](gocheck-closures.md): PR 125: funcLit, the put-off body, multi-file ddmin.
- [gocheck slice 11b-4, local type declarations](gocheck-locals.md): PR 126: local types, the random gate split in two files, the bench module.
- [gocheck slice 12a, control flow without labels](gocheck-flow.md): PR 127: if, switch, for, branches, isTerminating, Ctxt.
- [gocheck slice 12b-1, labels and goto](gocheck-labels.md): PR 128: labels.rs, the recorder's unused-label order rule.
- [gocheck slice 12b-2, type switches and select](gocheck-typeswitch.md): PR 129: typeswitch.rs, select, clause_var.
- [gocheck slice 12b-3, range statements](gocheck-range.md): PR 130.
- [gocheck slice 13a, imports](gocheck-imports.md): PR 132: Importer API, Go facts.
- [gocheck slice 13b, package unsafe](gocheck-unsafe.md): PR 133.
- [gocheck slice 14a-1, generic type declarations](gocheck-generic-decls.md): PR 135.
- [gocheck 14a-2a, instances](gocheck-instances.md): PR 139.
- [gocheck 14a-2b, alias instances](gocheck-alias-instances.md): PR 143.
- [gocheck 14b, generic functions](gocheck-generic-funcs.md): PR 149.
- [gocheck 14c, calls of generic functions](gocheck-generic-calls.md): targets, inference, speed traps.
- [gocheck 14d-1, receivers with type arguments](gocheck-generic-recvs.md): PR 155, older faults, shrink tools.
- [gocheck 14d-2, generic methods](gocheck-generic-methods.md): PR 158.
- [gocheck IgnoreFuncBodies](gocheck-nobodies.md): PR 160.

## The server: lifecycle, settings, documents and views

- [rgopls serve over stdio](rgopls-serve.md): the request queue and cancelling, the lifecycle slices, the version decision.
- [lsptypes, Go's decoding of request parameters](lsptypes.md): the decoder crate, Go's decode rules, its recorder.
- [rgopls LSP lifecycle and the session recorder](rgopls-lifecycle.md): what serve does, gopls's lifecycle facts, how sessions are recorded and replayed, the verify scripts.
- [rgopls settings](rgopls-settings.md): gopls's Options.Set in Rust, its recorder, gopls's setting quirks.
- [rgopls work-done progress](rgopls-progress.md): verboseWorkDoneProgress, tokens, what gopls sends.
- [rgopls version command and build info](rgopls-version.md): the version command, serverInfo, the profile flag decision.
- [rgopls document store](rgopls-documents.md): what gopls does on open, change, save, close and watched files with and without a go command.
- [rgopls document store, part 2](rgopls-documents-2.md): folders and views without go, slice 5a modules, gopls facts.
- [rgopls document store, part 3](rgopls-documents-3.md): the recorder with files, proof and break lessons, measurements.
- [rgopls views](rgopls-views.md): gopls's zero-config view choice in Rust, its API, recorder, gopls facts.
- [rgopls go command runner](rgopls-gocommand.md): how rgopls runs `go` and reads a folder's Go environment, the stand-in go of the recorder.
- [rgopls views in the session and the failed load](rgopls-view-load.md): views kept by the server, the failed load, watched directories, a gopls race.
- [rgopls file events with views](rgopls-view-files.md): open, change, save and close with views, the two-phase diagnosis.
- [rgopls folders that go and settings that change](rgopls-view-folders.md): PR 82: folder removal and didChangeConfiguration with views.
- [rgopls views for open files](rgopls-views-open-files.md): PR 170, regroup on open/close, gopls races.

## The server: packages and types

- [rgopls packages of a load](rgopls-load.md): PR 85: `load::list` as `packages.Load`, go/packages facts, the `listed` recorder.
- [rgopls package graph](rgopls-package-graph.md): PRs 88 and 90: metadata::build, Graph, workspace_packages, the graphs recorder.
- [rgopls graph in the server](rgopls-graph-in-server.md): what gopls does after a load that lists packages and in diagnose.
- [rgopls reload of stale packages](rgopls-reload.md): PR 97: Packages::stale, gopls facts on clone and reloadWorkspace.
- [rgopls loads through golist](rgopls-native-list.md): PR 116: load::Native, the A/B harness, numbers.
- [rgopls type errors in the server](rgopls-typecheck.md): PR 134: crate::typecheck, serve/checking.rs, analyzers, passing.txt.
- [rgopls parse cache and benchmark lessons](rgopls-parse-cache.md): PR 142, the gopls disk-cache trap in benchmarks.

## The server: requests

- [rgopls folding ranges and gosort](rgopls-folding.md): PR 100: golang::folding::ranges and the gosort crate.
- [rgopls folding range request and file lookup](rgopls-folding-request.md): PR 104: serve/lookup.rs, the `folded` recorder group, replay lessons.
- [rgopls selection ranges and the enclosing path](rgopls-selection.md): PR 108: PathEnclosingInterval, selectionRange, the `unanswered` recorder id.
- [rgopls repair of broken Go files](rgopls-mend.md): PR 113: golang::mend (fixAST/fixSrc), shrinking break survivors into seeds.
- [rgopls document symbols](rgopls-symbols.md): PR 115: golang::symbols and textDocument/documentSymbol.
- [rgopls formatting and godiff](rgopls-formatting.md): godiff, textDocument/formatting, a known hang on view-changing opens.
- [rgopls highlights and requests that read types](rgopls-highlight.md): PR 136: what to reuse for a request about a place in a checked package.
- [rgopls definitions](rgopls-definition.md): PR 137: objects::at, lookup::place, gopls facts.
- [rgopls object paths and references](rgopls-references.md): PRs 138 and 140: objectpath, textDocument/references.
- [rgopls references to methods](rgopls-method-references.md): methods through interfaces, correspond.rs, random proof traps.
- [rgopls semantic tokens](rgopls-semantic-tokens.md): golang/semtok, the resultId mask, gopls quirks copied.
- [rgopls workspace symbols](rgopls-workspace-symbols.md): golang/wsymbol, the tie order, gopls facts and proof.
- [rgopls inlay hints](rgopls-inlay-hints.md): golang/inlay, the kind order, gopls facts, recorder traps.
- [rgopls MCP server mode](rgopls-mcp.md): `-mcp.listen`, crates/mcp's server, the tools as errands, gopls and SDK facts.
- [rgopls hover](rgopls-hover.md): PRs 144 and 145: print_bare, gopls's hover order.
- [rgopls hover on expressions](rgopls-hover-expr.md): PRs 146 and 147: file_type_string, lookup::in_checked.
- [rgopls hover on variables](rgopls-hover-var.md): PRs 148 and 150: synopsis, gotypes Spelling.
- [rgopls hover on functions](rgopls-hover-func.md): PR 152.
- [rgopls hover on types](rgopls-hover-types.md): PR 159 and the type hover.
- [rgopls hover on type-switch cases and constants](rgopls-hover-cases.md): PR 163, what marker hover tests still need.
- [rgopls type definitions and the marker ranking](rgopls-typedef.md): PR 164, ranking of failing marker tests.
- [rgopls implementations](rgopls-implementation.md): PR 165.
- [rgopls rename](rgopls-rename.md): PRs 166 and 167, inside a package and exported names across packages.
- [rgopls rename of methods and packages](rgopls-rename-methods.md): PRs 168 and 169, satisfy, package moves, next slices.
- [rgopls code actions plan](rgopls-codeaction-plan.md): PRs 171 to 173, the `only: [""]` fact, goimports facts, next slices.
- [rgopls fill switch](rgopls-fill-switch.md): PR 179, fillswitch and AddImport facts, seeds and traps.
- [rgopls executeCommand and command/resolve](rgopls-commands.md): PR 174, gopls.apply_fix with applyEdit, gopls.lsp, re-recording one seed group.
- [rgopls code completion](rgopls-completion.md): PR 175, gofuzzy, the completion marker tests.
- [rgopls completion engine](rgopls-completion-engine.md): golang/completion design, gopls facts, seeds, traps.
- [rgopls completion of unimported packages](rgopls-completion-unimported.md): goimports edits, goimports' go env, gopls facts.
- [rgopls completion of members of unimported packages](rgopls-completion-members.md): unimportedMembers, Want, the stdlib signatures.
