// Command gofixtures records what go/parser makes of many Go texts, one
// tab-separated record per line, for src/parser/tests/fixtures.rs to
// compare with.
//
//	(cd crates/gosyntax/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . \
//	    ../../../../third_party/go/src/go/parser > /tmp/goparser.tsv)
//	GOSYNTAX_PARSER_FIXTURES=/tmp/goparser.tsv cargo test --release -p gosyntax fixtures
//
// The texts are the Go files under the directories named on the command
// line, the seeds in seeds.go, and all of those after a few random edits.
// With -seeds they are the seeds alone, which is how
// src/parser/tests/seeds.tsv, the file the gate compares with, is made:
//
//	(cd crates/gosyntax/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -seeds \
//	    > ../../src/parser/tests/seeds.tsv)
//
// A record is the text, quoted by strconv.Quote, and then for each mode
// in modes its name, a colon and the FNV-1a hash of Go's answer. The
// answer is the syntax tree, one node or field per line with every
// position, and then the errors. With -dump and the name of a mode the
// program reads one text from standard input and prints the answer
// itself, to see where a hash differs.
//
// With -depths the program records something else: for each row of
// depths.go, how often its repeated part must be written before go/parser
// says that the source nests too deep. That is
// src/parser/tests/depths.tsv:
//
//	(cd crates/gosyntax/tools/gofixtures && GOTOOLCHAIN=go1.27.0 go run . -depths \
//	    > ../../src/parser/tests/depths.tsv)
package main

import (
	"bufio"
	"flag"
	"fmt"
	"go/ast"
	"go/parser"
	"go/scanner"
	"go/token"
	"hash/fnv"
	"io"
	"io/fs"
	"math/rand"
	"os"
	"path/filepath"
	"reflect"
	"sort"
	"strconv"
	"strings"
)

// A mode is one way to parse a text: a file or one expression, and the
// parser's mode bits. Object resolution is always off.
type mode struct {
	name string
	expr bool
	bits parser.Mode
}

var modes = []mode{
	{"f0", false, 0},
	{"f4", false, parser.ParseComments},
	{"f36", false, parser.ParseComments | parser.AllErrors},
	{"f6", false, parser.ImportsOnly | parser.ParseComments},
	{"f1", false, parser.PackageClauseOnly},
	{"f16", false, parser.DeclarationErrors},
	{"f52", false, parser.ParseComments | parser.DeclarationErrors | parser.AllErrors},
	{"e4", true, parser.ParseComments},
	{"e36", true, parser.ParseComments | parser.AllErrors},
}

// skipped holds the fields the Rust tree does not have: what identifier
// resolution fills in, what can be computed from the rest, and what the
// parser never sets.
var skipped = map[string]bool{
	"Obj": true, "Scope": true, "Unresolved": true, "Incomplete": true, "GoVersion": true, "EndPos": true,
}

var (
	posType   = reflect.TypeFor[token.Pos]()
	tokenType = reflect.TypeFor[token.Token]()
	nodeType  = reflect.TypeFor[ast.Node]()
)

func offset(pos token.Pos) string {
	if pos == token.NoPos {
		return "-"
	}
	return strconv.Itoa(int(pos) - 1)
}

// extent is where a node starts and ends. Go panics on a few broken
// trees, and the record says so.
func extent(n ast.Node) (text string) {
	defer func() {
		if recover() != nil {
			text = "panic"
		}
	}()
	return "[" + offset(n.Pos()) + "," + offset(n.End()) + ")"
}

type dumper struct {
	b strings.Builder
}

func (d *dumper) line(indent int, label, value string) {
	for range indent {
		d.b.WriteByte(' ')
	}
	d.b.WriteString(label)
	d.b.WriteString(": ")
	d.b.WriteString(value)
	d.b.WriteByte('\n')
}

func (d *dumper) value(indent int, label string, v reflect.Value) {
	switch {
	case v.Type() == posType:
		d.line(indent, label, offset(token.Pos(v.Int())))
	case v.Type() == tokenType:
		d.line(indent, label, token.Token(v.Int()).String())
	case v.Kind() == reflect.String:
		d.line(indent, label, strconv.Quote(v.String()))
	case v.Kind() == reflect.Bool:
		d.line(indent, label, strconv.FormatBool(v.Bool()))
	case v.Kind() == reflect.Int:
		d.line(indent, label, strconv.FormatInt(v.Int(), 10))
	case v.Kind() == reflect.Slice:
		d.line(indent, label, "["+strconv.Itoa(v.Len())+"]")
		for i := range v.Len() {
			d.value(indent+1, strconv.Itoa(i), v.Index(i))
		}
	case v.Kind() == reflect.Interface || v.Kind() == reflect.Pointer:
		if v.IsNil() {
			d.line(indent, label, "nil")
			return
		}
		if v.Kind() == reflect.Interface {
			v = v.Elem()
		}
		d.node(indent, label, v)
	default:
		panic("unexpected field type " + v.Type().String())
	}
}

// node writes the node that the pointer v points to, and its fields.
func (d *dumper) node(indent int, label string, v reflect.Value) {
	n := v.Interface().(ast.Node)
	s := v.Elem()
	d.line(indent, label, s.Type().Name()+" "+extent(n))
	for i := range s.NumField() {
		name := s.Type().Field(i).Name
		switch {
		case skipped[name]:
		case name == "Imports":
			// The specs are in the declarations: say which they are.
			d.line(indent+1, name, "["+strconv.Itoa(s.Field(i).Len())+"]")
			for j, spec := range n.(*ast.File).Imports {
				d.line(indent+2, strconv.Itoa(j), "ImportSpec "+extent(spec))
			}
		default:
			d.value(indent+1, name, s.Field(i))
		}
	}
}

// answer is what the parser makes of text in mode m.
func answer(m mode, text string) string {
	var d dumper
	fset := token.NewFileSet()
	bits := m.bits | parser.SkipObjectResolution
	var err error
	if m.expr {
		var x ast.Expr
		x, err = parser.ParseExprFrom(fset, "", text, bits)
		if x == nil {
			d.line(0, "Expr", "nil")
		} else {
			d.value(0, "Expr", reflect.ValueOf(&x).Elem())
		}
	} else {
		var f *ast.File
		f, err = parser.ParseFile(fset, "", text, bits)
		d.node(0, "File", reflect.ValueOf(f))
	}
	if err != nil {
		list := err.(scanner.ErrorList)
		// Go's sort leaves the order of errors with the same file, line,
		// column and message open. Put those in the order of their offsets.
		sort.SliceStable(list, func(i, j int) bool {
			a, b := list[i], list[j]
			same := a.Pos.Filename == b.Pos.Filename && a.Pos.Line == b.Pos.Line && a.Pos.Column == b.Pos.Column && a.Msg == b.Msg
			return same && a.Pos.Offset < b.Pos.Offset
		})
		for _, e := range list {
			// As Go's JSON encoder sends it: U+FFFD for each byte
			// that is not UTF-8.
			msg := string([]rune(e.Msg))
			d.line(0, "error "+strconv.Itoa(e.Pos.Offset), strconv.Quote(msg))
		}
	}
	return d.b.String()
}

func sound(text string) bool {
	_, err := parser.ParseFile(token.NewFileSet(), "", text, parser.SkipObjectResolution)
	return err == nil
}

// spans returns the byte range of every token of text.
func spans(text string) [][2]int {
	var s scanner.Scanner
	file := token.NewFileSet().AddFile("", -1, len(text))
	s.Init(file, []byte(text), nil, scanner.ScanComments)
	var out [][2]int
	for {
		pos, tok, lit := s.Scan()
		if tok == token.EOF {
			return out
		}
		start := file.Offset(pos)
		width := len(lit)
		if width == 0 || (tok == token.SEMICOLON && lit == "\n") {
			width = len(tok.String())
		}
		if tok == token.SEMICOLON && lit == "\n" {
			width = 0
		}
		out = append(out, [2]int{start, min(start+width, len(text))})
	}
}

func splice(text string, from, to int, insert string) string {
	return text[:from] + insert + text[to:]
}

// mutate applies a few random edits to text: most to whole tokens, some
// to bytes.
func mutate(random *rand.Rand, text string) string {
	for range 1 + random.Intn(3) {
		word := plain[random.Intn(len(plain))]
		if random.Intn(8) == 0 {
			word = odd[random.Intn(len(odd))]
		}
		toks := spans(text)
		if len(toks) == 0 || random.Intn(5) == 0 {
			at := random.Intn(len(text) + 1)
			switch random.Intn(3) {
			case 0:
				text = splice(text, at, at, word)
			case 1:
				if at < len(text) {
					text = splice(text, at, at+1, "")
				}
			case 2:
				text = text[:at]
			}
			continue
		}
		tok := toks[random.Intn(len(toks))]
		switch random.Intn(6) {
		case 0:
			text = splice(text, tok[0], tok[1], "")
		case 1:
			text = splice(text, tok[0], tok[1], word)
		case 2:
			text = splice(text, tok[0], tok[0], word+" ")
		case 3:
			text = splice(text, tok[1], tok[1], " "+word)
		case 4:
			text = splice(text, tok[1], tok[1], " "+text[tok[0]:tok[1]])
		case 5:
			other := toks[random.Intn(len(toks))]
			if other[0] >= tok[1] {
				a, b := text[tok[0]:tok[1]], text[other[0]:other[1]]
				text = text[:tok[0]] + b + text[tok[1]:other[0]] + a + text[other[1]:]
			}
		}
	}
	return text
}

// goFiles holds the extensions of the files that are Go source.
var goFiles = map[string]bool{".go": true, ".src": true, ".go2": true, ".input": true, ".golden": true}

// literals returns the string literals of the Go file text: a test file
// keeps the sources it parses in them.
func literals(text string) []string {
	var out []string
	f, _ := parser.ParseFile(token.NewFileSet(), "", text, parser.SkipObjectResolution)
	ast.Inspect(f, func(n ast.Node) bool {
		if lit, ok := n.(*ast.BasicLit); ok && lit.Kind == token.STRING {
			if value, err := strconv.Unquote(lit.Value); err == nil {
				out = append(out, value)
			}
		}
		return true
	})
	return out
}

func hash(text string) string {
	h := fnv.New64a()
	io.WriteString(h, text)
	return strconv.FormatUint(h.Sum64(), 16)
}

func write(out *bufio.Writer, texts []string) {
	for _, text := range texts {
		out.WriteString(strconv.Quote(text))
		for _, m := range modes {
			fmt.Fprintf(out, "\t%s:%s", m.name, hash(answer(m, text)))
		}
		out.WriteByte('\n')
	}
}

func main() {
	seedsOnly := flag.Bool("seeds", false, "record the seeds alone")
	dump := flag.String("dump", "", "print the answer for standard input in this mode")
	count := flag.Int("n", 120000, "how many texts to record")
	undump := flag.String("undump", "", "as -dump, for the quoted text that is the argument")
	seed := flag.Int64("seed", 1, "the seed of the random edits")
	depths := flag.Bool("depths", false, "record where the rows of depths.go nest too deep")
	flag.Parse()
	if *depths {
		writeDepths(os.Stdout)
		return
	}
	if *undump != "" {
		text, err := strconv.Unquote(flag.Arg(0))
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		for _, m := range modes {
			if m.name == *undump {
				os.Stdout.WriteString(answer(m, text))
			}
		}
		return
	}
	out := bufio.NewWriter(os.Stdout)
	defer out.Flush()
	if *dump != "" {
		text, _ := io.ReadAll(os.Stdin)
		for _, m := range modes {
			if m.name == *dump {
				out.WriteString(answer(m, string(text)))
			}
		}
		return
	}
	texts := append([]string{}, seeds...)
	if *seedsOnly {
		write(out, texts)
		return
	}
	for _, dir := range flag.Args() {
		err := filepath.WalkDir(dir, func(path string, entry fs.DirEntry, err error) error {
			if err != nil || entry.IsDir() || !goFiles[filepath.Ext(path)] {
				return err
			}
			data, err := os.ReadFile(path)
			texts = append(texts, string(data))
			if strings.HasSuffix(path, "_test.go") {
				texts = append(texts, literals(string(data))...)
			}
			return err
		})
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
	}
	random := rand.New(rand.NewSource(*seed))
	seen := map[string]bool{}
	// Most edits start from a sound text, or nearly every text would be
	// full of errors.
	var valid, short []string
	for _, text := range texts {
		seen[text] = true
		if len(text) > 1500 {
			continue
		}
		short = append(short, text)
		if sound(text) {
			valid = append(valid, text)
		}
	}
	for len(texts) < *count {
		from := valid
		if random.Intn(6) == 0 {
			from = short
		}
		made := mutate(random, from[random.Intn(len(from))])
		if seen[made] || len(made) > 1500 {
			continue
		}
		seen[made] = true
		texts = append(texts, made)
		short = append(short, made)
		if sound(made) {
			valid = append(valid, made)
		}
	}
	write(out, texts)
}
