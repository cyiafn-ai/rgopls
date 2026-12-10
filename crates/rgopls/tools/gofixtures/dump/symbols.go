package main

import (
	"bufio"
	"context"
	"fmt"
	"math/rand"
	"strconv"
	"strings"

	"golang.org/x/tools/gopls/internal/cache"
	"golang.org/x/tools/gopls/internal/golang"
	"golang.org/x/tools/gopls/internal/protocol"
)

// symbolled is what gopls's golang.DocumentSymbols answers for the text
// src: a line for each symbol, children after their parent, each as
// dots for its depth, its kind as a number, its name and detail quoted,
// and its range and selection range. It is "error" and gopls's words
// where the function fails, and "panic" where it dies.
func symbolled(snapshot *cache.Snapshot, src string) (out string) {
	defer func() {
		if recover() != nil {
			out = "panic"
		}
	}()
	text := foldedText{uri: "file:///f/symbols.go", src: []byte(src)}
	symbols, err := golang.DocumentSymbols(context.Background(), snapshot, text)
	if err != nil {
		return "error " + err.Error()
	}
	var lines []string
	var write func(depth int, symbols []protocol.DocumentSymbol)
	write = func(depth int, symbols []protocol.DocumentSymbol) {
		for _, s := range symbols {
			lines = append(lines, fmt.Sprintf("%s%d %s %s %s %s", strings.Repeat(".", depth), s.Kind,
				strconv.Quote(s.Name), strconv.Quote(s.Detail), spanned(s.Range), spanned(s.SelectionRange)))
			write(depth+1, s.Children)
		}
	}
	write(0, symbols)
	return strings.Join(lines, "\n")
}

// spanned is r as startLine:startCharacter-endLine:endCharacter.
func spanned(r protocol.Range) string {
	return fmt.Sprintf("%d:%d-%d:%d", r.Start.Line, r.Start.Character, r.End.Line, r.End.Character)
}

// symbolSeeds are files with each kind of symbol gopls makes, and with
// the names and places it leaves out.
var symbolSeeds = []string{
	"package p\n\nfunc F(a, b int, c ...string) (err error) { return }\n\nfunc _() {}\n\nfunc (T) M() {}\n\nfunc (t *T) N() {}\n\nfunc (g G[K, V]) O() {}\n\nfunc () P() {}\n",
	"package p\n\nvar a, _, b = 1, 2, 3\n\nconst (\n\tc = iota\n\t_\n\td\n)\n\nvar e struct{ x, y int }\n\nvar f interface{}\n\nvar g []map[string]*T\n",
	"package p\n\ntype _ int\n\ntype A = B\n\ntype G[T any, U comparable] struct{}\n\ntype F func(int) (string, error)\n\ntype C chan<- struct{ x int }\n",
	"package p\n\ntype S struct {\n\tA, B int `json:\"a\"`\n\t*pkg.E\n\tpkg.F[int]\n\tH[int, string]\n\t*K\n\tinner struct {\n\t\tdeep struct{ x int }\n\t\ty    string\n\t}\n\t_ int\n}\n",
	"package p\n\ntype I interface {\n\tM(x int) error\n\tfmt.Stringer\n\t~int | string\n\tJ[int]\n\tN()\n}\n\ntype E interface{}\n\ntype F struct{}\n",
	"package p\n\nimport \"fmt\"\n\nvar x = fmt.Sprint\n\nfunc main() {\n\ttype local int\n\tvar y = 1\n}\n",
	"package p\r\n\r\ntype été struct {\r\n\t\U0001F600x int\r\n}\r\n\r\nfunc (é *été) Mé() {}\r\n",
	"package p\n\nfunc F() {\n\tif x\n}\n\ntype T struct {\n\tA int\n",
	"package p\n\nvar (\n\ta int =\n)\n\nfunc (x) {}\n\ntype\n",
	"package p\n\ntype T struct { a struct { b struct { c struct { d int } } } }\n\ntype U interface { V(struct{ w int }) }\n",
	"package p\n\nfunc (a, b T) M() {}\n\nfunc (T, U) N() {}\n\nfunc (* T) O() {}\n\nfunc (t T[]) P() {}\n",
	"",
	"package p",
	"package p\n\nvar x, y = f()\n\nconst z int = 1\n\nvar w *struct{ a int }\n\nvar v func(struct{ b int })\n",
}

// recordSymbols writes a record for each seed, for each folding seed
// and for n edited files of the gopls module in src, after 300 short
// ones: the text, and the symbols gopls finds in it. Half of the edited
// files also get a likely syntax error.
func recordSymbols(out *bufio.Writer, src string, n int) {
	snapshot := cache.RgoplsParsing()
	record := func(text string) {
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(text), strconv.Quote(symbolled(snapshot, text)))
	}
	for _, seed := range symbolSeeds {
		record(seed)
	}
	for _, seed := range foldingSeeds {
		record(seed)
	}
	edit := func(rng *rand.Rand, text string) string {
		text = foldingEdited(rng, text)
		if rng.Intn(2) == 0 {
			text = mendBroken(rng, text)
		}
		return text
	}
	short := foldingCorpus(src, 1500)
	rng := rand.New(rand.NewSource(11))
	for range 300 {
		record(edit(rng, short[rng.Intn(len(short))]))
	}
	if n == 0 {
		return
	}
	corpus := foldingCorpus(src, 30000)
	for i := range n {
		if i%2000 == 0 {
			// A snapshot keeps what it parsed.
			snapshot = cache.RgoplsParsing()
		}
		record(edit(rng, corpus[rng.Intn(len(corpus))]))
	}
}
