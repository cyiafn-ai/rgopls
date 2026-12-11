// Command gofixtures records the edits of golang.org/x/tools/internal/diff
// for pairs of texts.
//
// Usage, from this directory:
//
//	GOTOOLCHAIN=go1.27.0 GOFLAGS=-mod=mod go run . -seeds > ../../src/diffs.tsv
//	GOTOOLCHAIN=go1.27.0 GOFLAGS=-mod=mod go run . -n 100000 > /tmp/godiff.tsv
//
// Each line is a quoted input, a tab and the quoted answer. The input is
// the text before and the text after in hex, with a space between. The
// answer is the edits of diff.Bytes: for each, its start, its end and its
// new text in hex, the three apart by commas, the edits apart by spaces. The
// texts are the Go files under the marker tests of gopls and copies of
// them with random edits: lines and pieces moved, taken out, doubled or
// changed, some with characters outside ASCII and bytes that are not UTF-8.
package main

import (
	"encoding/hex"
	"flag"
	"fmt"
	"go/format"
	"io/fs"
	"math/rand"
	"os"
	"path/filepath"
	"sort"
	"strings"

	"golang.org/x/tools/internal/diff"
	"golang.org/x/tools/txtar"
)

// pieces are what an edit puts in.
var pieces = []string{
	"\n", " ", "\t", "x", "func f() {}\n", "}", "{", "// note\n", "é", "日本",
	"\xff", "\xe2\x82", "😀", "\r\n", "package p\n", "import \"fmt\"\n",
}

func main() {
	seeds := flag.Bool("seeds", false, "record the small set that the gate compares")
	count := flag.Int("n", 20000, "how many pairs to record")
	root := flag.String("root", "../../../../third_party/gopls/marker/testdata", "the marker tests")
	flag.Parse()
	texts := sources(*root)
	sort.Strings(texts)
	rng := rand.New(rand.NewSource(1))
	out := os.Stdout
	write := func(before, after string) {
		edits := diff.Bytes([]byte(before), []byte(after))
		parts := make([]string, len(edits))
		for i, edit := range edits {
			parts[i] = fmt.Sprintf("%d,%d,%s", edit.Start, edit.End, hex.EncodeToString([]byte(edit.New)))
		}
		input := hex.EncodeToString([]byte(before)) + " " + hex.EncodeToString([]byte(after))
		fmt.Fprintf(out, "%q\t%q\n", input, strings.Join(parts, " "))
	}
	if *seeds {
		for _, pair := range handPicked {
			write(pair[0], pair[1])
		}
		*count = 300
	}
	for i := 0; i < *count; i++ {
		before := texts[rng.Intn(len(texts))]
		if *seeds && len(before) > 1500 {
			before = before[:rng.Intn(1500)]
		}
		var after string
		switch rng.Intn(6) {
		case 4, 5:
			// Short texts of few letters, far apart: the search stops
			// after its 50 steps from each end, and the pieces it found
			// are put together.
			before, after = letters(rng), letters(rng)
			if rng.Intn(2) == 0 {
				after = mutate(rng, before, 30+rng.Intn(80))
			}
		case 0:
			// What gopls diffs most: a file and its gofmt form.
			if formatted, err := format.Source([]byte(mutate(rng, before, 3))); err == nil {
				before = mutate(rng, before, 3)
				after = string(formatted)
			} else {
				after = mutate(rng, before, 1+rng.Intn(5))
			}
		case 1:
			after = mutate(rng, before, 1+rng.Intn(3))
		case 2:
			after = mutate(rng, before, 5+rng.Intn(60))
		default:
			after = mutate(rng, before, 1+rng.Intn(10))
			before = mutate(rng, before, 1+rng.Intn(10))
		}
		write(before, after)
	}
}

// letters is a random text of up to 300 bytes from a small alphabet.
func letters(rng *rand.Rand) string {
	alphabet := []string{"a", "b", "c", "\n", "é", "\xff"}[:2+rng.Intn(5)]
	var b strings.Builder
	for range rng.Intn(300) {
		b.WriteString(alphabet[rng.Intn(len(alphabet))])
	}
	return b.String()
}

// mutate makes count random edits to text.
func mutate(rng *rand.Rand, text string, count int) string {
	for range count {
		if len(text) == 0 {
			text = pieces[rng.Intn(len(pieces))]
			continue
		}
		at := rng.Intn(len(text) + 1)
		end := min(len(text), at+rng.Intn(40))
		switch rng.Intn(6) {
		case 0:
			text = text[:at] + text[end:]
		case 1:
			text = text[:at] + pieces[rng.Intn(len(pieces))] + text[at:]
		case 2:
			text = text[:at] + text[at:end] + text[at:end] + text[end:]
		case 3:
			// Move a line.
			lines := strings.SplitAfter(text, "\n")
			i, j := rng.Intn(len(lines)), rng.Intn(len(lines))
			lines[i], lines[j] = lines[j], lines[i]
			text = strings.Join(lines, "")
		case 4:
			text = text[:at] + strings.Repeat(" ", rng.Intn(8)) + text[at:]
		default:
			to := rng.Intn(len(text) + 1)
			piece := text[at:end]
			rest := text[:at] + text[end:]
			to = min(to, len(rest))
			text = rest[:to] + piece + rest[to:]
		}
	}
	return text
}

// sources reads the Go files of the archives under root.
func sources(root string) []string {
	var texts []string
	filepath.WalkDir(root, func(path string, entry fs.DirEntry, err error) error {
		if err != nil || entry.IsDir() || !strings.HasSuffix(path, ".txt") {
			return nil
		}
		archive, err := txtar.ParseFile(path)
		if err != nil {
			return nil
		}
		for _, file := range archive.Files {
			if strings.HasSuffix(file.Name, ".go") {
				texts = append(texts, string(file.Data))
			}
		}
		return nil
	})
	return texts
}

// handPicked are pairs that a random edit rarely makes.
var handPicked = [][2]string{
	{"", ""},
	{"", "a"},
	{"a", ""},
	{"abc", "abc"},
	{"abc", "axc"},
	{"\xff", "\xff\xff"},
	{"a\xffb", "ab"},
	{"日本語", "日本"},
	{"é\xe2\x82x", "éx"},
	{strings.Repeat("ab", 300), strings.Repeat("ba", 300)},
	{strings.Repeat("a\n", 200), strings.Repeat("b\n", 200)},
	// The search from the end must stop where the one from the start
	// stopped, in both texts.
	{"\na", "aab"},
	{"\nbc", "bb"},
}
