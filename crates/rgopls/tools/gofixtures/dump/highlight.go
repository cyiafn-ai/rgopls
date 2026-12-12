package main

import (
	"bufio"
	"context"
	"errors"
	"fmt"
	"go/ast"
	"go/token"
	"go/types"
	"math/rand"
	"regexp"
	"sort"
	"strconv"
	"strings"
	"time"

	"golang.org/x/tools/gopls/internal/cache/parsego"
	"golang.org/x/tools/gopls/internal/golang"
	"golang.org/x/tools/gopls/internal/protocol"
)

// A highlightImporter finds no package, so that a file is checked by
// itself whatever it imports.
type highlightImporter struct{}

func (highlightImporter) Import(string) (*types.Package, error) {
	return nil, errors.New("no such package")
}

// highlightChecked is what go/types records of the file as a package
// of its own at go1.27, or nil where the checker panics or does not
// end.
func highlightChecked(fset *token.FileSet, file *ast.File) *types.Info {
	done := make(chan *types.Info, 1)
	go func() {
		defer func() {
			if recover() != nil {
				done <- nil
			}
		}()
		info := &types.Info{
			Types:        map[ast.Expr]types.TypeAndValue{},
			Defs:         map[*ast.Ident]types.Object{},
			Uses:         map[*ast.Ident]types.Object{},
			Implicits:    map[ast.Node]types.Object{},
			Instances:    map[*ast.Ident]types.Instance{},
			Selections:   map[*ast.SelectorExpr]*types.Selection{},
			Scopes:       map[ast.Node]*types.Scope{},
			FileVersions: map[*ast.File]string{},
		}
		conf := types.Config{
			GoVersion: "go1.27",
			Importer:  highlightImporter{},
			Error:     func(error) {},
			Sizes:     types.SizesFor("gc", "amd64"),
		}
		conf.Check("p", fset, []*ast.File{file}, info)
		done <- info
	}()
	select {
	case info := <-done:
		return info
	case <-time.After(5 * time.Second):
		return nil
	}
}

// highlighted is what gopls answers to textDocument/documentHighlight
// for the selection rng of the file pgf: the highlights in the order
// of the text, each as startLine:startCharacter-endLine:endCharacter=kind
// with a space between two, or "error" and gopls's words, or "panic".
func highlighted(info *types.Info, pgf *parsego.File, rng protocol.Range) (line string) {
	defer func() {
		if recover() != nil {
			line = "panic"
		}
	}()
	found, err := golang.RgoplsHighlight(info, pgf, rng)
	if err != nil {
		return "error " + err.Error()
	}
	sort.Slice(found, func(i, j int) bool {
		return protocol.CompareRange(found[i].Range, found[j].Range) < 0
	})
	words := make([]string, len(found))
	for i, one := range found {
		words[i] = fmt.Sprintf("%s=%d", spanned(one.Range), one.Kind)
	}
	return strings.Join(words, " ")
}

var highlightWord = regexp.MustCompile(`[\pL_][\pL\pN_]*|"`)

// highlightSelections are selections in src for an editor to ask
// about: words of the text at their start, inside and at their end, a
// few random bytes, a few short parts, and now and then one that is
// not in the file.
func highlightSelections(rng *rand.Rand, src string, n int) []protocol.Range {
	mapper := protocol.NewMapper("file:///f/h.go", []byte(src))
	var selections []protocol.Range
	part := func(start, end int) {
		from, err := mapper.OffsetPosition(start)
		to, err2 := mapper.OffsetPosition(end)
		if err == nil && err2 == nil {
			selections = append(selections, protocol.Range{Start: from, End: to})
		}
	}
	words := highlightWord.FindAllStringIndex(src, -1)
	for range n {
		if len(words) == 0 {
			break
		}
		word := words[rng.Intn(len(words))]
		at := word[0] + rng.Intn(word[1]-word[0]+1)
		switch rng.Intn(8) {
		case 0:
			part(word[0], word[1])
		case 1:
			part(at, min(len(src), at+1+rng.Intn(6)))
		default:
			part(at, at)
		}
	}
	for range 2 {
		at := rng.Intn(len(src) + 1)
		part(at, at)
	}
	if rng.Intn(4) == 0 {
		lines := uint32(strings.Count(src, "\n"))
		odd := protocol.Position{Line: lines + 1, Character: 0}
		if rng.Intn(2) == 0 {
			odd = protocol.Position{Line: 0, Character: 300}
		}
		selections = append(selections, protocol.Range{Start: odd, End: odd})
	}
	return selections
}

// highlightPieces are what a made-up format is put together from.
// The ones with a backslash are escapes between double quotes and
// plain text between back quotes, which gopls reads as escapes too.
var highlightPieces = []string{
	"%", "%", "%", "d", "s", "v", "x", "q", "[", "]", "[1]", "[2]", "[3]", "[0]", "[12]",
	"*", "*", ".", ".", " ", "-", "+", "#", "0", "1", "2", "9", "%%", "é", "世", "a", ", ",
	`\n`, `\t`, `\\`, `\x80`, `\xff`, `\u00e9`, `\U0001F600`, `\101`, `\q`, `\`, "%d", "%s", "%v",
	"%*d", "%.*f", "%[2]*[1]d", "%[1]d", "%-5.2f", "%+v", "%#x", "[99999999999]", "]",
}

// highlightFormats is a file of calls with made-up formats, for the
// directives that gopls pairs with the arguments.
func highlightFormats(rng *rand.Rand) string {
	var text strings.Builder
	text.WriteString("package p\n\nfunc logf(format string, args ...any) {}\n\n")
	text.WriteString("func logn(n int, format string, args ...any) int { return n }\n\n")
	text.WriteString("func note(n int, s string) {\n")
	operands := []string{"n", "s", "3", "logf", "n + 1", `logn(n, "%d", n)`, "s[0]", `"%s"`}
	for range 3 + rng.Intn(3) {
		var format strings.Builder
		for range 1 + rng.Intn(7) {
			format.WriteString(highlightPieces[rng.Intn(len(highlightPieces))])
		}
		quoted := `"` + format.String() + `"`
		switch rng.Intn(5) {
		case 0:
			quoted = "`" + format.String() + "`"
		case 1:
			breaks := []string{"\n", "\r\n", "\r\n\r\n"}
			quoted = "`" + format.String() + breaks[rng.Intn(3)] + highlightPieces[rng.Intn(len(highlightPieces))] + "`"
		}
		call := "\tlogf(" + quoted
		if rng.Intn(4) == 0 {
			call = "\tlogn(n, " + quoted
		}
		for range rng.Intn(5) {
			call += ", " + operands[rng.Intn(len(operands))]
		}
		text.WriteString(call + ")\n")
	}
	text.WriteString("}\n")
	return text.String()
}

// recordHighlight writes the records of the seeds, of 30 files of
// calls with made-up formats and n/10 more, and of n edited files of
// the gopls module in src: the selections and the text, and
// what gopls answers for each selection when the file is a package of
// its own that imports nothing. A text that Go's checker dies on has
// no record.
func recordHighlight(out *bufio.Writer, src string, n int) {
	rng := rand.New(rand.NewSource(11))
	record := func(text string, every bool) {
		fset := token.NewFileSet()
		pgf, _ := parsego.Parse(context.Background(), fset, "file:///f/h.go", []byte(text), parsego.Full, false)
		info := highlightChecked(fset, pgf.File)
		if info == nil {
			return
		}
		var selections []protocol.Range
		if every {
			mapper := protocol.NewMapper("file:///f/h.go", []byte(text))
			for at := 0; at <= len(text); at++ {
				if from, err := mapper.OffsetPosition(at); err == nil {
					selections = append(selections, protocol.Range{Start: from, End: from})
				}
			}
		}
		selections = append(selections, highlightSelections(rng, text, 12)...)
		asked := make([]string, len(selections))
		answers := make([]string, len(selections))
		for i, at := range selections {
			asked[i] = spanned(at)
			answers[i] = highlighted(info, pgf, at)
		}
		question := strings.Join(asked, " ") + "\n" + text
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(question), strconv.Quote(strings.Join(answers, "\n")))
	}
	for _, seed := range highlightSeeds {
		record(seed, true)
	}
	for _, seed := range append(foldingSeeds, enclosingSeeds...) {
		record(seed, false)
	}
	formats := rand.New(rand.NewSource(13))
	for range 30 + n/10 {
		record(highlightFormats(formats), true)
	}
	short := foldingCorpus(src, 1500)
	edits := rand.New(rand.NewSource(12))
	for range 200 {
		record(enclosingEdited(edits, short[edits.Intn(len(short))]), false)
	}
	if n == 0 {
		return
	}
	corpus := foldingCorpus(src, 30000)
	for range n {
		record(enclosingEdited(edits, corpus[edits.Intn(len(corpus))]), false)
	}
}
