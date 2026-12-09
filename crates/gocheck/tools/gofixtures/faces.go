package main

import "strings"

var (
	// methodNames are the names of the methods of an interface type.
	// They are few, so that two of one interface have one name now
	// and then.
	methodNames = []string{"m", "n", "m", "o", "x", "m", "n", "_", "String", "Error", "T", "a", "y"}
	// elements are what an interface type holds beside methods:
	// interfaces, other types and unions.
	elements = []string{"T", "U", "V", "A", "B", "T", "U", "error", "any", "comparable", "int", "~int", "string", "~string",
		"int | string", "~int | ~string", "T | U", "~T", "~U | int", "interface{}", "interface{ m() }", "*T", "[]int", "~[]int",
		"struct{}", "~struct{}", "interface{ comparable }", "interface{ int }", "~float64 | ~int", "int | int", "int | ~int",
		"x", "nil", "~x", "(int)", "~(int)", "(~int)", "func()", "~func()", "error | int", "comparable | int", "any | int",
		"interface{ m() } | int", "interface{ m(); n() }", "interface{ T; m() }", "interface{ U }", "T | V | A", "~A | B",
		"interface{ int | string }", "interface{ m(int) }", "*U | []V", "a", "~a", "T | T", "~T | T", "[2]int | [3]int"}
	// facedNames are interface types where a type has no room for
	// types inside it.
	facedNames = []string{"interface{}", "interface{ m() }", "interface{ m(); n() }", "interface{ T }", "interface{ error }",
		"interface{ int }", "interface{ ~int | ~string }", "interface{ m() int }", "interface{ m(); m() }",
		"interface{ comparable }", "interface{ m(int) }", "interface{ String() string }", "interface{ Error() string }",
		"interface{ U; m() }", "interface{ T; U }", "interface{ n(); m() }", "*interface{ m() }", "interface{ m() T }",
		"interface{ V }", "interface{ A; B }", "interface{ m(T) U }"}
	// facedUses are operands that make sense of values of interface
	// types: what converts, is assigned and is compared asks for the
	// methods of both sides.
	facedUses = []string{"a == b", "c != d", "a == nil", "T(a)", "U(b)", "V(c)", "A(d)", "B(e)", "interface{ m() }(a)",
		"any(a) == b", "error(a)", "interface{ Error() string }(b)", "(interface{})(c) == d", "interface{ m() }(nil) == a",
		"interface{ comparable }(a)", "interface{ int }(1)", "a == 1", "b == \"s\"", "T(nil) == U(nil)", "U(nil) == T(nil)",
		"interface{ m(); n() }(a) == interface{ n(); m() }(b)", "(*interface{ m() })(nil)", "*(*T)(nil) == *(*U)(nil)",
		"error(nil) == interface{ Error() string }(nil)", "T(U(nil))", "U(T(nil))", "V(A(nil)) == B(nil)", "T(b)", "U(a)",
		"interface{ T }(nil)", "interface{ U }(nil) == a", "interface{ T; U }(nil)", "interface{ m(); m() }(nil) == nil",
		"T(1)", "U(\"s\")", "T(struct{}{})", "any(T(nil))", "T(any(nil))", "T(error(nil))", "error(U(nil))",
		"interface{ m() T }(a)", "interface{ m() U }(b) == c", "struct{ x T }(c)", "(func(T) U)(nil) == nil",
		"*(*struct{ x T })(nil) == *(*struct{ x T })(nil)", "*(*struct{ x U })(nil) == c", "[2]T(a)", "[]U(nil)"}
)

// faced is an interface type as written.
func (g *generator) faced(depth int) string {
	if depth <= 0 {
		return pick(g, facedNames)
	}
	var list []string
	for range g.random.IntN(5) {
		list = append(list, g.element(depth))
	}
	if g.chance(60) {
		for range 9 + g.random.IntN(6) {
			list = append(list, pick(g, []string{"m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z", "aa",
				"ab", "ac", "ad", "ae", "af", "ag", "ah", "ai", "aj"})+"()")
		}
	}
	if g.chance(4) {
		return "interface {\n\t" + strings.Join(list, "\n\t") + "\n}"
	}
	return "interface{ " + strings.Join(list, "; ") + " }"
}

// element is one line of an interface type: a method half of the
// time, or a type, or a union of types with and without tildes.
func (g *generator) element(depth int) string {
	switch g.random.IntN(8) {
	case 0, 1, 2, 3:
		return pick(g, methodNames) + g.funcType(depth)[len("func"):]
	case 4, 5:
		return pick(g, elements)
	case 6:
		return pick(g, declared)
	}
	var terms []string
	for range 1 + g.random.IntN(4) {
		term := g.typ(depth - 1)
		if g.chance(8) {
			term = pick(g, elements)
		}
		if g.chance(3) {
			term = "~" + term
		}
		terms = append(terms, term)
	}
	return strings.Join(terms, " | ")
}
