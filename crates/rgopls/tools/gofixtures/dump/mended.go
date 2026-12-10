package main

import (
	"bufio"
	"context"
	"fmt"
	"go/ast"
	"go/token"
	"math/rand"
	"reflect"
	"strconv"
	"strings"

	"golang.org/x/tools/gopls/internal/cache/parsego"
)

// mended is what gopls's parsego.Parse makes of src in its Full mode: a
// line with the fixes it made, by number, a line with the text it ended
// with or "-" where it added nothing, quoted, and then each node of the
// tree from the file down, in the order of ast.Inspect, as its type and
// its Pos and End, an identifier with its name.
func mended(src string) string {
	fset := token.NewFileSet()
	pgf, fixes := parsego.Parse(context.Background(), fset, "file:///f/m.go", []byte(src), parsego.Full, false)
	numbers := make([]string, len(fixes))
	for i, fix := range fixes {
		numbers[i] = strconv.Itoa(int(fix))
	}
	text := "-"
	if string(pgf.Src) != src {
		text = strconv.Quote(string(pgf.Src))
	}
	lines := []string{"fixes " + strings.Join(numbers, " "), text}
	base := token.Pos(pgf.Tok.Base()) - 1
	ast.Inspect(pgf.File, func(node ast.Node) bool {
		if node == nil {
			return false
		}
		name := reflect.TypeOf(node).Elem().Name()
		line := fmt.Sprintf("%s %d-%d", name, relative(node.Pos(), base), relative(node.End(), base))
		if ident, ok := node.(*ast.Ident); ok {
			line += " " + ident.Name
		}
		lines = append(lines, line)
		return true
	})
	return strings.Join(lines, "\n")
}

// relative is pos as a token.Pos of a file of base 1, or 0 for none.
func relative(pos, base token.Pos) int {
	if !pos.IsValid() {
		return 0
	}
	return int(pos - base)
}

// mendBreaks are pieces of a statement that gopls mends: one for each
// of its fixes and a few that it cannot mend.
var mendBreaks = []string{
	"if x", "if x.", "if x.y", "if x := f()", "if x := 0", "for i := 0; i < n", "for i := range",
	"for x", "for i := 0", "switch x", "switch x := f()", "switch {\ndef", "switch {\n", "select {\n",
	"switch x.(type) {\n", "defer x.", "defer x.y", "go x.", "go f", "defer func() { x. }",
	"defer x.\ny := 1", "go x.y.\n", "x.", "x.var", "x.func", "x.y.", "a := []int", "a := [...]int",
	"[]int", "b := []", "x := []a.", "x.\n}", "if a &&\nb", "if x // c", "if x /* c */",
	"defer", "go", "x.if", "if f(x.", "for {", "if x {", "x = [", "defer x.()",
}

// mendBroken is text with one of mendBreaks put at the start of a
// random line, and now and then the text cut after it.
func mendBroken(rng *rand.Rand, text string) string {
	starts := []int{0}
	for i, b := range text {
		if b == '\n' {
			starts = append(starts, i+1)
		}
	}
	at := starts[rng.Intn(len(starts))]
	piece := mendBreaks[rng.Intn(len(mendBreaks))]
	switch rng.Intn(4) {
	case 0:
		return text[:at] + piece
	case 1:
		return text[:at] + piece + "\n}\n" + text[at:]
	default:
		return text[:at] + piece + "\n" + text[at:]
	}
}

// mendSeeds are files that each fix of gopls changes, and files whose
// change it refuses.
var mendSeeds = []string{
	"package p\n\nfunc _() {\n\tif x\n}\n",
	"package p\n\nfunc _() {\n\tif x // c\n\ty()\n}\n",
	"package p\n\nfunc _() {\n\tfor i := 0; i < n\n}\n",
	"package p\n\nfunc _() {\n\tx.\n}\n\nvar x struct{ i int }\n",
	"package p\n\nfunc _() {\n\tdefer x.\n\ty := 1\n}\n",
	"package p\n\nfunc _() {\n\tgo func() { x. }()\n}\n",
	"package p\n\nfunc _() {\n\tgo x.\n}\n",
	"package p\n\nfunc _() {\n\ta := []int\n}\n",
	"package p\n\nfunc _() {\n\t[]\n}\n",
	"package p\n\nfunc _() {\n\tif x := 0 {\n\t}\n}\n",
	"package p\n\nfunc _() {\n\tfor i := 0 {\n\t}\n}\n",
	"package p\n\nfunc _() {\n\tswitch x := f() {\n\t}\n}\n",
	"package p\n\nfunc _() {\n\tfoo.var\n}\n",
	"package p\n\nfunc _() {\n\tswitch {\n\tdef\n\t}\n}\n",
	"package p\n\nfunc _() {\n\tselect {\n\t}\n\tx()\n}\n",
	"package p\n\nfunc _() {\n\tif a &&\n\t\tb\n}\n",
	"package p\n\nfunc _() {\n\tif x\n\tif y\n\tif z\n\tif a\n\tif b\n\tif c\n\tif d\n\tif e\n\tif f\n\tif g\n\tif h\n}\n",
	"package p\n\nfunc _() {\n\tdefer a.\n\tdefer b.\n\tgo c.\n}\n",
	"",
	"package p\nfunc _() { x := [...]int }",
	"package p\nfunc _() {\n\tdefer x.y(\n}\n",
	"package p\nfunc _() {\n\tdefer x\n}\n",
	"package p\nfunc _() {\n\tif x := f(\n}\n",
	// The bad expression ends one byte past the end of the file.
	"package p\nfunc _() {\n\tfor _, t := ran(ge ts {\n\t\tg()\n\t}\n}",
	// Files that random edits of gopls's source broke, cut down to what
	// still tells a deliberate break of the port from gopls.
	"package golang\nimport (\n)\nfunc TestParseQuery(t *testing.T) {\n\ttests := []struct {\n\t}\n\tfor _, test := ran(ge tests {",
	"package nonewvars\nfunc x(\n) {\nif f(x.\n\t_, z := 3, 100 // want \"no new variables on left side of :=\"",
	"package completion\r\nconst (\r\n)\r\nfunc (c *completer) wantLabelCompletion() labelType {\r\n e.g. \"break Lo<>\".\r\n\t}\r",
	"package server\nimport (\n)\nfunc TestAcquireFileLock(t *testing.T) {\n\tdefer func() {\n\t\t\t\tr()\nif x {",
	"package cmd\ntype headlessMCP struct {\n}\nfunc (m *headlessMCP) DetailedHelp(f *flag.FlagSet) {\n\tfmt.Fprint(f.Output(), `\n`)\n\tgo func() {\n\t\t\tselect {\n\t\t\tcase <-stop:\n\t\t\t\t\t\tChanges: q,\n\t\t}\n\t}()\n\terrHandler := func(err error) {",
	"package completion\nconst (\n)\nfunc (c *completer) addKeywordCompletions() {\n\tfor i, n := rang(e path {\n\t\t\treturn true\n\treturn false\n}\n\tfor _, kw := range kws {\n\t\tif seen[kw] {\n\t\t\tcontinue\n\t\tif matchScore := c.matcher.Score(kw); matchScore > 0 {\n\t\t\tc.items = append(c.items, CompletionItem{\n\t\t\t})\n\t\t}\n\t}",
	"package server\nimport (\n)\nfunc TestAcquireFileLock(t *testing.T) {\n\tdefer func() {\nswitch x := f()\n\t}()\n\tvar wg sync.WaitGroup",
	"package nonewvars\r\nfunc x() {\r\nswitch x.(type) {\n\tlog.Println(z)\r\n}\r",
	"package fillreturns\nfunc hello[T any]() int {\nselect {\n\treturn\n}",
}

// recordMended writes a record for each of mendSeeds and for n edited
// files of the gopls module in src, after 300 short ones: the text, and
// what gopls's parse makes of it.
func recordMended(out *bufio.Writer, src string, n int) {
	record := func(text string) {
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(text), strconv.Quote(mended(text)))
	}
	for _, seed := range mendSeeds {
		record(seed)
	}
	edits := rand.New(rand.NewSource(9))
	short := foldingCorpus(src, 1500)
	for range 300 {
		record(mendBroken(edits, foldingEdited(edits, short[edits.Intn(len(short))])))
	}
	if n == 0 {
		return
	}
	corpus := foldingCorpus(src, 30000)
	for range n {
		record(mendBroken(edits, foldingEdited(edits, corpus[edits.Intn(len(corpus))])))
	}
}
