package main

var (
	// indexedUses are operands that index or slice what a package may
	// or may not declare.
	indexedUses = []string{"\"abc\"[1]", "\"abc\"[3]", "\"abc\"[1:]", "\"abc\"[1:2:3]", "[]int{1}[0]", "[]int{}[1:]",
		"[2]int{}[1]", "[2]int{}[1:]", "[2]int{}[2]", "map[string]int{}[\"a\"]", "map[string]int{}[1]", "a[0]", "a[1:]",
		"b[\"a\"]", "c[0]", "c[1:2]", "c[2:1]", "d[0][1]", "T[int]", "a[1, 2]", "(*[3]int)(nil)[1:]", "(*[3]int)(nil)[3]",
		"[]T{}[0]", "a[:]", "a[v]", "a[1.5]", "a[-1]", "x[0]", "1[0]", "nil[0]", "\"\"[0:0]", "a[0] == b[0]", "&a[0]",
		"&b[\"a\"]", "a[0:5]", "a[::]", "map[int][2]int{}[0][1:]", "*a[0]", "a[0].x", "T{}.x[0]", "[]*T{nil}[0].x"}
	// indexValues are what stands between the brackets of an index or
	// slice expression.
	indexValues = []string{"0", "0", "1", "1", "2", "3", "5", "-1", "c", "v", "1.5", "1.0", "\"a\"", "'a'", "nil", "iota",
		"1 << 70", "int8(1)", "uint(2)", "T", "x", "a", "c + 1", "big", "t", "4"}
	// typeArgs are what stands between the brackets of a type with
	// type arguments.
	typeArgs = []string{"int", "string", "T", "int, string", "1", "x", "[]int", "U", "any"}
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

// instance is a type with type arguments, which no type of a package
// that the checker checks has.
func (g *generator) instance() string {
	return pick(g, declared) + "[" + pick(g, typeArgs) + "]"
}
