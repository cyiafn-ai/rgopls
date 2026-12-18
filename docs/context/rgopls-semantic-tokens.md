---
name: rgopls semantic tokens
description: Read before touching golang/semtok, serve/semantic.rs or the tokened recorder
---

Thread "Build remaining smaller LSP features", 2026-12-18.

Built: `textDocument/semanticTokens/full` and `/range`
(`serve/semantic.rs`, `golang/semtok/`), a port of gopls
`golang/semtok.go` and `protocol/semtok.Encode`. `Options` keeps the
editor's token kinds and modifiers as bits; the settings
`semanticTokenTypes`, `semanticTokenModifiers`, `noSemanticString`
and `noSemanticNumber` clear bits at request time.

gopls facts:
- `resultId` is `time.Now().String()`; the recorder and the replay
  write `$TIME` for it (`untimed` in both).
- `unkIdent` tests `is[ast.TypeSwitchStmt]` by value, so a name in a
  case clause without an object is always a variable.
- Over 100,000 bytes asked is an error, so a full request on a file
  of 2,000 functions fails in both servers.
- Package `unsafe`'s file gets tokens in gopls; rgopls does not check
  that package and refuses.

Proof: all 9 marker token tests pass. Seeds `tokened` and `tokenedt`
(26 sessions) equal gopls but the unsafe refusal. Break round (debug
build, 4 s a break, `/tmp/brk/semtok.py`, lost with the container):
36 breaks, 21 caught, 6 no compile, 9 survived; the seed text
`tokenedUnknown` (unresolved names in every `unkIdent` place, link
definitions) covers 5, the other 4 change no answer.
Random group `tokened` (source 24, kind 26; the proof below ran as
source 23 before completion took that number; `definedSession` with
`tokensMethod`): 5,000 sessions, 72,289 answers equal gopls or refused
by name, after two fixes they found:
- gopls sorts tokens with `slices.SortFunc`, which is unstable; a
  repaired file (`func (n Named) Hel"s"lo()`) starts two tokens at
  one place, so `encode` sorts with `gosort`.
- Go expands an instance when the walk asks for its underlying type
  (`type Twin = Pair[int, int]` gets `struct`); rgopls's store is
  read-only in a request, so the walk runs inside `gotypes::settled`
  with the view's store.
The random recording takes about 36 minutes on 4 cores: run it with
the dump binary directly in the background with a 2 h limit (the
default 30 min limit killed it once). Replay and diff take 4 minutes.

Speed (three runs, keystroke then full tokens of a file of 100 types
with methods): 3.6 ms against gopls 10.7. At 2,000 types both answer
the too-large error, 22.5 against 105.4 (the check of the package).

Next in this thread: workspace symbols (use `gofuzzy`), inlay hints,
MCP mode.
