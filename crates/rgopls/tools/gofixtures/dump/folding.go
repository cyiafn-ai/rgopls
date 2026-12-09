package main

import (
	"bufio"
	"context"
	"fmt"
	"io/fs"
	"math/rand"
	"os"
	"path/filepath"
	"sort"
	"strconv"
	"strings"
	"time"

	"golang.org/x/tools/gopls/internal/cache"
	"golang.org/x/tools/gopls/internal/file"
	"golang.org/x/tools/gopls/internal/golang"
	"golang.org/x/tools/gopls/internal/protocol"
)

// A foldedText is a Go file that no editor and no disk holds: the file
// handle that golang.FoldingRange reads its text from.
type foldedText struct {
	uri protocol.DocumentURI
	src []byte
}

func (t foldedText) URI() protocol.DocumentURI { return t.uri }
func (t foldedText) Identity() file.Identity {
	return file.Identity{URI: t.uri, Hash: file.HashOf(t.src)}
}
func (t foldedText) SameContentsOnDisk() bool    { return false }
func (t foldedText) Version() int32              { return 1 }
func (t foldedText) Content() ([]byte, error)    { return t.src, nil }
func (t foldedText) ModTime() (time.Time, error) { return time.Time{}, nil }
func (t foldedText) String() string              { return t.uri.Path() }

// folded is what golang.FoldingRange answers for the text src: a line
// for an editor that folds any text and a line for one that folds whole
// lines only. A line holds the ranges in gopls's order with a space
// between two, each as startLine:startCharacter-endLine:endCharacter
// and then c for a comment or i for imports. A line is "error" and
// gopls's words where it answers an error, and "panic" where it dies.
func folded(snapshot *cache.Snapshot, src string) string {
	text := foldedText{uri: "file:///f/folded.go", src: []byte(src)}
	lines := make([]string, 2)
	for i, lineOnly := range []bool{false, true} {
		lines[i] = foldedOnce(snapshot, text, lineOnly)
	}
	return strings.Join(lines, "\n")
}

func foldedOnce(snapshot *cache.Snapshot, text foldedText, lineOnly bool) (line string) {
	defer func() {
		if recover() != nil {
			line = "panic"
		}
	}()
	ranges, err := golang.FoldingRange(context.Background(), snapshot, text, lineOnly)
	if err != nil {
		return "error " + err.Error()
	}
	words := make([]string, len(ranges))
	for i, r := range ranges {
		kind := ""
		switch protocol.FoldingRangeKind(r.Kind) {
		case protocol.Comment:
			kind = "c"
		case protocol.Imports:
			kind = "i"
		case "":
		default:
			kind = "?" + r.Kind
		}
		words[i] = fmt.Sprintf("%d:%d-%d:%d%s", *r.StartLine, *r.StartCharacter, *r.EndLine, *r.EndCharacter, kind)
	}
	return strings.Join(words, " ")
}

// foldingCorpus is the Go files of the gopls module below src that are
// not longer than limit, in the order of their paths.
func foldingCorpus(src string, limit int) []string {
	var texts []string
	must(filepath.WalkDir(filepath.Join(src, "internal"), func(path string, entry fs.DirEntry, err error) error {
		must(err)
		if entry.IsDir() || !strings.HasSuffix(path, ".go") || strings.HasPrefix(entry.Name(), "rgopls_") {
			return nil
		}
		text, err := os.ReadFile(path)
		must(err)
		if len(text) <= limit {
			texts = append(texts, string(text))
		}
		return nil
	}))
	sort.Strings(texts)
	return texts
}

// recordFolding writes a record for each seed and for n edited files of
// the gopls module in src: the text, and what gopls folds in it. The
// seeds are followed by 300 edited files that are short.
func recordFolding(out *bufio.Writer, src string, n int) {
	snapshot := cache.RgoplsParsing()
	record := func(text string) {
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(text), strconv.Quote(folded(snapshot, text)))
	}
	for _, seed := range foldingSeeds {
		record(seed)
	}
	short := foldingCorpus(src, 1500)
	rng := rand.New(rand.NewSource(5))
	for range 300 {
		record(foldingEdited(rng, short[rng.Intn(len(short))]))
	}
	if n == 0 {
		return
	}
	corpus := foldingCorpus(src, 60000)
	rng = rand.New(rand.NewSource(6))
	for i := range n {
		if i%2000 == 0 {
			// A snapshot keeps what it parsed.
			snapshot = cache.RgoplsParsing()
		}
		record(foldingEdited(rng, corpus[rng.Intn(len(corpus))]))
	}
}
