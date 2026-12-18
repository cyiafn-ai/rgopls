---
name: golist toolchain line and GOTOOLCHAIN
description: Read before changing Toolchain::switches, gomod::select, drops_toolchain, or the server's GOTOOLCHAIN handling
---

Thread "Finish native go list edge cases", 2026-12-10, PR 112. Decisions mine, not confirmed by the owner. Go facts in `crates/golist/CLAUDE.md` "The toolchain line".

- `Toolchain { goroot, version, switches }`. `switches` = GOTOOLCHAIN is `auto`, `path`, or `<this>+auto|+path`. Unset means `auto` (GOROOT/go.env). A GOTOOLCHAIN naming another toolchain must not reach golist: the server runs go. The bench example computes it from the env.
- gopls sets no GOTOOLCHAIN, so most users switch: a `toolchain go1.27.4` line is then still left to go (cli, traefik in the survey). The gain is for users with `local`, plus a fix: a go.work go line newer than local was answered WorkStops even when go would switch.
- `gomod::select` = Go's `toolchain.Select`, run on the raw bytes before parsing (go.work if used, else go.mod): newer go/toolchain -> NewerGo, unnamed toolchain -> Directive("toolchain").
- A toolchain line go.mod may not keep (`default`, == go line, < 1.21) is dirty at commit, not at read: `Alone::drops_toolchain` -> `Mains::needs_change`. FilesStop comes first.
- Found by recordings: in a workspace `used_twice` yields Stops when the read graph has `Trouble::TooNew`; recorder `isAsked` also flags a non-full LEFT replace version.
- Old recordings (rv*, fix*) now differ only where the old recorder predicted declines for toolchain lines; new recordings 1501-1506 (89,999) equal.
