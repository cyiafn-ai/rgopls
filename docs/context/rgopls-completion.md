---
name: rgopls code completion
description: Read before working on textDocument/completion, gofuzzy, or the completion marker tests
---

Thread "Build code completion" (started 2026-12-18 by the coordinator for the owner's "finish building it"). Goal: textDocument/completion and completionItem/resolve as gopls v0.24.0, so the ~73 marker tests that first fail on Completion pass.

Slice 1, PR 175 (branch claude/project-thread-ybg2z7): crate `gofuzzy` (Matcher, SymbolMatcher, best_match = gopls internal/fuzzy) and `gounicode::to_lower` (Go's unicode.ToLower; Rust's to_lowercase differs on U+0130 and on 22 chars of newer Unicode). Recorder `crates/gofuzzy/tools/gofixtures/record.sh` copies gopls's internal/fuzzy from the module cache (Go refuses internal imports from outside). 300k random records equal; Rust 1.2-1.35x faster than Go.
Slice 2 (PR 177): the completion engine and the request; see rgopls-completion-engine.md.
Slice 3: packages the file does not import and their import edits; see rgopls-completion-unimported.md.
Slice 4: members of packages the file does not import (`strings.TL`); see rgopls-completion-members.md. Next: literals (24 refusals in completion/ marker tests), struct field names (6), postfix (2), import paths, comments, package names, completionItem/resolve.
- The "Build remaining smaller LSP features" thread agreed to use gofuzzy's SymbolMatcher for workspace symbols.

Facts:
- gopls completion source is 9,675 lines in internal/golang/completion; fuzzy users: completion.go:450 (c.matcher), keywords, statements, postfix, unimported; workspace_symbol.go.
- Marker runner already supports complete, rank, snippet, acceptcompletion (crates/marker/src/completion.rs).
- Fresh container setup: `GOTOOLCHAIN=go1.27.0 GOBIN=/tmp/gopls-bin go install golang.org/x/tools/gopls@v0.24.0` (about a minute).
- Clippy traps met: `suboptimal_flops` wants mul_add, which rounds unlike Go: split the multiply and add over `let`s. `From<bool>` is not const. One bool param max: use an enum. git commit runs the whole gate through the hook and prints it: redirect the output.
