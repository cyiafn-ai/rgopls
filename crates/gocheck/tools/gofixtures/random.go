package main

import (
	"go/scanner"
	"go/token"
	"math/rand/v2"
	"strings"
)

// generator makes random packages of constant, variable and type
// declarations.
type generator struct {
	random *rand.Rand
	// corpus holds real declarations, or nothing in the run of the
	// gate.
	corpus []string
	// vars says that the package in the making declares variables too:
	// three packages of four do.
	vars bool
	// types says that it declares types too and writes types that are
	// more than a name: two packages of three with variables do.
	types bool
	// shapes says that it writes struct and function types too: two
	// packages of three with types do.
	shapes bool
	// faces says that it writes interface types too: two packages of
	// three with struct and function types do.
	faces bool
	// selects says that it selects fields and methods too: two
	// packages of three with interface types do.
	selects bool
	// composes says that it writes composite literals too: two
	// packages of three that select do.
	composes bool
	// indexes says that it writes index and slice expressions too:
	// three packages of four that select do.
	indexes bool
	// asserts says that it writes type assertions too: three
	// packages of four that select do.
	asserts bool
	// calls says that it calls built-in and, if it declares, other
	// functions too: two packages of three do.
	calls bool
	// declares says that it declares functions and methods too: one
	// package of two does.
	declares bool
	// imports says that its files import packages that the record
	// brings along and use them: one package of three does.
	imports bool
	// generics says that one type declaration in three has type
	// parameters: one package of three with types does.
	generics bool
	// arity is how many type parameters a declared name mostly has in
	// such a package, so that a type with type arguments mostly names
	// a generic type and gives it as many as it takes.
	arity map[string]int
	// tnames are the type parameters of the type declaration that is
	// being written, which its types name too.
	tnames []string
	// later are the types that a composing file declares after the
	// one that is being written.
	later []string
}

func pick[T any](g *generator, of []T) T { return of[g.random.IntN(len(of))] }

// chance reports true once in n times.
func (g *generator) chance(n int) bool { return g.random.IntN(n) == 0 }

var (
	// versions are the language versions of a package: most have none.
	versions = []string{"", "", "", "", "", "", "go1.12", "go1.17", "go1.21", "go1.22", "go1.23", "go1.27", "go1.99", "go1.21.3", "go1", "bogus"}
	// headers are the build lines of a file.
	headers = []string{"//go:build go1.12\n\n", "//go:build go1.22\n\n", "//go:build go1.23\n\n", "//go:build go1.99\n\n", "//go:build go1.21 && linux\n\n",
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
	// declared are the names of the types of a package. They are few,
	// so that types name each other and themselves.
	declared = []string{"T", "U", "V", "A", "B", "T", "U", "T"}
	// lengths are what stands between the brackets of an array type.
	lengths = []string{"2", "2", "1", "3", "0", "2.0", "1.5", "-1", "c", "a", "T", "int", "nil", "\"a\"", "1 << 62", "1 << 64",
		"'a'", "x", "iota", "c + 1", "len", "1i", "0i", "true", "_", "(2)", "uint8(2)", "T(2)", "2 << a"}
	// composed are operands that make sense of values of the types
	// that are more than a name.
	composed = []string{"<-a", "<-b", "<-c", "(<-a)", "<-<-a", "a == nil", "b == nil", "a == b", "c != d", "[]byte(a)", "string(b)",
		"[]rune(c)", "T(a)", "U(b)", "V(c)", "A(d)", "B(a)", "T(nil)", "U(1)", "[2]int(a)", "(*[2]int)(b)", "[]int(c)", "*a == *b",
		"(*T)(a)", "(*U)(&b)", "[]T(nil)", "map[T]U(nil)", "(chan T)(a)", "(<-chan int)(b)", "a < b", "a + b", "-a", "a << 1",
		"T(a) == b", "&a == &b", "[2]T(a)", "*(*T)(nil)", "<-(chan T)(nil)", "<-(chan int)(nil) + 1", "<-(<-chan string)(nil)"}
	// typedVars are the variables that a typed file declares with a
	// type and no value.
	typedVars = []string{"a", "b", "c", "d", "e"}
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
		"[", "]", "{", "}", "...", "nil", "len", "\"s\"", "1.5", "==", "!", "*", ":", "package", "import", "_", "a", "b", "chan",
		"map", "<-", "T", "U", "[]", "[2]", "q", "\"q\"", "r"}
)

// leaf is an operand of the kind without an operator.
func (g *generator) leaf(kind byte) string {
	if g.chance(4) {
		return pick(g, names)
	}
	if g.chance(60) {
		return pick(g, subscripted)
	}
	if g.imports && g.chance(6) {
		return g.imported()
	}
	if g.chance(16) {
		return pick(g, others)
	}
	if g.vars && g.chance(10) {
		return pick(g, addressed)
	}
	if g.shapes && g.chance(12) {
		return pick(g, shapedUses)
	}
	if g.faces && g.chance(8) {
		return pick(g, facedUses)
	}
	if g.composes && g.chance(6) {
		return pick(g, composedUses)
	}
	if g.indexes && g.chance(7) {
		return pick(g, indexedUses)
	}
	if g.asserts && g.chance(8) {
		return pick(g, assertedUses)
	}
	if g.calls && g.chance(10) {
		if g.declares && g.chance(2) {
			return pick(g, funcUses)
		}
		return pick(g, calledUses)
	}
	if g.selects && g.chance(6) {
		if g.chance(2) {
			return g.selector(pick(g, names))
		}
		return pick(g, selectedUses)
	}
	if g.types && g.chance(6) {
		if g.chance(3) {
			return pick(g, declared)
		}
		return pick(g, composed)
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
	if g.types && g.chance(3) {
		return g.typ(g.random.IntN(3))
	}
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
	if g.selects && g.chance(12) {
		return g.selector(sub())
	}
	if g.indexes && g.chance(10) {
		return g.indexed(sub())
	}
	if g.asserts && g.chance(12) {
		return g.asserted(sub())
	}
	if g.calls && g.chance(10) {
		return g.called(sub)
	}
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

// typ is a type as written: a name, of a declared type half of the
// time, or a type made of types.
func (g *generator) typ(depth int) string {
	if g.shapes && g.chance(4) {
		return g.shaped(depth)
	}
	if g.faces && g.chance(4) {
		return g.faced(depth)
	}
	if g.imports && g.chance(8) {
		return g.importedType()
	}
	if g.selects && g.chance(30) {
		return g.selector(pick(g, []string{"a", "T", "x", "b"}))
	}
	if g.indexes && g.chance(30) || g.generics && g.chance(6) {
		return g.instance(depth)
	}
	if g.asserts && g.chance(40) {
		return g.asserted(pick(g, []string{"a", "x", "T"}))
	}
	if depth <= 0 || g.chance(3) {
		if len(g.tnames) > 0 && g.chance(2) {
			return pick(g, g.tnames)
		}
		if g.chance(2) {
			return pick(g, declared)
		}
		return pick(g, typeNames)
	}
	sub := func() string { return g.typ(depth - 1) }
	switch g.random.IntN(14) {
	case 0, 1:
		return "*" + sub()
	case 2, 3:
		return "[]" + sub()
	case 4, 5, 6:
		return "[" + pick(g, lengths) + "]" + sub()
	case 7:
		return "[" + g.expr('i', g.random.IntN(3)) + "]" + sub()
	case 8, 9:
		return "map[" + sub() + "]" + sub()
	case 10:
		return "chan " + sub()
	case 11:
		return pick(g, []string{"<-chan ", "chan<- "}) + sub()
	case 12:
		return "(" + sub() + ")"
	}
	return pick(g, []string{"[...]", "[]", "*", "chan "}) + pick(g, declared)
}

// typeSpec is one line of a type declaration: a name and a type, one
// time in three with the sign that makes the name an alias.
func (g *generator) typeSpec() string {
	name := pick(g, declared)
	if g.chance(12) {
		name = pick(g, names)
	}
	if g.chance(30) {
		return name
	}
	name = g.declaring(name)
	defer func() { g.tnames = nil }()
	if g.chance(3) {
		name += " ="
	}
	return name + " " + g.typ(g.random.IntN(4))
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
// of the time, and of types in a package that has any, one time in
// three.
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
	if g.types && g.chance(3) {
		word, spec = "type", g.typeSpec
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

// operand is a variable of a typed file, or now and then another
// operand.
func (g *generator) operand() string {
	if g.chance(8) {
		return g.leaf(pick(g, kinds))
	}
	if g.imports && g.chance(5) {
		return g.imported()
	}
	if g.chance(12) {
		return pick(g, declared) + "(" + pick(g, typedVars) + ")"
	}
	if g.selects && g.chance(3) {
		if g.chance(5) {
			return g.selector(pick(g, declared))
		}
		return g.selector(pick(g, typedVars))
	}
	if g.indexes && g.chance(3) {
		return g.indexed(pick(g, typedVars))
	}
	if g.asserts && g.chance(3) {
		return g.asserted(pick(g, typedVars))
	}
	if g.calls && g.chance(4) {
		return g.called(func() string { return pick(g, typedVars) })
	}
	return pick(g, typedVars)
}

// use is an expression over the variables of a typed file: what a
// value of a type that is more than a name can stand in.
func (g *generator) use() string {
	x, y := g.operand(), g.operand()
	switch g.random.IntN(16) {
	case 0, 1:
		return x + " " + pick(g, []string{"==", "!=", "==", "<"}) + " " + y
	case 2:
		return x + " == nil"
	case 3, 4:
		return "<-" + x
	case 5, 6, 7:
		return g.typ(g.random.IntN(3)) + "(" + x + ")"
	case 8:
		return "*" + x
	case 9:
		return "&" + x
	case 10:
		return x + " " + pick(g, allOps) + " " + y
	case 11:
		return pick(g, unaries) + x
	case 12:
		return "(" + g.use() + ")"
	case 13:
		return g.use() + " " + pick(g, []string{"==", "+", "&&", "!="}) + " " + g.use()
	}
	return x
}

// typedDecls are the declarations of a typed file: most of the types
// T, U, V, A and B, variables of types made of them, and variables
// and constants whose values use those. So the types are used, where
// the other random files mostly name what is not declared. In a
// package that selects, half of the types are struct and interface
// types and half of the variables are of the declared types, so that
// a selector finds something.
func (g *generator) typedDecls() []string {
	var out []string
	for _, name := range []string{"T", "U", "V", "A", "B"} {
		if g.chance(4) {
			continue
		}
		name = g.declaring(name)
		if g.chance(3) {
			name += " ="
		}
		typ := g.typ(1 + g.random.IntN(2))
		if g.selects && g.chance(2) {
			typ = g.structType(1 + g.random.IntN(2))
			if g.chance(3) {
				typ = g.faced(1 + g.random.IntN(2))
			}
		}
		out = append(out, "type "+name+" "+typ)
		g.tnames = nil
	}
	for _, name := range typedVars[:2+g.random.IntN(4)] {
		typ := g.typ(g.random.IntN(3))
		if g.selects && g.chance(2) {
			typ = pick(g, []string{"", "", "*", "**"}) + pick(g, declared)
		}
		out = append(out, "var "+name+" "+typ)
	}
	for range 1 + g.random.IntN(5) {
		name := pick(g, []string{"f", "g", "h", "f, g", "g, h", "f, ok", "_", "f, g, h"})
		word := "var "
		if g.chance(8) {
			word = "const "
		}
		if g.chance(4) {
			name += " " + g.typ(g.random.IntN(2))
		}
		value := g.use()
		if g.chance(12) {
			value += ", " + g.use()
		}
		out = append(out, word+name+" = "+value)
	}
	g.random.Shuffle(len(out), func(i, j int) { out[i], out[j] = out[j], out[i] })
	return out
}

// file is a source file of the package.
func (g *generator) file(name string) string {
	out := ""
	if g.chance(25) {
		out = pick(g, headers)
	}
	out += "package " + name + "\n\n"
	if g.imports && !g.chance(5) {
		out += g.importDecls()
	}
	composing := g.composes && !g.chance(3)
	if composing {
		out += strings.Join(g.composingDecls(), "\n") + "\n"
	} else if g.selects && !g.chance(3) {
		out += strings.Join(g.selectingDecls(), "\n") + "\n"
	} else if g.types && g.chance(2) {
		out += strings.Join(g.typedDecls(), "\n") + "\n"
	}
	more := 1 + g.random.IntN(4)
	if composing && g.chance(2) {
		more = 0
	}
	for range more {
		out += g.decl() + "\n"
	}
	if g.declares {
		out += g.funcDecls()
		if g.calls && g.chance(2) {
			for _, decl := range callingDecls {
				if g.chance(2) {
					out += decl + "\n"
				}
			}
		}
	}
	if g.imports {
		if g.chance(2) {
			out += g.importing()
		}
		if g.chance(20) {
			out += g.importDecls()
		}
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
	g.types = g.vars && !g.chance(3)
	g.shapes = g.types && !g.chance(3)
	g.faces = g.shapes && !g.chance(3)
	g.selects = g.faces && !g.chance(3)
	g.composes = g.selects && !g.chance(3)
	g.indexes = g.selects && !g.chance(4)
	g.asserts = g.selects && !g.chance(4)
	g.calls = !g.chance(3)
	g.declares = g.chance(2)
	g.imports = g.chance(3)
	g.generics = g.types && g.chance(3)
	g.arity = map[string]int{}
	for _, name := range []string{"T", "U", "V", "A", "B"} {
		if g.generics && g.chance(2) {
			g.arity[name] = 1 + g.random.IntN(5)/2
		}
	}
	name := "p"
	if g.chance(15) {
		name = pick(g, []string{"main", "_", "q", "init"})
	}
	sources := []string{source(g.file(name))}
	for g.chance(5) && len(sources) < 4 {
		if g.chance(6) {
			name = pick(g, []string{"main", "_", "q", "p"})
		}
		sources = append(sources, source(g.file(name)))
	}
	if g.imports {
		sources = append(sources, g.dependencies()...)
	}
	return pick(g, versions), sources
}
