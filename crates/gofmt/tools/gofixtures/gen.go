package main

import (
	"go/ast"
	"go/parser"
	"go/token"
	"math/rand"
	"os"
	"path/filepath"
	"strconv"
	"strings"
)

// testFiles returns the texts of the test data of go/printer.
func testFiles(root string) []string {
	var texts []string
	dir := filepath.Join(root, "go", "printer", "testdata")
	for _, path := range goFiles(dir, ".input", ".golden", ".go") {
		data, err := os.ReadFile(filepath.Join(dir, path))
		check(err)
		texts = append(texts, string(data))
	}
	if len(texts) < 30 {
		check(os.ErrNotExist)
	}
	return texts
}

// testTexts returns the string literals of the tests of go/printer and
// go/format, each once: most are sources that the tests format.
func testTexts(root string) []string {
	var texts []string
	seen := map[string]bool{}
	for _, dir := range []string{"go/printer", "go/format"} {
		dir = filepath.Join(root, filepath.FromSlash(dir))
		for _, path := range goFiles(dir, "_test.go") {
			if strings.Contains(path, "testdata") {
				continue
			}
			file, err := parser.ParseFile(token.NewFileSet(), filepath.Join(dir, path), nil, 0)
			check(err)
			ast.Inspect(file, func(node ast.Node) bool {
				lit, ok := node.(*ast.BasicLit)
				if !ok || lit.Kind != token.STRING {
					return true
				}
				text, err := strconv.Unquote(lit.Value)
				check(err)
				if len(text) > 2 && !seen[text] {
					seen[text] = true
					texts = append(texts, text)
				}
				return true
			})
		}
	}
	return texts
}

// pools are the texts that random texts are made of, by what they are.
type pools struct {
	// files are whole files.
	files []string
	// decls are declarations, each with its doc comment.
	decls []string
	// stmts are lists of statements: the bodies of functions.
	stmts []string
}

func (p *pools) add(q pools) {
	p.files = append(p.files, q.files...)
	p.decls = append(p.decls, q.decls...)
	p.stmts = append(p.stmts, q.stmts...)
}

// declarations returns the parts of 1500 files of the standard library.
func declarations(goroot string, random *rand.Rand) pools {
	paths := goFiles(goroot, ".go")
	random.Shuffle(len(paths), func(i, j int) { paths[i], paths[j] = paths[j], paths[i] })
	var all pools
	for _, path := range paths[:1500] {
		src, err := os.ReadFile(filepath.Join(goroot, path))
		check(err)
		all.add(partsOf(src, 4000))
	}
	return all
}

// partsOf returns the declarations of the file src that are shorter
// than limit, the bodies of its functions, and the file if it is short.
func partsOf(src []byte, limit int) pools {
	var parts pools
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, "", src, parser.ParseComments)
	if err != nil {
		return parts
	}
	offset := func(pos token.Pos) int { return fset.Position(pos).Offset }
	if len(src) < limit*3/4 {
		parts.files = append(parts.files, string(src))
	}
	for _, decl := range file.Decls {
		from, to := offset(decl.Pos()), offset(decl.End())
		switch decl := decl.(type) {
		case *ast.FuncDecl:
			if decl.Doc != nil {
				from = offset(decl.Doc.Pos())
			}
			if body := decl.Body; body != nil && to-from < limit && len(body.List) > 0 {
				parts.stmts = append(parts.stmts, string(src[offset(body.Lbrace)+1:offset(body.Rbrace)]))
			}
		case *ast.GenDecl:
			if decl.Doc != nil {
				from = offset(decl.Doc.Pos())
			}
		}
		if to-from < limit {
			parts.decls = append(parts.decls, string(src[from:to]))
		}
	}
	return parts
}

// layout are the pieces that an edit puts into a text and that seldom
// make it wrong: white space, line breaks and comments.
var layout = []string{
	"\n", "\n", "\n", "\n\n", "\n\n\n", " ", " ", "  ", "\t", "\t\t", "\r\n", ";", "; ", ",", ", ", ",\n",
	"/* c */", " /* c */ ", "// c\n", " // c\n", "\n// c\n", "/*\n * c\n */", "/*\n\tc\n\t*/", "/* a\n   b */", "\n\n// Doc.\n",
	"//go:build a && b\n", "// +build a,b c\n", "//line x.go:9\n", "//go:generate x\n", "/**/", "//\n",
}

// pieces are the other pieces: tokens, expressions, statements and
// declarations.
var pieces = []string{
	"(", ")", "{", "}", "[", "]", "{\n", "\n}", "(\n", "\n)", ".", "...", ":", ":=", "=", "+", "-", "*", "/", "&", "&^", "<-", "!", "^", "|", "||", "&&", "==", "<<",
	" x", "x", "T", "_", "x.y", "f()", "f(x, y)", "[]T{}", "T{a: 1}", "&T{}", "(x)", "((x))", "-x", "*p", "<-c", "x + y", "x*y", "a[i:j]", "a[i+1 : j]", "x.(T)", "func() {}", "func(x int) int { return x }",
	"1", "0X1P3", "1E3", "0123i", "0O7", "0B1", "0x1p-2", "1_000", "07i", "0i", "\"s\"", "`r`", "`a\nb`", "'c'", "1.5e3",
	"func", "func f() {}\n", "return", "return x, y", "if x {", "} else {", "else", "for ", "for i := range x {", "range ", "go f()", "defer f()", "switch x {", "switch x := y.(type) {", "select {", "case x:", "case <-c:", "default:", "L:", "goto L", "break", "continue", "fallthrough",
	"struct{", "struct {\n", "interface{", "interface {\n", "map[K]V", "chan T", "<-chan T", "chan<- T", "[P any]", "[P *T]", "[P interface{ ~int }]", "~int | string",
	"import \"a\"\n", "import (\n\t\"b\"\n\t\"a\"\n)\n", "import (\n\t\"b\" // b\n\t\"a\"\n\tc \"a\"\n\t\"a\"\n)\n", "\t\"a\"\n", "\tx \"b/c\" // c\n", "\t_ \"a\"\n", "\t. \"a\"\n", "\t/* c */ \"a\"\n",
	"var (", "const (", "type (", "var x = 1\n", "const c int = 2\n", "type T struct{}\n", "type T = U\n", "var x, y int\n", "x int `tag`\n", "a, b T\n",
	"package p\n", "package p;", "\xff", "é", " ",
}

// mutate returns a text made of the pools, after a few random edits,
// and whether it started as a whole file: a text that did not is a file
// only for format.Source. base holds the texts that lines are taken
// from.
func mutate(random *rand.Rand, pool pools, base []string) (string, bool) {
	pick := func(from []string) string { return from[random.Intn(len(from))] }
	part := func() string {
		if random.Intn(3) == 0 {
			return pick(pool.stmts)
		}
		return pick(pool.decls)
	}
	var text string
	whole := true
	switch random.Intn(8) {
	case 0:
		text = pick(pool.files)
	case 1:
		// A declaration or a list of statements as it is.
		text, whole = part(), false
	case 2, 3, 4:
		// A file of a few declarations.
		parts := []string{"package p"}
		for range 1 + random.Intn(3) {
			parts = append(parts, pick(pool.decls))
		}
		text = strings.Join(parts, pick([]string{"\n\n", "\n", "\n\n\n", ";"})) + "\n"
	case 5:
		// A list of statements or declarations with an indentation.
		text = pick([]string{"", "\t", "  ", "\n\t\t", " \n \t"}) + part() + pick([]string{"", "\n", " \n\n", "\t"})
		whole = false
	case 6, 7:
		// A function around statements.
		text = "package p\n\nfunc f() {\n" + pick(pool.stmts) + "\n}\n"
	}
	out := []byte(text)
	// Where an edit is likely to change the layout and not the tokens.
	place := func() int {
		at := random.Intn(len(out) + 1)
		if random.Intn(4) == 0 {
			return at
		}
		for i := at; i < len(out); i++ {
			if strings.IndexByte(" \t\n,;(){}", out[i]) >= 0 {
				return i + random.Intn(2)
			}
		}
		return at
	}
	insert := func(at int, piece string) {
		out = append(out[:at:at], append([]byte(piece), out[at:]...)...)
	}
	for range random.Intn(5) {
		at := place()
		switch kind := random.Intn(20); {
		case kind < 10:
			insert(at, pick(layout))
		case kind < 12:
			insert(at, pick(pieces))
		case kind < 15:
			// Without a line break, a blank or a tab.
			for i := at; i < len(out); i++ {
				if out[i] == '\n' || out[i] == ' ' || out[i] == '\t' {
					out = append(out[:i:i], out[i+1:]...)
					break
				}
			}
		case kind < 17:
			// Without the white space at the start of a line.
			if i := strings.IndexByte(string(out[at:]), '\n'); i >= 0 {
				from := at + i + 1
				to := from
				for to < len(out) && (out[to] == ' ' || out[to] == '\t') {
					to++
				}
				out = append(out[:from:from], out[to:]...)
			}
		case kind < 18:
			// Without a line.
			if i := strings.IndexByte(string(out[at:]), '\n'); i >= 0 {
				from := at + i + 1
				if j := strings.IndexByte(string(out[from:]), '\n'); j >= 0 {
					out = append(out[:from:from], out[from+j+1:]...)
				}
			}
		case kind < 19:
			// With a line of another text.
			lines := strings.Split(pick(base), "\n")
			insert(at, pick(lines)+"\n")
		default:
			if at < len(out) {
				out = append(out[:at:at], out[at+1:]...)
			}
		}
	}
	return string(out), whole
}
