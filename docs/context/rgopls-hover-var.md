---
name: rgopls hover on variables
description: Read before the next hover slice (fields, functions, types, doc links) or a change to gotypes Spelling
---

Lead thread, 2026-12-13. PR 148 (merged, main baec5e9): `doccomment::synopsis` = Go's `doc.Synopsis`. PR 150 (`feat(rgopls): answer textDocument/hover on a variable as gopls does`; merged, main d4b9a77; plan doc at rev 349). Rules and break account: `golang/CLAUDE.md` ("Hovers of variables"), `golang/hover/CLAUDE.md`, `serve/CLAUDE.md`.

What is built:
- `gotypes::Spelling` (Qualifier or `Spelling::file(pkg, renamed)`) replaced `file_type_string`; writers take `S: Into<Spelling>` (clippy bans `impl Trait` params). `object_string_as` = object with another type. Type checker thread told.
- `golang/hover/name.rs`: `named(file, info, types, (id, objects), path)`; `Sources` trait (declaring file, for_test, module, GOPRIVATE) implemented by `serve/hover.rs::Around`. `decl.rs` = findDeclInfo + chooseDocComment (the func/type/field/import branches have no caller yet).
- `lookup::in_checked` closure gets `At { server, view, info, held }`.
- `Hover::Told(Range, Box<Told>)` (large_enum_variant).
- Refused: names other than variables, fields, receivers through embedded fields, doc comments with `[`, exported std names (Added-in footer), linksInHover "gopls" with a link.
- Recorder group `hoveredvar` (17 sessions, 880 kB): formats/details, bare import, GOPRIVATE (stand-in env replaced), doc viewer, module with version + replace, test variant.

gopls facts: searchForEnclosing notes only exported named types, through `Unpointer` = Unalias then *Pointer (a defined pointer type is its own receiver, not its element). ResolvedString uses Replace's path and version. Link dropped when GOPRIVATE matches or package ForTest != "". Assignment doc: the comment group must end exactly on the line above and start ≤1 byte from line start, only for a single LHS.

Proof: 5,000 random: 10,135 of 13,437 gopls hovers equal; refused 2,193 other names, 370 fields, 521 package names, 223 imports, 52 type-switch cases, 40 constants. 81 breaks, 66 caught after the new seeds. Speed 0.23 / 1.63 ms (100 funcs), 2.67 / 17.70 (2,000). Marker: hover/issue74361 passes (34 listed; count with `grep -vc '^#' passing.txt`, the file has comment lines).

Lessons: run `cargo clippy -p rgopls --all-targets` early; test runs don't show wildcard_enum_match_arm, excessive_nesting, option_option, string_slice, renamed_function_params. The marker gate test needs Go 1.27 first in PATH.

gopls field facts: signature = ObjectString [+ " // through T1, T2" when the selection index > 1], single_line taken there, then " " + raw tag, then the size line. Link recv = TypeSpec of findDeclInfo whose struct holds the field; nil or unexported falls back to searchForEnclosing over the implicit fields (last exported wins).

Fields, PR 151 (merged, main ee361f3; plan doc rev 352): `hover/field.rs` (implicit path, declaring_type, raw tag, struct fields), `hover/size.rs` (computeSizeOffsetInfo: size, wasted %, Go malloc size class equal to Go for 0..65536, offset; skipped when typeparams.Free.Has). `decl.rs::declared` gives `Declared { doc, field, spec }`. `name.rs`: `Declaring { file, pos, here, for_test, module: Belongs }`, `Belongs { Nothing, Module, Versioned(path, version) }`: a dotless path counts as std only outside a module (benchmark module `m` was refused before). `Sources::sizes()`. Size line only when the field is in the hovered file and hovered at its declaration. Recorder group `hoveredfield` (6 sessions). Proof: 10,507 of 13,437 equal; 28 breaks, 27 caught (survivor: std refusal for fields, no recorded std). Speed 0.25 / 1.97 ms (100 funcs), 3.14 / 19.27 (2,000), peak 22 / 282 MB. 40 marker tests listed (6 new).

Next: functions/types (`format.Node`, methods, promoted fields, IntuitiveMethodSet), constants, type-switch cases, doc links, std footer; 25 hover marker tests still fail.
