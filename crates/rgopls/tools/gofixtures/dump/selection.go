package main

import (
	"bufio"
	"context"
	"fmt"
	"go/parser"
	"go/token"
	"math/rand"
	"reflect"
	"strconv"
	"strings"

	"golang.org/x/tools/go/ast/astutil"
	"golang.org/x/tools/gopls/internal/cache"
	"golang.org/x/tools/gopls/internal/cache/parsego"
	"golang.org/x/tools/gopls/internal/protocol"
)

// enclosed is what astutil.PathEnclosingInterval answers for the part
// of src from start up to end, both token.Pos of a file of base 1, in
// the tree go/parser makes, mended or not: "exact" or "inexact", then
// each node of the path, innermost first, as its type and its Pos and
// End. It is "panic" where the function dies.
func enclosed(src string, start, end int) (line string) {
	defer func() {
		if recover() != nil {
			line = "panic"
		}
	}()
	fset := token.NewFileSet()
	file, _ := parser.ParseFile(fset, "e.go", src, parsego.Full)
	path, exact := astutil.PathEnclosingInterval(file, token.Pos(start), token.Pos(end))
	words := []string{"inexact"}
	if exact {
		words[0] = "exact"
	}
	for _, node := range path {
		name := reflect.TypeOf(node).Elem().Name()
		words = append(words, fmt.Sprintf("%s:%d-%d", name, node.Pos(), node.End()))
	}
	return strings.Join(words, " ")
}

// selected is what gopls answers to textDocument/selectionRange for
// one position in the text src, a line: the ranges from the innermost
// out, each as startLine:startCharacter-endLine:endCharacter with a
// space between two, or "error" and gopls's words. The loop is that
// of gopls's server.SelectionRange, on the file its snapshot parses.
func selected(snapshot *cache.Snapshot, pgf *parsego.File, at protocol.Position) string {
	pos, err := pgf.PositionPos(at)
	if err != nil {
		return "error " + err.Error()
	}
	path, _ := astutil.PathEnclosingInterval(pgf.File, pos, pos)
	words := make([]string, len(path))
	for i, node := range path {
		rng, err := pgf.NodeRange(node)
		if err != nil {
			// The words name positions of gopls's file set, which
			// differ from run to run.
			return "error unplaced"
		}
		words[i] = fmt.Sprintf("%d:%d-%d:%d", rng.Start.Line, rng.Start.Character, rng.End.Line, rng.End.Character)
	}
	return strings.Join(words, " ")
}

// selectionPositions are positions in src for an editor to ask about:
// at random bytes, at the end, and now and then one that is not in
// the file or that is in the middle of a character.
func selectionPositions(rng *rand.Rand, src string) []protocol.Position {
	mapper := protocol.NewMapper("file:///f/s.go", []byte(src))
	var positions []protocol.Position
	for range 6 {
		at, err := mapper.OffsetPosition(rng.Intn(len(src) + 1))
		if err == nil {
			positions = append(positions, at)
		}
	}
	lines := uint32(strings.Count(src, "\n"))
	odd := []protocol.Position{
		{Line: lines, Character: 0}, {Line: lines + 1, Character: 0}, {Line: lines, Character: 200},
		{Line: 0, Character: 300}, {Line: 0, Character: 0}, {Line: uint32(rng.Intn(int(lines) + 1)), Character: uint32(rng.Intn(40))},
	}
	positions = append(positions, odd[rng.Intn(len(odd))])
	return positions
}

// recordSelection writes the records of the seeds and of n edited
// files of the gopls module in src: for selection.tsv, the positions
// and the text, and what gopls answers for each position, for files
// with or without syntax errors; for enclosing.tsv, ten parts of the file,
// each start:end, and the path that encloses each, for every file.
// what is "selection" or "enclosing".
func recordSelection(out *bufio.Writer, what, src string, n int) {
	snapshot := cache.RgoplsParsing()
	rng := rand.New(rand.NewSource(7))
	record := func(text string) {
		if what == "enclosing" {
			parts := enclosingParts(rng, text)
			asked := make([]string, len(parts))
			answers := make([]string, len(parts))
			for i, part := range parts {
				asked[i] = fmt.Sprintf("%d:%d", part[0], part[1])
				answers[i] = enclosed(text, part[0], part[1])
			}
			question := strings.Join(asked, " ") + "\n" + text
			fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(question), strconv.Quote(strings.Join(answers, "\n")))
			return
		}
		handle := foldedText{uri: "file:///f/selected.go", src: []byte(text)}
		pgf, err := snapshot.ParseGo(context.Background(), handle, parsego.Full)
		if err != nil {
			return
		}
		positions := selectionPositions(rng, text)
		asked := make([]string, len(positions))
		answers := make([]string, len(positions))
		for i, at := range positions {
			asked[i] = fmt.Sprintf("%d:%d", at.Line, at.Character)
			answers[i] = selected(snapshot, pgf, at)
		}
		question := strings.Join(asked, " ") + "\n" + text
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(question), strconv.Quote(strings.Join(answers, "\n")))
	}
	for _, seed := range append(foldingSeeds, enclosingSeeds...) {
		record(seed)
	}
	if what == "enclosing" {
		for _, text := range enclosingEverywhere {
			var asked, answers []string
			for start := 1; start <= len(text)+1; start++ {
				for _, end := range []int{start, start + 5} {
					asked = append(asked, fmt.Sprintf("%d:%d", start, end))
					answers = append(answers, enclosed(text, start, end))
				}
			}
			question := strings.Join(asked, " ") + "\n" + text
			fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(question), strconv.Quote(strings.Join(answers, "\n")))
		}
	}
	short := foldingCorpus(src, 1500)
	edits := rand.New(rand.NewSource(8))
	for range 300 {
		record(enclosingEdited(edits, short[edits.Intn(len(short))]))
	}
	if n == 0 {
		return
	}
	corpus := foldingCorpus(src, 60000)
	for i := range n {
		if i%2000 == 0 {
			snapshot = cache.RgoplsParsing()
		}
		record(enclosingEdited(edits, corpus[edits.Intn(len(corpus))]))
	}
}

// enclosingEdited is a file after the edits of foldingEdited, and in
// one of three cases one more that likely breaks it, so that the tree
// has nodes without places.
func enclosingEdited(rng *rand.Rand, text string) string {
	text = foldingEdited(rng, text)
	if rng.Intn(3) == 0 {
		text = foldingBreak(rng, text)
	}
	return text
}

// enclosingParts are parts of text to ask about, as token.Pos of a
// file of base 1: empty ones, short ones, long ones, ones the wrong
// way round and ones outside the file.
func enclosingParts(rng *rand.Rand, text string) [][2]int {
	size := len(text) + 1
	var parts [][2]int
	for range 4 {
		start := 1 + rng.Intn(size)
		parts = append(parts, [2]int{start, start})
	}
	for range 3 {
		start := 1 + rng.Intn(size)
		parts = append(parts, [2]int{start, start + rng.Intn(30)})
	}
	start := 1 + rng.Intn(size)
	parts = append(parts, [2]int{start, start + rng.Intn(size)})
	end := 1 + rng.Intn(size)
	parts = append(parts, [2]int{end + rng.Intn(10), end})
	odd := [][2]int{{0, 0}, {0, 1}, {size, size}, {size + 3, size + 9}, {1, size}, {0, size + 5}}
	parts = append(parts, odd[rng.Intn(len(odd))])
	return parts
}
