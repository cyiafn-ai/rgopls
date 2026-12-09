package main

import (
	"go/scanner"
	"go/token"
	"math/rand/v2"
	"strings"
)

// generator makes random packages of constant and variable
// declarations.
type generator struct {
	random *rand.Rand
	// corpus holds real declarations, or nothing in the run of the
	// gate.
	corpus []string
	// vars says that the package in the making declares variables too:
	// three packages of four do.
	vars bool
}

func pick[T any](g *generator, of []T) T { return of[g.random.IntN(len(of))] }

// chance reports true once in n times.
func (g *generator) chance(n int) bool { return g.random.IntN(n) == 0 }

var (
	// versions are the language versions of a package: most have none.
	versions = []string{"", "", "", "", "", "", "go1.12", "go1.17", "go1.21", "go1.27", "go1.99", "go1.21.3", "go1", "bogus"}
	// headers are the build lines of a file.
	headers = []string{"//go:build go1.12\n\n", "//go:build go1.22\n\n", "//go:build go1.99\n\n", "//go:build go1.21 && linux\n\n",
		"//go:build !go1.20\n\n", "// a comment\n//go:build go1.9\n", "//go:build linux\n\n", "//go:build go1.13 || go1.20\n"}
	// names are the constants and variables of a package and what else
	// an expression may name.
	names = []string{"a", "b", "c", "d", "e", "f", "a", "b", "c", "d", "g", "h", "x", "_", "init", "main", "int", "true",
		"iota", "nil", "len", "string", "any", "false", "float64", "error"}
	// typeNames are what stands where a type is expected.
	typeNames = []string{"bool", "int", "int8", "int16", "int32", "int64", "uint", "uint8", "uint16", "uint32", "uint64",
		"uintptr", "float32", "float64", "complex64", "complex128", "string", "byte", "rune", "int", "uint8", "float64",
		"string", "bool", "error", "any", "comparable", "a", "nil", "len", "iota", "true", "x", "(int)", "((string))", "_",
		"*int", "(*int)", "**string", "*a", "*any", "(*len)", "*comparable", "*error", "*uint", "*bool", "*float64"}
	// others are operands that are no constants: pointers, interfaces
	// and nil.
	others = []string{"nil", "(*int)(nil)", "*(*int)(nil)", "any(1)", "error(nil)", "any(nil)", "(*string)(nil)", "any(\"a\")",
		"(*int)(nil) == nil", "any(1) == any(1.5)", "**(**int)(nil)", "(*any)(nil)", "comparable(nil)", "any(a)",
		"*(*float64)(nil)", "*(*string)(nil)", "*(*complex64)(nil)", "*(*bool)(nil)", "*(*uint8)(nil)", "*(*uint)(nil)",
		"*(*uint)(nil)", "*(*int)(nil)", "*(*int8)(nil)"}
	// addressed are operands that make sense of variables: addresses,
	// what pointers point to, and comparisons of them.
	addressed = []string{"&a", "&b", "&c", "*a", "*b", "*d", "&*a", "*&b", "**c", "&&a", "a == nil", "&a == &b", "a != b", "&a == b",
		"*a == *b", "a == &c", "(&a)", "*(&d)", "&(a)", "&x", "*x", "&_", "&iota", "&nil", "&int", "any(&a)", "(*int)(&a)", "any(a) == b",
		"error(a)", "a == any(b)", "&a != nil", "*a + 1", "1 << a", "a << b", "1.5 << a", "a << 1.5", "a >> 2"}
	// lines are comments that move the position of what follows.
	lines = []string{"//line x.go:10\n", "/*line y.go:3:4*/", "//line :7\n", "//line /abs/z.go:1\n", "/*line :5:9*/ ",
		"//line ../up.go:2:2\n", "//line \xff.go:3\n"}
	kinds = []byte("iiiifcsbr")
	ints  = []string{"0", "1", "2", "3", "7", "8", "10", "42", "63", "64", "100", "127", "128", "255", "256", "511", "512", "1074",
		"1075", "32767", "32768", "65535", "65536", "2147483647", "2147483648", "4294967295", "4294967296",
		"9223372036854775807", "9223372036854775808", "18446744073709551615", "18446744073709551616", "0x7f", "0XFF", "0o17",
		"017", "0b101", "1_000", "0x_ff", "1114111", "1114112", "55296", "08", "0b12", "0x", "1__0"}
	floats = []string{"0.0", "1.0", "1.5", "2.5", ".5", "1e3", "1e100", "1e-100", "3.4e38", "3.5e38", "1.7e308", "1.8e308",
		"1e309", "0x1p-2", "1e400", "1_0.2_5", "0x1.8p1", "1e-400", "2.0", "4.0", "1e", "0x1p", "1e1000000000"}
	imags   = []string{"1i", "2.5i", "0i", "1e3i", "0x1p1i", "1e400i", "07i", "0b1i"}
	runes   = []string{"'a'", "'\\n'", "'\\x00'", "'\\u00e9'", "'\\U0001F600'", "'世'", "'\\377'", "'\\''", "''", "'ab'"}
	strs    = []string{`""`, `"a"`, `"abc"`, "`raw`", `"\n"`, `"\xff"`, `"世界"`, `"a" "b"`, "`a\nb`", `"\q"`, "\"\xff\"", "\"a\xe4\xb8\""}
	bools   = []string{"true", "false", "true", "false", "1 < 2", "\"a\" == \"b\""}
	intOps  = []string{"+", "-", "*", "/", "%", "&", "|", "^", "&^", "<<", ">>", "+", "-", "*", "<<"}
	numOps  = []string{"+", "-", "*", "/"}
	compare = []string{"==", "!=", "<", "<=", ">", ">="}
	allOps  = []string{"+", "-", "*", "/", "%", "&", "|", "^", "&^", "<<", ">>", "&&", "||", "==", "!=", "<", "<=", ">", ">="}
	unaries = []string{"-", "+", "^", "!", "~", "&", "*", "<-"}
	// tokens replace a token of a source in an edit.
	tokens = []string{"(", ")", ",", "=", "const", "iota", "1", "x", "int", "+", "<<", ";", "\n", "type", "var", "func", ".",
		"[", "]", "{", "}", "...", "nil", "len", "\"s\"", "1.5", "==", "!", "*", ":", "package", "import", "_", "a", "b"}
)

// leaf is an operand of the kind without an operator.
func (g *generator) leaf(kind byte) string {
	if g.chance(4) {
		return pick(g, names)
	}
	if g.chance(16) {
		return pick(g, others)
	}
	if g.vars && g.chance(10) {
		return pick(g, addressed)
	}
	switch kind {
	case 'i':
		if g.chance(5) {
			return "iota"
		}
		return pick(g, ints)
	case 'f':
		return pick(g, floats)
	case 'c':
		return pick(g, imags)
	case 's':
		return pick(g, strs)
	case 'r':
		return pick(g, runes)
	}
	return pick(g, bools)
}

// typeFor is a type that a value of the kind converts to, most of the
// time.
func (g *generator) typeFor(kind byte) string {
	if g.chance(8) {
		return pick(g, typeNames)
	}
	switch kind {
	case 'i', 'r':
		return pick(g, []string{"int", "int8", "int16", "int32", "int64", "uint", "uint8", "uint16", "uint32", "uint64",
			"uintptr", "byte", "rune", "float64", "float32", "string", "complex128", "any"})
	case 'f':
		return pick(g, []string{"float32", "float64", "int", "uint8", "complex64", "complex128", "any"})
	case 'c':
		return pick(g, []string{"complex64", "complex128", "float64", "int", "any"})
	case 's':
		return pick(g, []string{"string", "any", "error", "comparable"})
	}
	return pick(g, []string{"bool", "any", "bool"})
}

// expr is an expression that is of the kind most of the time.
func (g *generator) expr(kind byte, depth int) string {
	if g.chance(20) {
		kind = pick(g, kinds)
	}
	if depth <= 0 || g.chance(4) {
		return g.leaf(kind)
	}
	sub := func() string { return g.expr(kind, depth-1) }
	switch g.random.IntN(12) {
	case 0:
		return "(" + sub() + ")"
	case 1:
		return g.unary(kind) + sub()
	case 2:
		return g.typeFor(kind) + "(" + sub() + ")"
	case 3:
		if kind == 'b' {
			x := pick(g, kinds)
			return g.expr(x, depth-1) + " " + pick(g, compare) + " " + g.expr(x, depth-1)
		}
		return g.odd(kind, depth)
	}
	return sub() + " " + g.binary(kind) + " " + sub()
}

// unary is an operator before an operand of the kind.
func (g *generator) unary(kind byte) string {
	if g.chance(12) {
		return pick(g, unaries)
	}
	switch kind {
	case 'i', 'r':
		return pick(g, []string{"-", "+", "^"})
	case 'f', 'c':
		return pick(g, []string{"-", "+"})
	case 'b':
		return "!"
	}
	return "+"
}

// binary is an operator between two operands of the kind.
func (g *generator) binary(kind byte) string {
	if g.chance(15) {
		return pick(g, allOps)
	}
	switch kind {
	case 'i', 'r':
		return pick(g, intOps)
	case 'f', 'c':
		return pick(g, numOps)
	case 'b':
		return pick(g, []string{"&&", "||", "==", "!="})
	}
	return "+"
}

// odd is one of the rarer forms: a conversion with no argument, with
// two, with dots, and a call of what is no type.
func (g *generator) odd(kind byte, depth int) string {
	sub := func() string { return g.expr(kind, depth-1) }
	switch g.random.IntN(8) {
	case 0:
		return g.typeFor(kind) + "()"
	case 1:
		return g.typeFor(kind) + "(" + sub() + ", " + sub() + ")"
	case 2:
		return g.typeFor(kind) + "(" + sub() + "...)"
	case 3:
		return pick(g, names) + "(" + sub() + ")"
	case 4:
		return "(" + g.typeFor(kind) + ")(" + sub() + ")"
	case 5:
		return "*" + g.typeFor(kind)
	}
	return sub() + " " + pick(g, compare) + " " + sub()
}

// varSpec is one line of a variable declaration: names, and then a
// type, values or both. One value for several names is as common as a
// value for each.
func (g *generator) varSpec() string {
	kind := pick(g, kinds)
	count := 1
	if g.chance(4) {
		count = 2 + g.random.IntN(2)
	}
	var list []string
	for range count {
		list = append(list, pick(g, names))
	}
	out := strings.Join(list, ", ")
	if g.chance(12) {
		return out
	}
	if g.chance(2) {
		out += " " + g.typeFor(kind)
		if g.chance(3) {
			return out
		}
	}
	if g.chance(4) {
		count = 1
	}
	if g.chance(12) {
		count += g.random.IntN(3) - 1
	}
	var values []string
	for range count {
		values = append(values, g.expr(kind, g.random.IntN(4)))
	}
	return out + " = " + strings.Join(values, ", ")
}

// spec is one line of a constant declaration.
func (g *generator) spec() string {
	kind := pick(g, kinds)
	count := 1
	if g.chance(6) {
		count = 2 + g.random.IntN(2)
	}
	var list []string
	for range count {
		list = append(list, pick(g, names))
	}
	out := strings.Join(list, ", ")
	if g.chance(8) {
		return out
	}
	if g.chance(3) {
		out += " " + g.typeFor(kind)
		if g.chance(12) {
			return out
		}
	}
	if g.chance(12) {
		count += g.random.IntN(3) - 1
	}
	var values []string
	for range count {
		values = append(values, g.expr(kind, g.random.IntN(4)))
	}
	return out + " = " + strings.Join(values, ", ")
}

// decl is a declaration: of variables in a package that has any, half
// of the time.
func (g *generator) decl() string {
	if len(g.corpus) > 0 && g.chance(6) {
		return pick(g, g.corpus)
	}
	if g.chance(30) {
		return pick(g, lines) + g.decl()
	}
	word, spec := "const", g.spec
	if g.vars && g.chance(2) {
		word, spec = "var", g.varSpec
	}
	if g.chance(2) {
		return word + " " + spec()
	}
	out := word + " (\n"
	for range g.random.IntN(6) {
		out += "\t" + spec() + "\n"
	}
	return out + ")"
}

// file is a source file of the package.
func (g *generator) file(name string) string {
	out := ""
	if g.chance(25) {
		out = pick(g, headers)
	}
	out += "package " + name + "\n\n"
	for range 1 + g.random.IntN(4) {
		out += g.decl() + "\n"
	}
	if g.chance(7) {
		out = g.edit(out)
	}
	return out
}

// edit changes a token of the source: drops it, doubles it, or puts
// another in its place.
func (g *generator) edit(source string) string {
	var spans [][2]int
	fset := token.NewFileSet()
	file := fset.AddFile("", -1, len(source))
	var s scanner.Scanner
	s.Init(file, []byte(source), nil, scanner.ScanComments)
	for {
		pos, tok, lit := s.Scan()
		if tok == token.EOF {
			break
		}
		start := file.Offset(pos)
		length := len(lit)
		if length == 0 || tok == token.SEMICOLON {
			length = len(tok.String())
			if tok == token.SEMICOLON && lit == "\n" {
				length = 1
			}
		}
		if end := start + length; end <= len(source) {
			spans = append(spans, [2]int{start, end})
		}
	}
	if len(spans) == 0 {
		return source
	}
	span := pick(g, spans)
	before, token, after := source[:span[0]], source[span[0]:span[1]], source[span[1]:]
	switch g.random.IntN(3) {
	case 0:
		return before + after
	case 1:
		return before + token + " " + token + after
	}
	return before + pick(g, tokens) + after
}

// pkg is a random package: its language version and its files.
func (g *generator) pkg() (string, []string) {
	g.vars = !g.chance(4)
	name := "p"
	if g.chance(15) {
		name = pick(g, []string{"main", "_", "q", "init"})
	}
	sources := []string{g.file(name)}
	for g.chance(5) && len(sources) < 4 {
		if g.chance(6) {
			name = pick(g, []string{"main", "_", "q", "p"})
		}
		sources = append(sources, g.file(name))
	}
	return pick(g, versions), sources
}
