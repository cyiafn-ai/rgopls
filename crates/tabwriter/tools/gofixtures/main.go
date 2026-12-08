// Command gofixtures records what text/tabwriter writes for many texts
// and layouts, one tab-separated record per line, for the tests in
// src/tests.rs to compare with.
//
//	cd crates/tabwriter/tools/gofixtures
//	GOTOOLCHAIN=go1.27.0 go run . -seeds > ../../src/seeds.tsv
//	GOTOOLCHAIN=go1.27.0 go run . > /tmp/tabwriter.tsv
//	TABWRITER_FIXTURES=/tmp/tabwriter.tsv cargo test --release -p tabwriter fixtures
//
// A record is an input and Go's output, each quoted by strconv.Quote. An
// input is a line with minwidth, tabwidth, padding, the padding byte and
// the flags as numbers, and then the text. The output is quoted twice,
// because it need not be UTF-8 and the test answers with a string.
//
// With -seeds the inputs are the cases of Go's own test, read from
// tabwriter_test.go in GOROOT, and then the first few hundred of the
// random texts. Without it they are -n texts put together at random from
// the bytes that mean something to the writer, each with a random layout.
package main

import (
	"bufio"
	"bytes"
	"flag"
	"fmt"
	"go/ast"
	"go/parser"
	"go/token"
	"math/rand"
	"os"
	"path/filepath"
	"runtime"
	"strconv"
	"text/tabwriter"
)

type layout struct {
	minwidth, tabwidth, padding int
	padchar                     byte
	flags                       uint
}

func format(l layout, src string) (out string) {
	defer func() {
		if r := recover(); r != nil {
			out = fmt.Sprint("PANIC: ", r)
		}
	}()
	var buf bytes.Buffer
	w := tabwriter.NewWriter(&buf, l.minwidth, l.tabwidth, l.padding, l.padchar, l.flags)
	w.Write([]byte(src))
	w.Flush()
	return buf.String()
}

func record(out *bufio.Writer, l layout, src string) {
	input := fmt.Sprintf("%d %d %d %d %d\n%s", l.minwidth, l.tabwidth, l.padding, l.padchar, l.flags, src)
	fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(input), strconv.Quote(strconv.Quote(format(l, src))))
}

var flagNames = map[string]uint{
	"FilterHTML":          tabwriter.FilterHTML,
	"StripEscape":         tabwriter.StripEscape,
	"AlignRight":          tabwriter.AlignRight,
	"DiscardEmptyColumns": tabwriter.DiscardEmptyColumns,
	"TabIndent":           tabwriter.TabIndent,
	"Debug":               tabwriter.Debug,
}

// number is the value of an integer, character or flag expression of
// Go's test table.
func number(x ast.Expr) uint {
	switch x := x.(type) {
	case *ast.BasicLit:
		if x.Kind == token.CHAR {
			r, _, _, err := strconv.UnquoteChar(x.Value[1:len(x.Value)-1], '\'')
			check(err)
			return uint(r)
		}
		n, err := strconv.ParseUint(x.Value, 0, 32)
		check(err)
		return uint(n)
	case *ast.Ident:
		n, ok := flagNames[x.Name]
		if !ok {
			check(fmt.Errorf("unknown name %s", x.Name))
		}
		return n
	case *ast.BinaryExpr:
		if x.Op == token.OR {
			return number(x.X) | number(x.Y)
		}
	}
	check(fmt.Errorf("unknown number %T", x))
	return 0
}

// text is the value of a string expression of Go's test table.
func text(x ast.Expr) string {
	switch x := x.(type) {
	case *ast.BasicLit:
		s, err := strconv.Unquote(x.Value)
		check(err)
		return s
	case *ast.BinaryExpr:
		if x.Op == token.ADD {
			return text(x.X) + text(x.Y)
		}
	}
	check(fmt.Errorf("unknown string %T", x))
	return ""
}

func check(err error) {
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}

// seeds writes a record for each case of the table in Go's test, and
// stops if text/tabwriter does not write what the table expects.
func seeds(out *bufio.Writer) {
	name := filepath.Join(runtime.GOROOT(), "src", "text", "tabwriter", "tabwriter_test.go")
	file, err := parser.ParseFile(token.NewFileSet(), name, nil, 0)
	check(err)
	count := 0
	ast.Inspect(file, func(n ast.Node) bool {
		spec, ok := n.(*ast.ValueSpec)
		if !ok || spec.Names[0].Name != "tests" {
			return true
		}
		for _, elt := range spec.Values[0].(*ast.CompositeLit).Elts {
			f := elt.(*ast.CompositeLit).Elts
			l := layout{int(number(f[1])), int(number(f[2])), int(number(f[3])), byte(number(f[4])), number(f[5])}
			src, want := text(f[6]), text(f[7])
			if got := format(l, src); got != want {
				check(fmt.Errorf("case %s: got %q, want %q", text(f[0]), got, want))
			}
			record(out, l, src)
			count++
		}
		return false
	})
	if count < 50 {
		check(fmt.Errorf("only %d cases in %s", count, name))
	}
}

// sample is how many random texts follow the cases of Go's test in the
// file the gate compares on. Go's table alone lets through a third of the
// one-line mistakes tried on the writer.
const sample = 400

var pieces = []string{
	"\t", "\t", "\t", "\v", "\v", "\n", "\n", "\n", "\f", "\xff", "\xff", "<", ">", "&", ";",
	"a", "bb", "ccc", "dddd", "eeeeeeeeeeee", " ", "  ", "é", "本", "\xc3", "\xe6\x9c", "0", "|",
}

func random(r *rand.Rand) (layout, string) {
	padchars := []byte{' ', ' ', '.', '\t', '\t', '-'}
	l := layout{
		minwidth: r.Intn(12),
		tabwidth: r.Intn(10),
		padding:  r.Intn(4),
		padchar:  padchars[r.Intn(len(padchars))],
		flags:    uint(r.Intn(64)),
	}
	if r.Intn(3) == 0 {
		// The layout gofmt uses.
		l = layout{0, 8, 1, ' ', tabwriter.DiscardEmptyColumns | tabwriter.TabIndent}
	}
	var src []byte
	for range r.Intn(40) {
		src = append(src, pieces[r.Intn(len(pieces))]...)
	}
	return l, string(src)
}

func main() {
	onlySeeds := flag.Bool("seeds", false, "record the cases of Go's own test")
	n := flag.Int("n", 200000, "how many random texts to record")
	seed := flag.Int64("seed", 1, "the seed of the random texts")
	flag.Parse()
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	r := rand.New(rand.NewSource(*seed))
	if *onlySeeds {
		seeds(out)
		*n = sample
	}
	for range *n {
		l, src := random(r)
		record(out, l, src)
	}
}
