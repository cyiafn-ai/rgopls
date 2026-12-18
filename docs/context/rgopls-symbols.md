---
name: rgopls document symbols
description: Read before touching golang::symbols, serve/symbols.rs, or the symbols/symbolled recorder groups
---

Lead thread, PR 115 (branch `claude/project-thread-gv7bvi`; merge state in port-progress.md). Rules in `crates/rgopls/src/golang/symbols/CLAUDE.md` and `serve/CLAUDE.md` ("Questions about a file"); this note keeps what is not there.

gopls facts (v0.24.0):
- `server.DocumentSymbol`: FileOf error is the answer; Tmpl goes to `template.DocumentSymbols`, Go to `golang.DocumentSymbols`, other kinds `null`. A failure of either is logged `DocumentSymbols failed: <err>` (type 1) and answered `null`. Go's read error is wrapped `getting file for DocumentSymbols: `; the template's is not.
- A template with no `{{` (or empty) has no symbols: `[]`. With an action rgopls refuses (template parser not ported).
- Hierarchical support defaults to true before `initialize` (`Ability::HierarchicalSymbols`, bit 64).
- The flat answer's URI is the one gopls writes back after parsing (`protocol::parse_document_uri`); a seed asks `fold/%66.go` for this.

Code: `lookup::read_go` now returns `Read::Unread(String)` on a read failure; folding and selection map it to code 0 error as before.

Recorder: group `symbols` (`dump/symbols.go`, 14 seeds, then folding seeds, 300 edited files with rng 11, then corpus; `record.sh symbols`), session group `symbolled` (`dump/symbolled.go`, kind 10, rand source 8; `record.sh symbolled`, 16 minutes). To record only one session seed group: `record.sh nothing` builds the dump (prints usage), then `/tmp/rgopls-record/dump -gopls /tmp/rgopls-record/gopls -sessions=0 -about=<group>`.

Proof (2026-12-10): 30,400 files, 5,009 sessions equal. Breaks: file 14 of 18 (survivors change no recorded answer), server 9 of 9.

Bench lesson: the Python client spent about 6 ms decoding a 458 kB answer, half of the measured time. `/tmp/sb/bench.py` skips decoding answers over 20 kB. Result: 2,000 functions 3.7 ms against 10.2, 100 functions 0.26 against 1.62.
