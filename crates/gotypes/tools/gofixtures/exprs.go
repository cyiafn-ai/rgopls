package main

import (
	"go/ast"
	"go/parser"
	"go/token"
	"go/types"
	"io/fs"
	"math/rand/v2"
	"os"
	"path/filepath"
	"runtime"
	"sort"
	"strings"
	"unicode/utf8"
)

// valid returns text with U+FFFD for each byte that is no UTF-8, which
// is what Go's JSON encoder sends for it.
func valid(text string) string {
	if utf8.ValidString(text) {
		return text
	}
	var out strings.Builder
	for len(text) > 0 {
		r, size := utf8.DecodeRuneInString(text)
		out.WriteRune(r)
		text = text[size:]
	}
	return out.String()
}

// observeExpr parses the source that the one word of the program
// stands for as an expression, and answers ExprString of what the
// parser gives, then ExprString of every expression in it, sorted, a
// line each.
func observeExpr(_ string, program []string) (answer string) {
	defer func() {
		if recover() != nil {
			answer = "panic"
		}
	}()
	src := ""
	if len(program) > 0 {
		src = unescape(program[0])
	}
	x, _ := parser.ParseExprFrom(token.NewFileSet(), "", src, 0)
	var lines []string
	if x != nil {
		ast.Inspect(x, func(node ast.Node) bool {
			if x, ok := node.(ast.Expr); ok {
				lines = append(lines, valid(types.ExprString(x)))
			}
			return true
		})
	}
	sort.Strings(lines)
	return strings.Join(append([]string{valid(types.ExprString(x))}, lines...), "\n")
}

// writtenExprs are the sources written by hand: Go's own table first,
// then one for each thing that ExprString decides.
var writtenExprs = []string{
	"x", "true", "42", "3.1415", "2.71828i", `'a'`, `"foo"`, "`bar`", "any",
	"func(){}", "func(x int) complex128 {}", "[]int{1, 2, 3}",
	"[1 << 10]byte", "[]int", "*int", "struct{x int}", "func()", "func(int, float32) string",
	"interface{m()}", "interface{m() string; n(x int)}", "interface{~int}",
	"map[string]int", "chan E", "<-chan E", "chan<- E", "interface{int}",
	"interface{~a | ~b | ~c; ~int | ~string; float64; m()}", "interface{int | string}",
	"interface{~T[int, string] | string}", "x[T]", "x[N | A | S]", "x[N, A]",
	"(x)", "x.f", "a[i]", "s[:]", "s[i:]", "s[:j]", "s[i:j]", "s[:j:k]", "s[i:j:k]",
	"x.(T)", "x.([10]int)", "x.([...]int)", "x.(struct{})", "x.(struct{x int; y, z float32; E})",
	"x.(func())", "x.(func(x int))", "x.(func() int)", "x.(func(x, y int, z float32) (r int))",
	"x.(func(a, b, c int))", "x.(func(x ...T))", "x.(interface{})",
	"x.(interface{m(); n(x int); E})", "x.(interface{m(); n(x int) T; E; F})", "x.(map[K]V)",
	"x.(chan E)", "x.(<-chan E)", "x.(chan<- chan int)", "x.(chan<- <-chan int)",
	"x.(<-chan chan int)", "x.(chan (<-chan int))", "f()", "f(x)", "int(x)", "f(x, x + y)",
	"f(s...)", "f(a, s...)", "f[T]()", "f[T](T)", "f[T, T1]()", "f[T, T1](T, T1)",
	"*x", "&x", "x + y", "x + y << (2 * s)",

	// Nothing, and what is no expression.
	"", " ", ")", "x y", "...", "...T", "f(...)", "f(...T)", "x.(type)", "x.(type).y",
	"a = b", "x :=", "package p", "if", "\x00", "\xff", "x\xffy", "\"\xff\xfe\"", "`\xc3`", "'\xff'",
	// A cut-off encoding is one U+FFFD for each of its bytes.
	"\"\xe2\x82\"", "'\xe2\x82'", "`\xf0\x9f\x98`", "f(\"\xe2\x82\xe2\x82\xac\xf0\")",
	"π", "_", "a.b.c.d", "a.", "a.(", "a.1", "a..b", ".a", "a[", "a[]", "a[b", "a[b,", "a[b,]",
	"a[b, c,]",

	// Literals as they are written, blanks and comments left out.
	"0x_1p-2", "1_000", "0b101", "0o17", "017", "1e", "0x", "'ab'", "''", "'\\''", "\"a\\\"b\"",
	"`a\nb`", "`a\r\nb`", "\"a\nb\"", "\"unterminated", "`unterminated", "1 /* c */ + /* d */ 2",
	"a // c\n+ b", "a +\n\tb", "  a   .   b  ", "a\n.b", "(a\n)", "f(a,\n\tb,\n)",

	// Function literals: the type, shortened.
	"func() {}", "func() { return 1 }", "func(a, b int, c ...string) (x, y int) { return }",
	"func(int) (int) {}", "func() (a int) {}", "func() (int, error) {}", "func() () {}",
	"func(a int,) {}", "func(...int) {}", "func(a ...int) {}", "func(a ..., b int) {}",
	"func[T any](x T) T { return x }", "func[T any]()", "func(func(int) int) func() int",
	"func() func() func()", "func() { x := []int{1}; y := func() {}; _ = x[y()] }",
	"func() { for i := range 10 { go f(i) }; defer g(); L: goto L }",
	"func() { switch x := y.(type) { case int: } }", "func() { select { case <-c: case c <- 1: } }",
	"func() { var x struct{ a int `tag` } = struct{ a int }{1} }", "func(){}()", "func(){}.x",
	"func {", "func(", "func(a b c) {}", "func(a, b) {}", "func(a.b) {}", "func(*T, []T, map[K]V)",
	"func(x int, y) {}", "func(x, y int, z) {}", "func(_ int, _ string)", "func(int, x string)",
	"func() (a func())", "func() (func(), func() int)", "func() (a, b func(x int) y)",
	"func(a func(), b func() int) (c func())",

	// Composite literals: that they have elements, not which.
	"T{}", "T{1}", "T{a: 1}", "T{{}, {1}}", "[]T{{a: {b: c}}}", "[...]int{1, 2}", "[2]int{}",
	"map[K]V{k: v}", "struct{}{}", "struct{a int}{1}", "a.T{}", "T[int]{}", "T[int, string]{1}",
	"&T{}", "*T{}", "(T){}", "T{", "T{1,", "T{a:}", "T{:b}", "T{a: b: c}", "{}", "{1}", "x{y}{z}",
	"T{f(): g(), 2: T{}}", "[]func(){func(){}}", "T{\n1,\n2,\n}", "[]{1}", "[...]{1}", "[n]int{}",

	// Selectors, indices, slices.
	"a.b", "a.b.c", "a.b().c", "(a).b", "a._", "a[0]", "a[0][1]", "a[b[c]]", "a[b, c]", "a[b, c, d]",
	"a[b,]", "a[:]", "a[::]", "a[:b:]", "a[::c]", "a[a:b:c]", "a[a::c]", "a[a:b:]", "a[a:]", "a[:b]",
	"a[a:b]", "a[:b:c]", "a[a:b:c:d]", "a[a::]", "a[:][:]", "a[b:c][d]", "a[*b]", "a[[]int]",
	"a[map[K]V, chan int]", "a[func()]", "a[interface{}]", "a[struct{}]",

	// Type assertions and calls.
	"a.(b)", "a.(b.c)", "a.(*b)", "a.([]b)", "a.()", "a.(b, c)", "a.(b).(c)", "f(a, b, c)", "f(a,)",
	"f(a...)", "f(a, b...)", "f(a..., b)", "f(a...,)", "f(a... , b...)", "f()()", "f(g(h()))",
	"f(a)(b)(c)", "f[T](a...)", "f(...)", "f(a b)", "f(,)", "f(a,,b)", "new(T)", "make([]int, 1, 2)",
	"f(func(){}, T{}, []int{1})", "f(a: b)", "f(struct{}{})", "(f)(x)", "(*T)(x)", "[]byte(s)",
	"<-chan int(x)", "(<-chan int)(x)", "chan<- int(x)", "func()(x)", "(func())(x)", "interface{}(x)",

	// Operators.
	"*a", "**a", "&a", "&&a", "-a", "+a", "!a", "^a", "<-a", "<-<-a", "~a", "~~a", "- -a", "-(-a)",
	"*a.b", "(*a).b", "&a[0]", "-a + b", "a - -b", "a + b", "a - b", "a * b", "a / b", "a % b",
	"a & b", "a | b", "a ^ b", "a << b", "a >> b", "a &^ b", "a && b", "a || b", "a == b", "a != b",
	"a < b", "a <= b", "a > b", "a >= b", "a + b * c", "(a + b) * c", "a + (b * c)", "a*b + c*d",
	"a || b && c == d + e * f", "a <- b", "a + ", "+ ", "a + + b", "a + * b", "a ! b", "a ~ b",
	"a | ~b", "~a | ~b | c", "a++", "a--", "a += b", "a ? b : c", "a -> b", "a :: b", "a <> b",

	// Types.
	"[]a", "[][]a", "[1]a", "[...]a", "[a]b", "[a + b]c", "[len(x)]int", "[]", "[1]", "[...]",
	"[a, b]c", "*[]a", "[]*a", "*a", "**a", "*(a)", "(*a)", "map[a]b", "map[a]map[b]c",
	"map[[2]a][]b", "map[a]", "map[]b", "map", "map[a b]c", "chan a", "chan<- a", "<-chan a",
	"chan chan a", "chan<- chan a", "chan<- <-chan a", "<-chan <-chan a", "chan (<-chan a)",
	"chan<- (chan a)", "chan", "chan<-", "<-chan", "<- chan a", "chan <- a", "chan []a", "chan *a",
	"chan func()", "chan struct{}", "chan interface{}", "chan map[a]b",

	// Structs: the names of each field, a blank and its type, no tag.
	"struct{}", "struct{a int}", "struct{a, b int}", "struct{a int; b string}", "struct{a int\nb string}",
	"struct{T}", "struct{*T}", "struct{a.T}", "struct{*a.T}", "struct{T[int]}", "struct{T; a int}",
	"struct{a int `x:\"y\"`}", "struct{T `tag`}", "struct{a int \"tag\"}", "struct{a struct{b int}}",
	"struct{a func(x int) y}", "struct{a, b, c []int; d map[K]V}", "struct{_ int; _ string}",
	"struct{a int;}", "struct{;}", "struct{a}", "struct{a b c}", "struct{a, b}", "struct{1}",
	"struct{(T)}", "struct{*(T)}", "struct{a int = 1}", "struct{a ...int}", "struct", "struct{",
	"struct{T[int, string]}", "struct{a T[int]}", "struct{a [n]T}", "struct{a.b.c}", "struct{[]T}",

	// Interfaces: a method is its name and its signature.
	"interface{}", "interface{m()}", "interface{m(); n()}", "interface{m(a int) b}",
	"interface{m(a, b int) (c, d string)}", "interface{m() (int)}", "interface{m() (a int)}",
	"interface{m(...int)}", "interface{T}", "interface{a.T}", "interface{T[int]}", "interface{~T}",
	"interface{int | string}", "interface{~int | ~string}", "interface{T; m()}", "interface{m(); T}",
	"interface{comparable; m()}", "interface{m()\nn()}", "interface{m() func()}",
	"interface{m(func(int)) func() int}", "interface{func()}", "interface{func(a int) b}",
	"interface{*T}", "interface{[]T}", "interface{struct{a int}}", "interface{interface{m()}}",
	"interface{m() interface{n()}}", "interface{(T)}", "interface{m[T any]()}", "interface{m", "interface",
	"interface{m() ; ; n()}", "interface{a, b()}", "interface{m() int `tag`}", "interface{~[]T | map[K]V}",
	"interface{~func()}", "interface{~struct{a int}}", "interface{T1 | T2 | T3; m(); n(x T1) T2}",

	// Function types and their results.
	"func()", "func(a)", "func(a b)", "func(a, b c)", "func(a b, c d)", "func(a, b)", "func(a b) c",
	"func() a", "func() (a)", "func() (a, b)", "func() (a b)", "func() (a, b c)", "func() (a b, c d)",
	"func() ()", "func() func()", "func() (func())", "func() *a", "func() []a", "func() map[a]b",
	"func() chan a", "func() <-chan a", "func() struct{}", "func() interface{}", "func() (a ...b)",
	"func(a ...b)", "func(...a)", "func(a, b ...c)", "func(...a, b)", "func(a ...)", "func(a..., b)",
	"func(a [n]b)", "func(a []b)", "func([]a)", "func([n]a)", "func(a.b)", "func(a a.b)",
	"func(*a)", "func(a *b)", "func(a, *b)", "func(a chan b)", "func(chan a)", "func(a func())",
	"func(func())", "func(a struct{})", "func(struct{a int})", "func(a interface{m()})",
	"func(a T[int])", "func(T[int])", "func(a T[int, string])", "func(a [n]T[int])",
	"func(a, b T[c])", "func(a b[c])", "func(a[b])", "func(a[b], c)", "func(a[b] c)", "func",

	// Deep and mixed.
	"a.b[c](d).(e)[f:g]", "(*a.b)[c].d(e...)", "[]map[string]func(a, b int) (chan<- struct{x []T}, error)",
	"f(func(x int) int { return x + 1 }, []int{1, 2}, map[string]T{\"a\": {}})[0].g(h...)",
	"struct{a func(b interface{c(d struct{e int}) f}) g}", "interface{m(struct{a interface{n()}}) struct{}}",
	"((((a))))", "-(-(-(-a)))", "a[b[c[d[e]]]]", "f(g(h(i(j))))", "****a", "[][][][]a",
	"chan chan chan chan a", "map[a]map[b]map[c]map[d]e", "func() func() func() func() a",
	"a + b + c + d + e", "a + (b + (c + (d + e)))", "a.(b).(c).(d).(e)", "T{}.a[b](c).(d)",
	"x.(interface{m() interface{n() interface{o()}}})", "x.(struct{a struct{b struct{c int}}})",
}

// An exprs makes the sources of expressions.
type exprs struct {
	random *rand.Rand
	// corpus is the expressions of Go's own sources, read when the
	// first one is asked for.
	corpus []string
	read   bool
	// next is the place in corpus of the one that is recorded next.
	next int
}

var (
	exprNames = []string{"a", "b", "x", "y", "f", "T", "K", "V", "int", "string", "error", "any", "_", "π", "nil", "len"}
	exprLits  = []string{"0", "1", "42", "0x1F", "1.5", "1e3", "2i", "'a'", "'\\n'", `"s"`, `""`, "`r`", "`a\nb`", `"\x00"`}
	unaryOps  = []string{"+", "-", "!", "^", "*", "&", "<-", "~"}
	binaryOps = []string{"+", "-", "*", "/", "%", "&", "|", "^", "<<", ">>", "&^", "&&", "||", "==", "!=", "<", "<=", ">", ">="}
	// exprPieces are what an edit puts into a source.
	exprPieces = []string{
		"...", "(", ")", "[", "]", "{", "}", ",", ";", ":", ".", "*", "&", "<-", "~", "|", "+", " ", "\n",
		"chan", "func", "struct{", "interface{", "map[", "x", "T", "1", `"s"`, "func()", ".(type)", "()",
		"[]", "{}", "[:]", "::", "=", ":=", "\xff", "`t`", "x,", ", y", " int", "...T", "a:", "//c\n", "/*c*/",
	}
)

func (g *exprs) pick(words []string) string { return words[g.random.IntN(len(words))] }

// list is n things that one makes, n from least to most, with sep
// between two.
func (g *exprs) list(least, most int, sep string, one func() string) string {
	parts := make([]string, least+g.random.IntN(most-least+1))
	for i := range parts {
		parts[i] = one()
	}
	return strings.Join(parts, sep)
}

// fields is the fields of a struct or the parameters of a function
// type: names and a type, or a type alone.
func (g *exprs) fields(depth int, sep string, most int) string {
	return g.list(0, most, sep, func() string {
		typ := g.typ(depth)
		if g.random.IntN(8) == 0 {
			typ = "..." + typ
		}
		switch g.random.IntN(4) {
		case 0:
			return typ
		case 1:
			return g.list(2, 3, ", ", func() string { return g.pick(exprNames) }) + " " + typ
		}
		return g.pick(exprNames) + " " + typ
	})
}

// signature is the parameters and the results of a function type.
func (g *exprs) signature(depth int) string {
	text := "(" + g.fields(depth, ", ", 3) + ")"
	switch g.random.IntN(5) {
	case 0:
		return text + " " + g.typ(depth)
	case 1:
		return text + " (" + g.fields(depth, ", ", 3) + ")"
	case 2:
		return text + " (" + g.typ(depth) + ")"
	}
	return text
}

// typ is the source of a type.
func (g *exprs) typ(depth int) string {
	if depth <= 0 {
		return g.pick(exprNames)
	}
	depth--
	switch g.random.IntN(16) {
	case 0:
		return "[]" + g.typ(depth)
	case 1:
		return "[" + g.pick([]string{"...", "1", "n", "2 * n"}) + "]" + g.typ(depth)
	case 2:
		return "*" + g.typ(depth)
	case 3:
		return "map[" + g.typ(depth) + "]" + g.typ(depth)
	case 4:
		return g.pick([]string{"chan ", "chan<- ", "<-chan "}) + g.typ(depth)
	case 5:
		text := "struct{" + g.fields(depth, "; ", 3)
		if g.random.IntN(4) == 0 {
			text += " `tag`"
		}
		return text + "}"
	case 6:
		return "func" + g.signature(depth)
	case 7:
		return "interface{" + g.list(0, 3, "; ", func() string {
			switch g.random.IntN(4) {
			case 0:
				return g.pick(exprNames) + g.signature(depth)
			case 1:
				return g.list(1, 3, " | ", func() string { return g.pick([]string{"", "~"}) + g.typ(depth) })
			}
			return g.typ(depth)
		}) + "}"
	case 8:
		return g.pick(exprNames) + "." + g.pick(exprNames)
	case 9:
		return g.pick(exprNames) + "[" + g.list(1, 3, ", ", func() string { return g.typ(depth) }) + "]"
	case 10:
		return "(" + g.typ(depth) + ")"
	}
	return g.pick(exprNames)
}

// element is an element of a composite literal.
func (g *exprs) element(depth int) string {
	switch g.random.IntN(5) {
	case 0:
		return g.expr(depth) + ": " + g.expr(depth)
	case 1:
		return "{" + g.list(0, 2, ", ", func() string { return g.element(depth - 1) }) + "}"
	}
	return g.expr(depth)
}

// statement is a statement in the body of a function literal.
func (g *exprs) statement(depth int) string {
	switch g.random.IntN(6) {
	case 0:
		return "return " + g.expr(depth)
	case 1:
		return g.pick(exprNames) + " := " + g.expr(depth)
	case 2:
		return "if " + g.expr(depth) + " { " + g.expr(depth) + " }"
	case 3:
		return "var " + g.pick(exprNames) + " " + g.typ(depth)
	}
	return g.expr(depth)
}

// expr is the source of an expression.
func (g *exprs) expr(depth int) string {
	if depth <= 0 {
		if g.random.IntN(3) == 0 {
			return g.pick(exprLits)
		}
		return g.pick(exprNames)
	}
	depth--
	sub := func() string { return g.expr(depth) }
	switch g.random.IntN(22) {
	case 0:
		return "(" + sub() + ")"
	case 1:
		return sub() + "." + g.pick(exprNames)
	case 2:
		return sub() + "[" + g.list(1, 3, ", ", sub) + "]"
	case 3:
		part := func() string {
			if g.random.IntN(2) == 0 {
				return ""
			}
			return sub()
		}
		text := sub() + "[" + part() + ":" + part()
		if g.random.IntN(3) == 0 {
			text += ":" + part()
		}
		return text + "]"
	case 4:
		return sub() + ".(" + g.pick([]string{g.typ(depth), g.typ(depth), "type"}) + ")"
	case 5, 6:
		text := sub() + "(" + g.list(0, 3, ", ", sub)
		if g.random.IntN(4) == 0 {
			text += "..."
		}
		return text + ")"
	case 7:
		return g.pick(unaryOps) + sub()
	case 8, 9:
		return sub() + " " + g.pick(binaryOps) + " " + sub()
	case 10, 11:
		typ := g.pick([]string{g.typ(depth), "[]" + g.typ(depth), "map[K]" + g.typ(depth), g.pick(exprNames)})
		return typ + "{" + g.list(0, 3, ", ", func() string { return g.element(depth) }) + "}"
	case 12:
		body := g.list(0, 2, "; ", func() string { return g.statement(depth) })
		return "func" + g.signature(depth) + " { " + body + " }"
	case 13, 14:
		return g.typ(depth + 1)
	case 15:
		return g.typ(depth) + "(" + sub() + ")"
	case 16:
		return g.pick(exprLits)
	}
	return g.pick(exprNames)
}

// edited changes a source in one to three places: bytes are cut out,
// put in, or said twice.
func (g *exprs) edited(src string) string {
	for n := 1 + g.random.IntN(3); n > 0; n-- {
		at := g.random.IntN(len(src) + 1)
		end := min(len(src), at+1+g.random.IntN(4))
		switch g.random.IntN(4) {
		case 0:
			src = src[:at] + src[end:]
		case 1:
			src = src[:at] + g.pick(exprPieces) + src[end:]
		case 2:
			src = src[:end] + src[at:]
		default:
			src = src[:at] + g.pick(exprPieces) + src[at:]
		}
	}
	return src
}

// longestExpr is the length of the longest source that is taken from
// Go's own.
const longestExpr = 160

// fromGo reads the expressions of the Go files of the standard
// library that are neither a name nor a literal, each once, in the
// order of the files.
func fromGo() []string {
	var found []string
	seen := map[string]bool{}
	root := filepath.Join(runtime.GOROOT(), "src")
	filepath.WalkDir(root, func(path string, entry fs.DirEntry, err error) error {
		if err != nil || entry.IsDir() || !strings.HasSuffix(path, ".go") {
			return nil
		}
		src, err := os.ReadFile(path)
		if err != nil {
			return nil
		}
		fset := token.NewFileSet()
		file, _ := parser.ParseFile(fset, path, src, parser.SkipObjectResolution)
		if file == nil {
			return nil
		}
		ast.Inspect(file, func(node ast.Node) bool {
			x, ok := node.(ast.Expr)
			if !ok {
				return true
			}
			switch x.(type) {
			case *ast.Ident, *ast.BasicLit:
				return true
			}
			from, to := fset.Position(x.Pos()).Offset, fset.Position(x.End()).Offset
			if from < 0 || to > len(src) || to-from > longestExpr || from >= to {
				return true
			}
			if text := string(src[from:to]); !seen[text] {
				seen[text] = true
				found = append(found, text)
			}
			return true
		})
		return nil
	})
	return found
}

// source is the source of the next record: one that is made up, one
// of Go's own, or either with an edit. The gate has none of Go's own,
// which take seconds to read.
func (g *exprs) source(own bool) string {
	if own && !g.read {
		g.corpus, g.read = fromGo(), true
		// Shuffled, so that a recording has some of every package.
		g.random.Shuffle(len(g.corpus), func(i, j int) { g.corpus[i], g.corpus[j] = g.corpus[j], g.corpus[i] })
	}
	src := g.expr(1 + g.random.IntN(4))
	if len(g.corpus) > 0 && g.random.IntN(2) == 0 {
		src = g.corpus[g.next%len(g.corpus)]
		g.next++
	}
	if g.random.IntN(2) == 0 {
		return g.edited(src)
	}
	return src
}

// fixedExprs records the sources written by hand.
func (r *recorder) fixedExprs() {
	for _, src := range writtenExprs {
		r.record("expr", []string{escape(src)}, observeExpr)
	}
}
