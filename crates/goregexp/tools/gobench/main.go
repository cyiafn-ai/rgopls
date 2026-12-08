// Gobench times Go's regexp on the cases of examples/bench.rs and prints
// the same lines, through the Go twin of the stopwatch crate.
//
//	(cd crates/goregexp/tools/gobench && GOTOOLCHAIN=go1.27.0 go run .)
package main

import (
	"bytes"
	"regexp"

	"rgopls.local/stopwatch"
)

const line = "func (s *Server) didOpen(ctx context.Context, params *protocol.DidOpenTextDocumentParams) error {"

var source = []string{
	line,
	"\n",
	"\t// See golang/go#12345 and https://go.dev/issue/12345 for the details.\n",
	"\tif err := s.didModifyFiles(ctx, modifications, FromDidOpen); err != nil {\n",
	"\t\treturn fmt.Errorf(\"could not open %s: %w\", params.TextDocument.URI, err)\n",
}

type benchCase struct {
	name, call, pattern string
}

var onLine = []benchCase{
	{"compile", "compile", `func \((\w+) \*?(\w+)\) (\w+)\(`},
	{"compile/fold", "compile", `(?i)[\x{80}-\x{10FFFF}]`},
	{"compile/unicode", "compile", `(?i)[\p{L}\p{M}\p{N}]+`},
	{"line/literal", "find", "didOpen"},
	{"line/fold", "find", "(?i)DIDOPEN"},
	{"line/groups", "captures", `func \((\w+) \*?(\w+)\) (\w+)\(`},
	{"line/anchored", "find", `^func .*\{$`},
	{"line/word", "find_all", `\bparams\b`},
	{"line/miss", "captures", `(\w+)/([\w-]+)#([0-9]+)`},
	{"line/is_match", "is_match", `\w+\.\w+\(`},
}

var onFile = []benchCase{
	{"file/words", "find_all", `\w+`},
	{"file/issues", "find_all", `(\w+)/([\w-]+)#([0-9]+)`},
	{"file/word", "find_all", `\bparams\b`},
}

var onRandom = []benchCase{
	{"big/easy0", "is_match", "ABCDEFGHIJKLMNOPQRSTUVWXYZ$"},
	{"big/easy0i", "is_match", "(?i)ABCDEFGHIJklmnopqrstuvwxyz$"},
	{"big/easy1", "is_match", "A[AB]B[BC]C[CD]D[DE]E[EF]F[FG]G[GH]H[HI]I[IJ]J$"},
	{"big/medium", "is_match", "[XYZ]ABCDEFGHIJKLMNOPQRSTUVWXYZ$"},
	{"big/hard", "is_match", "[ -~]*ABCDEFGHIJKLMNOPQRSTUVWXYZ$"},
	{"big/hard1", "is_match", "ABCD|CDEF|EFGH|GHIJ|IJKL|KLMN|MNOP|OPQR|QRST|STUV|UVWX|WXYZ"},
	{"big/word", "is_match", `\b\w+ing\b`},
	{"big/words", "find_all", `\w+`},
	{"big/issues", "find_all", `(\w+)/([\w-]+)#([0-9]+)`},
}

var onRuns = []benchCase{
	{"runs/beyond", "find_all", "a*b"},
}

// randomText is the text of Go's regexp benchmarks.
func randomText(n int) []byte {
	text := make([]byte, 0, n)
	var state uint32 = 1
	for index := 1; index <= n; index++ {
		state = state*1103515245 + 12345
		if index%70 == 0 {
			text = append(text, '\n')
		} else {
			text = append(text, byte((state>>16)%(0x7e-0x20)+0x20))
		}
	}
	return text
}

func runsText(n int) []byte {
	text := bytes.Repeat([]byte{'a'}, n)
	for index := 60_000; index <= n; index += 60_000 {
		text[index-1] = 'b'
	}
	return text
}

func sourceText(n int) []byte {
	var text bytes.Buffer
	for text.Len() < n {
		for _, part := range source {
			text.WriteString(part)
		}
	}
	return text.Bytes()[:n]
}

func run(re *regexp.Regexp, c benchCase, haystack []byte) int {
	switch c.call {
	case "compile":
		if _, err := regexp.Compile(c.pattern); err != nil {
			return 0
		}
		return 1
	case "is_match":
		if re.Match(haystack) {
			return 1
		}
		return 0
	case "find":
		if re.FindIndex(haystack) != nil {
			return 1
		}
		return 0
	case "captures":
		return len(re.FindSubmatchIndex(haystack)) / 2
	case "find_all":
		return len(re.FindAllIndex(haystack, -1))
	}
	panic("unknown call " + c.call)
}

func measure(c benchCase, haystack []byte) {
	re := regexp.MustCompile(c.pattern)
	stopwatch.Report(c.name, func() int { return run(re, c, haystack) })
}

func main() {
	file := sourceText(16 << 10)
	random := randomText(1 << 20)
	for _, c := range onLine {
		measure(c, []byte(line))
	}
	for _, c := range onFile {
		measure(c, file)
	}
	for _, c := range onRandom {
		measure(c, random)
	}
	runs := runsText(1 << 20)
	for _, c := range onRuns {
		measure(c, runs)
	}
}
