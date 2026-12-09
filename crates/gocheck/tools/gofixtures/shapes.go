package main

import "strings"

var (
	// fieldNames are the names of the fields of a struct type and of
	// the parameters of a function type. They are few, so that two
	// of one type have one name now and then.
	fieldNames = []string{"x", "y", "z", "x", "y", "a", "_", "T", "U", "X", "int", "b"}
	// embedded are the types of fields without a name.
	embedded = []string{"T", "U", "V", "A", "*T", "*U", "*V", "int", "*int", "string", "any", "error", "*any", "*error",
		"**T", "(T)", "*(U)", "[]int", "a", "nil", "comparable", "*comparable", "T", "U", "*B", "B", "x", "*x", "_", "*_", "a.T", "*x.U"}
	// tags are what follows the type of a field.
	tags = []string{`"t"`, "`r`", `"t"`, `"a:\"b\""`, `""`, `"\xff"`, "\"\xff\"", "1", "'a'", `"\q"`, `"é"`, "``", `"u"`, "`t`"}
	// shapedNames are struct and function types where a type has no
	// room for types inside it.
	shapedNames = []string{"struct{}", "func()", "struct{ x int }", "func(int) int", "struct{ T }", "func(T) U", "*struct{ x T }",
		"struct{ x, y int }", "func(x int)", "func(...int)", "struct{ *U }", "func() (T, U)", "struct{ x int \"t\" }",
		"struct{ y string }", "func(string) bool", "struct{ x []int }", "struct{ x func() }", "func(x, y T) (z U)"}
	// shapedUses are operands that make sense of values of struct and
	// function types.
	shapedUses = []string{"a == b", "c != d", "a == nil", "b == nil", "struct{ x int }(a)", "(func())(b)", "(func(int) int)(nil)",
		"T(a) == T(b)", "*(*struct{ x int })(nil)", "(*T)(nil) == (*U)(nil)", "a == struct{}(b)", "(func())(nil) == nil",
		"[2]struct{ x int }(a)", "[1]func()(b)", "*(*T)(nil) == *(*T)(nil)", "*(*U)(nil) == a", "(*struct{ x, x int })(nil)",
		"(func(x, x int))(nil)", "struct{ x int \"t\" }(a)", "(*struct{ T })(&a)", "func()(nil)", "(func(T) U)(c)", "a()", "b(1)",
		"*(*struct{ x func() })(nil) == *(*struct{ x func() })(nil)", "*(*struct{ x []int; y T })(nil) == c", "T(a)", "U(b)",
		"V(c)", "A(nil)", "(func(...int))(a)", "(func([]int))(b)", "struct{ y int }(*(*struct{ x int })(nil))"}
)

// structType is a struct type as written.
func (g *generator) structType(depth int) string {
	var fields []string
	for range g.random.IntN(4) {
		fields = append(fields, g.field(depth))
	}
	if g.chance(4) {
		return "struct {\n\t" + strings.Join(fields, "\n\t") + "\n}"
	}
	return "struct { " + strings.Join(fields, "; ") + " }"
}

// field is one line of a struct type: names and a type, or a type
// alone, and now and then a tag.
func (g *generator) field(depth int) string {
	out := pick(g, embedded)
	if !g.chance(4) {
		out = pick(g, fieldNames)
		for g.chance(4) {
			out += ", " + pick(g, fieldNames)
		}
		out += " " + g.typ(depth-1)
	}
	if g.chance(5) {
		out += " " + pick(g, tags)
	}
	return out
}

// funcType is a function type as written: half have a result.
func (g *generator) funcType(depth int) string {
	out := "func(" + g.params(depth, true) + ")"
	switch g.random.IntN(6) {
	case 0:
		return out + " " + g.typ(depth-1)
	case 1, 2:
		return out + " (" + g.params(depth, false) + ")"
	}
	return out
}

// params are the parameters or the results of a function type: all
// with a name or all without, but for one list in a dozen. The last
// parameter takes the rest of the arguments one time in four, and
// any other one or a result rarely.
func (g *generator) params(depth int, variadic bool) string {
	named := g.chance(2)
	var list []string
	count := g.random.IntN(4)
	for at := range count {
		typ := g.typ(depth - 1)
		if (variadic && at == count-1 && g.chance(4)) || g.chance(40) {
			typ = "..." + typ
		}
		if named != g.chance(12) {
			typ = pick(g, fieldNames) + " " + typ
			if g.chance(5) {
				typ = pick(g, fieldNames) + ", " + typ
			}
		}
		list = append(list, typ)
	}
	return strings.Join(list, ", ")
}

// shaped is a struct or a function type.
func (g *generator) shaped(depth int) string {
	if depth <= 0 {
		return pick(g, shapedNames)
	}
	if g.chance(2) {
		return g.structType(depth)
	}
	return g.funcType(depth)
}
