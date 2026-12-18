---
name: rgopls executeCommand and command/resolve
description: Read before touching serve/command.rs, serve/fix.rs, or adding a gopls command
---

Lead thread, 2026-12-17. Slice 4 of code actions = PR 174: `workspace/executeCommand` (gopls.apply_fix, gopls.lsp with command/resolve). Marker 140 (+3: extract_variable-70563, extract_variable_all, failedresolve).

Built: `serve/command.rs` (executed, applied, dispatched, resolved), `serve/fix.rs` (args_of, edits, Failed: Worded/Unworded/Unbuilt/Refused, shared with resolve.rs), `Link::ask_detached` (applyEdit waited for whatever becomes of the request; one wait loop `answer_of` in client.rs). lsptypes roots `Args.LSP`, `Args.Source`.

gopls facts:
- ApplyFix order: FileOf, fixer lookup ("no suggested fix function for X"), NarrowestPackageForFile ("no package metadata for file <uri>", also go.mod), RangePos, fixer.
- Last argument decoding into struct{Source} with non-empty source drops it; then "DecodeArgs: expected 1 input arguments, got N JSON arguments".
- Not applied: "edits not applied because of <failureReason>". No edits: null without applyEdit.
- command/resolve echoes compacted args with HTML escaping; interactive commands (dragon_slayer, implement_interface, modify_tags, move_declaration) refused by name.
- canExtractVariable words: astutil.Select gives "invalid selection" for a selection of punctuation only (e.g. the `func` keyword).

Seeds: `executed` (rules), `executedn/x/xa` (every node, ResolveEdits true). Random: source 21 kind 23, `record.sh executed` (~33 min). Random 5,000: 4 differ (2 gopls steps cut short, 1 gopls load cancelled by the next open, 1 d_test gap).
Bench /tmp/cs/bench_exec.py (lost): 0.64 vs 3.06 ms (100 funcs), ~8 vs 32-39 ms (2,000).
Re-record one seed group: `./record.sh nothing` rebuilds dump, then `/tmp/rgopls-record/dump -gopls /tmp/rgopls-record/gopls -sessions=0 -about=GROUP`.
Traps: a break run killed by `timeout` leaves its break in the file (happened twice); run 3-4 breaks per call. Gate's duplicate check caught two near-identical tests and wait loops: merge them.

Next: fill struct/switch, quickfix diagnostics, extract function.
