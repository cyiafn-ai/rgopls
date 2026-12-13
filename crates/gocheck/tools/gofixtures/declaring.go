package main

import "strings"

var (
	// funcNames are the names of random functions and methods: some
	// are the names of fields and variables of the other files, and
	// some have rules of their own.
	funcNames = []string{"f", "g", "h", "m", "n", "m", "n", "x", "y", "X", "M", "init", "main", "_", "a", "T", "Error"}
	// receivers are what a random method is declared on, mostly the
	// types of a selecting file, and what may not have methods.
	receivers = []string{"T", "*T", "U", "*U", "V", "*V", "T", "U", "(T)", "(*U)", "*(V)", "int", "error", "*error",
		"**T", "[]T", "undefined", "a", "any", "struct{}", "A", "B", "T, U", "", "x, y T", "_ T", "t T", "u *U", "v V"}
	// recvArgs are receivers with type arguments of a random method of
	// a package with generic types: on its generic types, with one to
	// three type parameters, blank ones, and what is no name or no
	// generic type.
	recvArgs = []string{"T[P]", "*T[P]", "T[P, Q]", "*T[P, Q]", "U[P]", "*U[P, Q, R]", "(V[P])", "*(V[P, Q])", "A[P]",
		"B[P, Q]", "T[_]", "T[_, Q]", "x T[P]", "t *T[P, Q]", "u U[Q]", "T[int]", "T[[]P]", "T[P, P]", "T[T]", "int[P]",
		"q.T[P]", "undefined[P]", "a[P]", "T[P][Q]", "T[P,]", "_ *U[P]", "a, b T[P]", "T[P], U[Q]"}
	// funcParams are the parameters of a random function.
	funcParams = []string{"", "", "int", "x int", "x, y T", "...int", "a int, b ...string", "_ int", "T", "x [2]T",
		"f func()", "t T", "x undefined", "x, x int", "int, string", "p *U", "e error", "i interface{ m() }",
		"x int, p *int, s []int", "m map[int]string, ch chan int", "x, y int, ok bool", "rc <-chan int, sc chan<- int",
		"s string, t T", "x float64, z complex128"}
	// funcResults are the results of a random function.
	funcResults = []string{"", "", "", "int", "(int)", "(r int)", "(T, error)", "()", "(x, y int)", "U", "*T", "(t T)", "int",
		"(r int, ok bool)", "string", "(int, string)"}
)

// funcDecl is a random declaration of a function or a method, with no
// body, an empty one or one of statements that go straight on. Its
// signature has random types now and then.
func (g *generator) funcDecl() string {
	out := "func "
	if !g.chance(3) {
		out += "(" + pick(g, receivers) + ") "
	}
	out += pick(g, funcNames) + "("
	if g.chance(6) {
		out += "x " + g.typ(1)
	} else {
		out += pick(g, funcParams)
	}
	out += ")"
	if g.chance(8) {
		out += " " + g.typ(1)
	} else if result := pick(g, funcResults); result != "" {
		out += " " + result
	}
	switch g.random.IntN(6) {
	case 0:
		return out
	case 1:
		return out + " {\n}"
	case 2:
		return out + " {}"
	}
	return out + " " + g.block(2)
}

// funcDecls are the random functions and methods of a file: one in
// five has type parameters, and half of those of a package with
// generic types.
func (g *generator) funcDecls() string {
	var out []string
	for range g.random.IntN(5) {
		if g.generics && len(g.arity) > 0 && g.chance(4) {
			out = append(out, g.genericMethod())
		} else if g.chance(5) || g.generics && g.chance(2) {
			out = append(out, g.genericFunc())
		} else {
			out = append(out, g.funcDecl())
		}
	}
	if g.chance(4) {
		out = append(out, "var "+pick(g, []string{"f", "g", "x", "v", "fl"})+" = "+g.funcLit(1))
	}
	if len(out) == 0 {
		return ""
	}
	return strings.Join(out, "\n") + "\n"
}
