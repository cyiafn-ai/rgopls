// Command gofixtures records what gopls's protocol package answers for
// generated texts, offsets, positions, paths, URIs and edits.
//
// Usage, from this directory:
//
//	GOTOOLCHAIN=go1.27.0 GOFLAGS=-mod=mod go run . 400 > /tmp/protocol.tsv
//
// The number is how many texts are generated. Each output line is a kind,
// the input fields and Go's answer, separated by tabs. Texts are in hex.
// An answer that starts with "E " is an error and its message.
package main

import (
	"bufio"
	"encoding/hex"
	"fmt"
	"math/rand"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	"unicode/utf8"

	"golang.org/x/tools/gopls/internal/protocol"
	"golang.org/x/tools/internal/diff"
)

// pieces are what a generated text is made of: one, two, three and four
// byte characters, both line ends, a byte that is not UTF-8, and U+FFFD,
// which is what a decoder returns for such a byte but is valid here.
var pieces = []string{"a", "b", " ", "é", "世", "😀", "\n", "\n", "\r\n", "\r", "\xff", "\xe4\xb8", "\t", "\xef\xbf\xbd"}

func main() {
	count := 0
	if len(os.Args) == 2 {
		count, _ = strconv.Atoi(os.Args[1])
	}
	if count <= 0 {
		fmt.Fprintln(os.Stderr, "usage: gofixtures <number of texts>")
		os.Exit(2)
	}
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	rng := rand.New(rand.NewSource(1))
	for i := range count {
		text := generate(rng, i%24)
		mapper := protocol.NewMapper("file:///t", []byte(text))
		offsets(out, mapper, text)
		positions(out, mapper, text)
		ranges(out, rng, mapper, text)
		edits(out, rng, mapper, text)
		offsetEdits(out, rng, text)
	}
	uris(out, rng)
	parsed(out, rng)
}

func generate(rng *rand.Rand, length int) string {
	var b strings.Builder
	for range length {
		b.WriteString(pieces[rng.Intn(len(pieces))])
	}
	return b.String()
}

func answer(format string, err error, args ...any) string {
	if err != nil {
		return "E " + err.Error()
	}
	return fmt.Sprintf(format, args...)
}

// offsets records OffsetPosition and OffsetLineCol8 for every offset of the
// text and two past its end.
func offsets(out *bufio.Writer, m *protocol.Mapper, text string) {
	src := hex.EncodeToString([]byte(text))
	for offset := 0; offset <= len(text)+2; offset++ {
		pos, err := m.OffsetPosition(offset)
		fmt.Fprintf(out, "O\t%s\t%d\t%s\n", src, offset, answer("%d %d", err, pos.Line, pos.Character))
		if offset <= len(text) {
			line, col := m.OffsetLineCol8(offset)
			fmt.Fprintf(out, "L\t%s\t%d\t%d %d\n", src, offset, line, col)
		}
	}
}

// positions records PositionOffset for a grid of positions that reaches
// past the last line and past the longest line.
func positions(out *bufio.Writer, m *protocol.Mapper, text string) {
	src := hex.EncodeToString([]byte(text))
	lines := strings.Count(text, "\n") + 1
	for line := 0; line <= lines+1; line++ {
		for char := 0; char <= 8; char++ {
			pos := protocol.Position{Line: uint32(line), Character: uint32(char)}
			offset, err := m.PositionOffset(pos)
			fmt.Fprintf(out, "P\t%s\t%d %d\t%s\n", src, line, char, answer("%d", err, offset))
		}
	}
}

// ranges records OffsetRange and RangeOffsets for a few random pairs.
func ranges(out *bufio.Writer, rng *rand.Rand, m *protocol.Mapper, text string) {
	src := hex.EncodeToString([]byte(text))
	for range 4 {
		start, end := rng.Intn(len(text)+3), rng.Intn(len(text)+3)
		r, err := m.OffsetRange(start, end)
		fmt.Fprintf(out, "R\t%s\t%d %d\t%s\n", src, start, end,
			answer("%d %d %d %d", err, r.Start.Line, r.Start.Character, r.End.Line, r.End.Character))
		q := randomRange(rng)
		s, e, err := m.RangeOffsets(q)
		fmt.Fprintf(out, "Q\t%s\t%d %d %d %d\t%s\n", src, q.Start.Line, q.Start.Character, q.End.Line, q.End.Character,
			answer("%d %d", err, s, e))
	}
}

func randomRange(rng *rand.Rand) protocol.Range {
	pos := func() protocol.Position {
		return protocol.Position{Line: uint32(rng.Intn(4)), Character: uint32(rng.Intn(5))}
	}
	return protocol.Range{Start: pos(), End: pos()}
}

// edits records ApplyEdits for a few random lists of text edits.
func edits(out *bufio.Writer, rng *rand.Rand, m *protocol.Mapper, text string) {
	src := hex.EncodeToString([]byte(text))
	for range 3 {
		var list []protocol.TextEdit
		var fields []string
		for range rng.Intn(4) {
			edit := protocol.TextEdit{Range: randomRange(rng), NewText: generate(rng, rng.Intn(3))}
			if rng.Intn(2) == 0 {
				// Most random ranges are reversed; an empty one never is.
				edit.Range.End = edit.Range.Start
			}
			edit.NewText = strings.ToValidUTF8(edit.NewText, "?")
			list = append(list, edit)
			r := edit.Range
			fields = append(fields, fmt.Sprintf("%d %d %d %d %s", r.Start.Line, r.Start.Character, r.End.Line, r.End.Character,
				hex.EncodeToString([]byte(edit.NewText))))
		}
		got, _, err := protocol.ApplyEdits(m, list)
		fmt.Fprintf(out, "A\t%s\t%s\t%s\n", src, strings.Join(fields, ","), answer("%s", err, "= "+hex.EncodeToString(got)))
	}
}

// offsetEdits records diff.Apply for a few random lists of edits given by
// byte offsets, some reversed, some past the end and some at one place.
func offsetEdits(out *bufio.Writer, rng *rand.Rand, text string) {
	src := hex.EncodeToString([]byte(text))
	for range 3 {
		var list []diff.Edit
		var fields []string
		at := 0
		for range rng.Intn(4) {
			edit := diff.Edit{Start: at + rng.Intn(3), New: strings.ToValidUTF8(generate(rng, rng.Intn(3)), "?")}
			edit.End = edit.Start + rng.Intn(3)
			switch rng.Intn(8) {
			case 0:
				edit.Start, edit.End = edit.End, edit.Start
			case 1:
				at = edit.End
			}
			list = append(list, edit)
			fields = append(fields, fmt.Sprintf("%d %d %s", edit.Start, edit.End, hex.EncodeToString([]byte(edit.New))))
		}
		rng.Shuffle(len(list), func(i, j int) {
			list[i], list[j] = list[j], list[i]
			fields[i], fields[j] = fields[j], fields[i]
		})
		got, err := diff.Apply(text, list)
		fmt.Fprintf(out, "D\t%s\t%s\t%s\n", src, strings.Join(fields, ","), answer("%s", err, "= "+hex.EncodeToString([]byte(got))))
	}
}

// pathPieces are what a generated path is made of.
var pathPieces = []string{"/", "/", "a", "b c", ".", "..", "é", "%", "+", "#", "?", "&", ":", "@", "~", "$", "=", ";", ",", "C:", "c:", "x.go", "\\"}

// uris records URIFromPath for generated absolute paths, and the path of
// the result, of a broken copy of it and of a copy with a host.
func uris(out *bufio.Writer, rng *rand.Rand) {
	fmt.Fprintf(out, "U\t\t%s\n", hex.EncodeToString([]byte(protocol.URIFromPath(""))))
	for _, candidate := range []string{"", "http://localhost/a.go", "/a.go"} {
		fmt.Fprintf(out, "F\t%s\t%s\n", hex.EncodeToString([]byte(candidate)), pathOf(candidate))
	}
	for range 3000 {
		var b strings.Builder
		b.WriteString("/")
		for range 1 + rng.Intn(6) {
			b.WriteString(pathPieces[rng.Intn(len(pathPieces))])
		}
		path := b.String()
		if rng.Intn(20) == 0 {
			path = strings.TrimPrefix(path, "/")
		}
		if !strings.HasPrefix(path, "/") && !protocol.IsWindowsDrivePath(path) {
			continue // made absolute from the working directory
		}
		uri := string(protocol.URIFromPath(path))
		fmt.Fprintf(out, "U\t%s\t%s\n", hex.EncodeToString([]byte(path)), hex.EncodeToString([]byte(uri)))
		hosted := "file://localhost" + strings.TrimPrefix(uri, "file://")
		for _, candidate := range []string{uri, breakURI(rng, uri), hosted} {
			fmt.Fprintf(out, "F\t%s\t%s\n", hex.EncodeToString([]byte(candidate)), pathOf(candidate))
		}
	}
}

// breakURI adds one byte to the path of uri. The "file:///" in front stays:
// the Rust side reads no other form.
func breakURI(rng *rand.Rand, uri string) string {
	const alphabet = "%/:?#+ af0G"
	const prefix = len("file:///")
	at := prefix + rng.Intn(len(uri)-prefix+1)
	return uri[:at] + string(alphabet[rng.Intn(len(alphabet))]) + uri[at:]
}

// pathOf is DocumentURI.Path, which panics for a URI it cannot read.
func pathOf(uri string) (result string) {
	defer func() {
		if recover() != nil {
			result = "E"
		}
	}()
	return "= " + hex.EncodeToString([]byte(protocol.DocumentURI(uri).Path()))
}

// uriFronts are what a generated document URI starts with: mostly the
// two forms editors send, and some that are no file URI.
var uriFronts = []string{"file:///", "file:///", "file:///", "file:///", "file://", "file://", "file:/", "FILE:///", "http://", "/"}

// uriPieces are what the rest of a generated document URI is made of:
// path bytes, escapes that are needed and that are not, broken escapes,
// drive letters in both cases, and escaped bytes that are letters in
// Latin-1, which gopls takes for drive letters too.
var uriPieces = []string{
	"/", "/", "/", "a", "b c", "x.go", "é", "世", "+", "#", "?", "&", "=", "@", "~", "$", ";", ",", "\\", "\"", "<", "[", "|", "^",
	"c:", "C:", "z:", "1:", ":", "%", "%4", "%zz", "%G1", "%1g", "%41", "%61", "%2f", "%2F", "%3a", "%3A", "%25", "%20", "%7e", "%c3%a9", "%00",
	"%e9:", "%b5:", "%df:", "%ff:", "%aa:", "%d7:", "%C9:", "%63:", "%43%3a",
}

// parsed records ParseDocumentURI, which reads the URIs an editor sends,
// for a few fixed strings and for generated ones.
func parsed(out *bufio.Writer, rng *rand.Rand) {
	record := func(candidate string) {
		uri, err := protocol.ParseDocumentURI(candidate)
		fmt.Fprintf(out, "S\t%s\t%s\n", hex.EncodeToString([]byte(candidate)), answer("%s", err, "= "+hex.EncodeToString([]byte(uri))))
		// The Rust side takes a path for text, and the URI of no path
		// is that of the working directory.
		if err != nil || uri == "" || !utf8.ValidString(uri.Path()) {
			return
		}
		asked := hex.EncodeToString([]byte(uri))
		// A cleaned path that is not absolute is taken from the working
		// directory.
		if clean := filepath.Clean(uri.Path()); strings.HasPrefix(clean, "/") || protocol.IsWindowsDrivePath(clean) {
			fmt.Fprintf(out, "C\t%s\t= %s\n", asked, hex.EncodeToString([]byte(uri.Clean())))
		}
		fmt.Fprintf(out, "I\t%s\t= %s\n", asked, hex.EncodeToString([]byte(uri.DirPath())))
		fmt.Fprintf(out, "B\t%s\t= %s\n", hex.EncodeToString([]byte(uri.Path())), hex.EncodeToString([]byte(filepath.Base(uri.Path()))))
	}
	for _, candidate := range []string{"", "f", "file:", "file:/", "file://", "file:///", "file:////", "file://c:", "file://c:/", "file:///c:", "file:///c:/", "file:///C:/", "file://localhost/a.go", "untitled:Untitled-1",
		"file:///C:/a/../b", "file:///c:/x//./y/", "file:///C:/../../../x/y", "file:///a/../../b/"} {
		record(candidate)
	}
	// filepath.Base of paths no URI has.
	for _, path := range []string{"", ".", "a", "a/b//", "//a", "///"} {
		fmt.Fprintf(out, "B\t%s\t= %s\n", hex.EncodeToString([]byte(path)), hex.EncodeToString([]byte(filepath.Base(path))))
	}
	for range 6000 {
		var b strings.Builder
		b.WriteString(uriFronts[rng.Intn(len(uriFronts))])
		for range rng.Intn(6) {
			b.WriteString(uriPieces[rng.Intn(len(uriPieces))])
		}
		record(b.String())
	}
}
