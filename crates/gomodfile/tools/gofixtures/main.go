// Command gofixtures records what golang.org/x/mod/modfile makes of many
// go.mod and go.work texts, one tab-separated record per line, for the test
// in src/tests/fixtures.rs to compare with.
//
//	(cd crates/gomodfile/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . \
//	    ../../../../third_party/xmod/modfile/testdata > /tmp/modfile.tsv)
//	GOMODFILE_FIXTURES=/tmp/modfile.tsv cargo test --release -p gomodfile fixtures
//
// The texts are the files under the directory named on the command line,
// the seeds below, and all of those after a few random edits.
//
// A record is the text and Go's answer, each quoted by strconv.Quote. The
// answer is the error and its position, or the syntax tree with every
// position, token and comment, one node per line, and then the formatted
// file. The package does not export its syntax-only parser, so this program
// reaches it by name.
package main

import (
	"bufio"
	"fmt"
	"io/fs"
	"math/rand"
	"os"
	"path/filepath"
	"strconv"
	"strings"
	_ "unsafe"

	"golang.org/x/mod/modfile"
)

//go:linkname parse golang.org/x/mod/modfile.parse
func parse(file string, data []byte) (*modfile.FileSyntax, error)

var seeds = []string{
	"module m\n", "module m", "module \"m\"\n", "module `m`\n", "go 1.27\n\ntoolchain go1.27.0\n",
	"require x v1.2.3 // indirect\n", "require (\n\tx v1.2.3\n\ty v0.0.0-20260101120000-abcdef123456 // indirect\n)\n",
	"require ()\n", "require ( )\n", "require (\n)\n", "require ( ) x\n", "require ( x\n", "require (x)\n", "x ( y\n z ) // c\n",
	"require [v1.0.0, v1.1.0)\n", "retract [v1.0.0, v1.1.0] // why\n", "require a[b]c{d}e,\n",
	"replace x => ../y\n", "replace (\n\tx v1 => y v2\n\n\n\tz => ./z // local\n\n)\n",
	"// a\n\n// b\nmodule m // c\n// d\n\n// e\n",
	"// a\n\n// b\nblock ( // c\n\t// d\n\n\t// e\n\tx // f\n\t// g\n\n\t// h\n) // i\n// j\n\n// k\n",
	"// a\r\r\n", "module m\r\n\r\nrequire x v1\r\n", "x \"a b\" `c d` \"e\\\"f\" \"g\\\\\"\n", "x \"a\\\nb\" y // c\n",
	"x \"abc", "x `abc", "x \"abc\n", "x \"abc\\", "x /* y */\n", "x y/*z\n", "x y//z\n", "x//y\n", "//x", "// x\n//y\n\n\n//z",
	"x (\n", "x (\n\ty\n", "x (\n) y\n", "x (\n)\n)\n", ")\n", "(\n", "( )\n", "(\n)\n", ",\n", "x ( // c\n) // d\n",
	"x (\n\ty // a\n\t// b\n)\n", "x ( // a\n\t// b\n\n\n\t// c\n\ty\n\n\n)\n", "x\n\n\n\ny\n", "\n\n\nx\n", "x y z // a // b\n",
	"x é 世界 \u3001\n", "x \u00a0\n", "x\vy\n", "x \x00\n", "x \x7f\n", "x \xff\xfe\n", "x \U000e0001\n", "x \u0085\n", "x\fy\n",
	"use ./a\nuse (\n\t./b\n\t../c // d\n)\n", "godebug default=go1.21\n", "tool example.com/t\n", "ignore ./node_modules\n",
	"x \"a\\\nb\" y // c\nz ( ) // d\n", "x ( ) y\n", "x ( ) // c\n", "x () ()\n",
	"a // 1\n\"b\\\nc\" // 2\n", "x ( ) y // c\n", "x ( y // c\n", "x // a \t\r\n// b\u00a0\r\n(\n) // c\u3000\n",
	"x // a\u00a0\n", "x // a \t\r\n", "\t x \t y \t\n", "x (\t\n\t)\t\n", "x ( // a\n\ty ( // b\n\t)\n)\n",
}

// plain holds insertions that mostly leave a text well formed, and odd
// holds the ones that mostly do not.
var (
	plain = []string{
		" ", "\t", "\n", "\r", "\r\n", "(", ")", "[", "]", "{", "}", ",", "/", "x", "v1.2.3", "// c", " // c\n", "é", "世",
		"\xff", "\xc2", "=>", "require", "(\n", "\n)", "\n\n", " (", ") ", "()", "( )", " (\n", "\n)\n", "\"a b\"", "`c\\`", "//",
		"\n// d\n", "\n\n\n", " \"e\\\"\" ", "\ufffd",
	}
	odd = []string{
		"\"", "`", "\\", "/*", "*/", "\v", "\f", "\x00", "\x7f", "\u00a0", "\u0085", "\u3000", "\U000e0001", "\\\n", "\u200b", "\u2028",
	}
)

// mutate applies a few random edits to text.
func mutate(random *rand.Rand, text string) string {
	out := []byte(text)
	for range 1 + random.Intn(3) {
		at := random.Intn(len(out) + 1)
		switch random.Intn(4) {
		case 0, 1:
			insert := plain[random.Intn(len(plain))]
			if random.Intn(8) == 0 {
				insert = odd[random.Intn(len(odd))]
			}
			out = append(out[:at:at], append([]byte(insert), out[at:]...)...)
		case 2:
			if at < len(out) {
				out = append(out[:at:at], out[at+1:]...)
			}
		case 3:
			// Move the tail of the text in front of its head.
			out = append(append([]byte{}, out[at:]...), out[:at]...)
		}
	}
	return string(out)
}

func position(p modfile.Position) string {
	return fmt.Sprintf("%d:%d:%d", p.Line, p.LineRune, p.Byte)
}

func tokens(b *strings.Builder, list []string) {
	for _, token := range list {
		fmt.Fprintf(b, " %q", token)
	}
}

func comments(b *strings.Builder, c *modfile.Comments) {
	for _, group := range []struct {
		name string
		list []modfile.Comment
	}{{"before", c.Before}, {"suffix", c.Suffix}, {"after", c.After}} {
		for _, comment := range group.list {
			fmt.Fprintf(b, " %s(%s %t %q)", group.name, position(comment.Start), comment.Suffix, comment.Token)
		}
	}
	b.WriteByte('\n')
}

func line(b *strings.Builder, x *modfile.Line) {
	fmt.Fprintf(b, "line %s %s %t", position(x.Start), position(x.End), x.InBlock)
	tokens(b, x.Token)
	comments(b, &x.Comments)
}

// answer is what the package makes of text.
func answer(text string) string {
	var b strings.Builder
	file, err := parse("go.mod", []byte(text))
	if err != nil {
		list := err.(modfile.ErrorList)
		fmt.Fprintf(&b, "error %d %s %s", len(list), position(list[0].Pos), err)
		return b.String()
	}
	b.WriteString("file " + file.Name)
	comments(&b, &file.Comments)
	for _, stmt := range file.Stmt {
		switch x := stmt.(type) {
		case *modfile.CommentBlock:
			fmt.Fprintf(&b, "comments %s", position(x.Start))
			comments(&b, &x.Comments)
		case *modfile.Line:
			line(&b, x)
		case *modfile.LineBlock:
			fmt.Fprintf(&b, "block %s", position(x.Start))
			tokens(&b, x.Token)
			comments(&b, &x.Comments)
			fmt.Fprintf(&b, "lparen %s", position(x.LParen.Pos))
			comments(&b, &x.LParen.Comments)
			for _, l := range x.Line {
				line(&b, l)
			}
			fmt.Fprintf(&b, "rparen %s", position(x.RParen.Pos))
			comments(&b, &x.RParen.Comments)
		}
		start, end := stmt.Span()
		fmt.Fprintf(&b, "span %s %s\n", position(start), position(end))
	}
	fmt.Fprintf(&b, "format %q", modfile.Format(file))
	return b.String()
}

func main() {
	texts := append([]string{}, seeds...)
	err := filepath.WalkDir(os.Args[1], func(path string, entry fs.DirEntry, err error) error {
		if err != nil || entry.IsDir() {
			return err
		}
		data, err := os.ReadFile(path)
		texts = append(texts, string(data))
		return err
	})
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	random := rand.New(rand.NewSource(1))
	seen := map[string]bool{}
	for _, text := range texts {
		seen[text] = true
	}
	// Most edits start from a text that parses, or nearly every text
	// would stop at an early error.
	var sound []string
	for _, text := range texts {
		if _, err := parse("go.mod", []byte(text)); err == nil {
			sound = append(sound, text)
		}
	}
	for len(texts) < 120000 {
		from := sound
		if random.Intn(6) == 0 {
			from = texts
		}
		made := mutate(random, from[random.Intn(len(from))])
		if seen[made] || len(made) > 600 {
			continue
		}
		seen[made] = true
		texts = append(texts, made)
		if _, err := parse("go.mod", []byte(made)); err == nil {
			sound = append(sound, made)
		}
	}
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	for _, text := range texts {
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(text), strconv.Quote(answer(text)))
	}
}
