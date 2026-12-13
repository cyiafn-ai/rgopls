package main

import "strings"

var (
	// indexedUses are operands that index or slice what a package may
	// or may not declare.
	indexedUses = []string{"\"abc\"[1]", "\"abc\"[3]", "\"abc\"[1:]", "\"abc\"[1:2:3]", "[]int{1}[0]", "[]int{}[1:]",
		"[2]int{}[1]", "[2]int{}[1:]", "[2]int{}[2]", "map[string]int{}[\"a\"]", "map[string]int{}[1]", "a[0]", "a[1:]",
		"b[\"a\"]", "c[0]", "c[1:2]", "c[2:1]", "d[0][1]", "T[int]", "a[1, 2]", "(*[3]int)(nil)[1:]", "(*[3]int)(nil)[3]",
		"[]T{}[0]", "a[:]", "a[v]", "a[1.5]", "a[-1]", "x[0]", "1[0]", "nil[0]", "\"\"[0:0]", "a[0] == b[0]", "&a[0]",
		"&b[\"a\"]", "a[0:5]", "a[::]", "map[int][2]int{}[0][1:]", "*a[0]", "a[0].x", "T{}.x[0]", "[]*T{nil}[0].x",
		"T[int]{}", "T[string]{x: 1}", "U[int](a)", "new(T[int]).x", "[]T[int]{{}}[0]", "T[int]{} == T[int]{}", "T[T[int]]{}",
		"U[int, string]{}", "len(T[[]int]{})", "(*T[int])(nil)", "T[int].m", "V[string](nil)", "A[int]{1}[0]", "B[bool](b)"}
	// indexValues are what stands between the brackets of an index or
	// slice expression.
	indexValues = []string{"0", "0", "1", "1", "2", "3", "5", "-1", "c", "v", "1.5", "1.0", "\"a\"", "'a'", "nil", "iota",
		"1 << 70", "int8(1)", "uint(2)", "T", "x", "a", "c + 1", "big", "t", "4"}
	// plainArgs are type arguments that many constraints take.
	plainArgs = []string{"int", "int", "string", "T", "*T", "[]int", "P", "P", "Q", "*P", "[]P", "struct{}", "any", "error", "q.N"}
	// typeArgs are what stands between the brackets of a type with
	// type arguments.
	typeArgs = []string{"int", "string", "T", "int, string", "1", "x", "[]int", "U", "any", "T[int]", "U[string]", "*T", "struct{}",
		"P", "func()", "map[string]int", "interface{ m() }", "comparable", "error", "string, T[int]", "*U[P]", "[2]T[P]", "[]P", "B"}
)

// indexed is an index or slice expression of the operand x.
func (g *generator) indexed(x string) string {
	if g.chance(5) {
		x = "(" + x + ")"
	}
	at := func() string { return pick(g, indexValues) }
	switch g.random.IntN(12) {
	case 0, 1, 2, 3:
		return x + "[" + at() + "]"
	case 4:
		return x + "[" + at() + ":" + at() + "]"
	case 5:
		return x + "[:" + at() + "]"
	case 6:
		return x + "[" + at() + ":]"
	case 7:
		return x + "[:]"
	case 8:
		return x + "[" + at() + ":" + at() + ":" + at() + "]"
	case 9:
		return x + "[:" + at() + ":" + at() + "]"
	case 10:
		return x + "[" + at() + ", " + at() + "]"
	}
	return x + "[" + at() + "][" + at() + "]"
}

// instance is a type with type arguments: the declared types of a
// package with generic types and the types of a package it imports
// get types of every kind as arguments, mostly a generic type as many
// as it takes, and any other package gets one argument for a type
// that is not generic.
func (g *generator) instance(depth int) string {
	name := pick(g, declared)
	if g.imports && g.chance(4) {
		name = "q." + pick(g, []string{"T", "U", "Pub", "Fn", "T", "A", "N", "C"})
	}
	if !g.generics || g.chance(6) {
		return name + "[" + pick(g, typeArgs) + "]"
	}
	count := g.arity[name]
	for tries := 0; count == 0 && tries < 3 && !strings.HasPrefix(name, "q."); tries++ {
		name = pick(g, declared)
		count = g.arity[name]
	}
	if count == 0 || g.chance(8) {
		count = 1 + g.random.IntN(3)
	}
	args := make([]string, count)
	for i := range args {
		args[i] = g.typ(depth - 1)
		if g.chance(3) {
			args[i] = pick(g, plainArgs)
		}
	}
	out := name + "[" + strings.Join(args, ", ")
	if g.chance(20) {
		out += ","
	}
	return out + "]"
}
