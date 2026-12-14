package main

import "strings"

// constLines are declarations of the file e.go of the folder defs whose
// values gopls shows at every byte: rune literals (escapes, bytes that
// are no UTF-8, the replacement character, characters without a name or
// with a shared one), whole numbers to bases other than ten (code points
// and not, surrogates, beyond Unicode, too big for 64 bits), strings with
// escape sequences, a raw string with a backslash before a quote and one with a carriage
// return, and expressions with values of every kind.
var constLines = []string{
	`const r1, r2, r3, r4 = 'a', '\n', '\x00', ' '`,
	`const r5, r6, r7 = '世', 'é', '\U0001F600'`,
	`const r8, r9, r10 = '\t', '\377', '\x7f'`,
	`var r11 = '�'`,
	`var r12 = '\xff'`,
	`const r13, r14 = '͸', ''`,
	`const h1, h2, h3, h4 = 0x41, 0X1F600, 0xD800, 0x110000`,
	`const h5, h6, h7, h8, h15, h16 = 0o17, 0b101, 0777, 1_000, 0O17, 0B1`,
	`const h9, h10, h11 = 0x_FF, 0xFFFFFFFFFFFFFFFFFF, 0x0`,
	`const h12, h13, h14 = 0x4e2d, 0xa, 0x20`,
	`const s1 = "a\tb\x41é\U0001F600\377\\\"z"`,
	`const s2 = "plain" + "\a\b\f\v\000"`,
	"const s3 = `raw\\nback\\\"q`",
	"const s4 = `cr\r\nl\\t`",
	`const e1, e2, e3 = -1, 1 << 70, 2.5 * 2`,
	`const e4 = "ab" + "cd" + "0123456789012345678901234567890123456789012345678901234567890123456789"`,
	`const e5, e6, e7, e8 = len("abc"), complex(1, 2), 1.0 / 3, (1 + 2)`,
	`const e9, e10, e11 = 'a' + 1, rune('b'), 1 == 2`,
	`var e12 int = 2.0`,
	`const e13, e14 = 1e3, 1i`,
	`const e15 = "é" + "\xff"`,
}

// defsConsts is the file that holds constLines.
var defsConsts = "package def\n\n" + strings.Join(constLines, "\n") + "\n"

// constAsks are the places of defsConsts after the first `=` of each
// of the lines `lines`, one at each byte.
func constAsks(lines []string) []hoverAsk {
	var asks []hoverAsk
	for _, line := range lines {
		eq := strings.Index(line, "= ")
		for off := eq + 2; off <= len(line); off++ {
			asks = append(asks, hoverAsk{line, off})
		}
	}
	return asks
}

// hoveredConstSeeds are sessions in which an editor asks for the hover
// of constant expressions, in Markdown and in plain text. Each asks
// about a few lines: in a long session gopls logs a refresh of its
// imports with how long it took, which differs from run to run.
func hoveredConstSeeds() [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const e = "defs/e.go"
	with := func(lines []string, formats, options string) []step {
		steps := []step{opened(1, e, "go", 1, defsConsts)}
		for i, ask := range constAsks(lines) {
			steps = append(steps, hoverAt(2+i, e, placeOf(defsConsts, ask.needle, ask.off)))
		}
		return hoverWith(formats, never+options, append(steps, stop)...)
	}
	var seeds [][]step
	for from := 0; from < len(constLines); from += 4 {
		lines := constLines[from:min(from+4, len(constLines))]
		seeds = append(seeds, with(lines, "", ""), with(lines, `["plaintext"]`, `,"hoverKind":"SingleLine"`))
	}
	return seeds
}
