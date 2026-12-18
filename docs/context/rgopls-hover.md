---
name: rgopls hover
description: Read before the next slice of textDocument/hover or before printing a Go node for gopls
---

Lead thread, 2026-12-13. PR 144 (merged, main f1639bc): `gofmt::print_expr`. PR 145 (`feat(rgopls): answer textDocument/hover on a return as gopls does`; merged, main 67a459b; plan doc at rev 344; 33 marker tests pass): slice A1. Rules, proof and break account: `crates/rgopls/src/golang/CLAUDE.md` (Hovers), `serve/CLAUDE.md`.

What is built:
- `golang::hover::of(file, info, selection) -> Hover` (Nothing, Failed, Told(range, Told), Unbuilt(kind)); `Told::text(Detail, markdown)` = gopls's `formatHover`; `serve/hover.rs` writes `{"contents":{"kind","value"},"range"}`.
- `Options::markup()`: first entry of `textDocument.hover.contentFormat`, whatever it says, else `markdown`. `Options` is not `Copy` any more.
- `gofmt::print_bare` = `Fprint` with an empty file set (no node has a line; gopls's `hoverReturnStatement` does this). Recorder header `bare M T I` beside `types`.
- `lookup::place_go(server, params, &[(Kind, refusal)])`: for requests only Go files answer.
- `golang::definition::beside_syntax` is shared: linkname, embed and doc-link lines.
- Answered: `return` (types of results), and null where gopls has nothing (non-name nodes, untyped expressions, literals that say what they are: decimal ints, floats, strings without a backslash).
- Refused by name: package name, imports, directives, doc links, type-switch cases, typed expressions, constants gopls shows, names with an object, assembly/template/go.mod/go.work files, the builtin file.

gopls facts (v0.24.0, `internal/golang/hover.go`):
- Order: builtin file, package of file, RangePos, package name, embed, linkname, doc link, FindByPos, imports (whole spec, name to end of path), then by node: ReturnStmt, CaseClause of a type switch, non-ident Expr (no Types entry: null; constant: `hoverConstantExpr`; else Synopsis = NodeDescription, FullDocumentation = type string), then objectsAt.
- A position at the end of a name is in the name (FindByPos ends are inclusive): ask one byte further for the node around it.
- With mode 0 and tab width 0 Go's printer writes no indentation: a struct over lines comes out as `struct {\naint\n}`.
- JSON of the session escapes `>` as `\u003e`: a refusal test's old text must spell it so.

PR 146 (2026-12-13, `feat(doccomment): write a doc comment as Markdown as gopls does`; merge state in `git log`): `doccomment::Doc::markdown(link_target)` = gopls's `DocCommentToMarkdown` (heading `### `, no id; doc link `https://<target>/<pkg>#<Recv.Name>`); equal to Go on 1.3M random texts and std. Recorder flag `-markdown`, seeds `src/markdown.tsv`. Only 1.36x faster than Go (192 vs 261 ms for all std comments); not profiled.

gopls facts for A2: expression hover has an EMPTY Signature (so SingleLine and NoDocumentation give ""), Synopsis = `astutil.NodeDescription(node)`, FullDocumentation = `types.TypeString(type, FileQualifier)`; with markdown the doc goes through `DocCommentToMarkdown`. `hoverTypeCase` needs method sets, AssignableTo and the scope names of the interface's package; range = clause start to colon+1.

Next slices: A2 = expression hover (Synopsis/FullDocumentation) + type-switch variable (`types.ObjectString` with the file qualifier); then constants (needs Unicode rune names), then objects (`format.Node` for declarations, doc comments, links, sizes). 35 marker tests still fail on hover alone.

Tools and lessons:
- Seeds: `$W/dump -gopls $W/gopls -sessions=0 -about=hovered > crates/rgopls/src/serve/tests/hovered.tsv` (12 s; W=/tmp/rgopls-record, build it with `sh record.sh nothing`). Random: `-sessions=5000` (25 minutes, output at the end, 157 MB).
- A seed file must stay under 1 MB: 27 sessions are 760 kB. Each session carries the whole initialize answer.
- Per-line comparer for a replay: `/tmp/hv/cmp.py` (lost with the container): count per answer line same / refused by name / other, and how many hovers gopls shows against how many are the same. The per-record one hides how much is refused.
- The refusal test with a file opened as `gotmpl` must open d.go as `plaintext` in the seed (as the definition seeds do): another file changes how many messages follow and the harness gives up.
- Gate traps met: `struct_excessive_bools` (a third bool in the printer: use an enum), a test function over 60 lines (split the cases), the file-kind `match` repeated in two requests (duplicate check).
- A verify session used hover as its example of an unbuilt method (`handshake.jsonl`): now `textDocument/completion`.
