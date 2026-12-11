package main

import "strings"

var (
	// locals are the left sides of the statements of a random body:
	// names its own declarations, its parameters and the package
	// declare, and what is no name.
	locals = []string{"x", "y", "z", "a", "b", "_", "ok", "r", "t", "x", "y", "z", "v", "x.n", "*p", "s[0]", "m[1]", "(x)",
		"1", "f()", "c", "T", "len"}
	// localValues are values that make sense of what a random body may
	// have declared.
	localValues = []string{"x", "y", "z", "a", "b", "1", "\"s\"", "nil", "x + 1", "y * 2", "-z", "x == y", "1.5", "'a'",
		"[]int{1}", "map[int]string{}", "make(chan int)", "&x", "*p", "s[0]", "m[1]", "<-ch", "T{}", "t.n", "r", "ok",
		"len(s)", "f", "true", "c", "iota", "x.(int)", "any(x)", "_"}
	// assignOps are the operators of an assignment.
	assignOps = []string{"=", "=", ":=", ":=", ":=", "+=", "-=", "*=", "/=", "%=", "<<=", "&^=", "|="}
)

// localValue is a value for a statement of a random body: mostly one
// that makes sense of the names a body declares, now and then a
// random expression or a call.
func (g *generator) localValue() string {
	switch g.random.IntN(6) {
	case 0:
		if g.types {
			return g.use()
		}
		return g.expr(pick(g, kinds), 2)
	case 1:
		if g.calls && g.declares {
			return pick(g, funcUses)
		}
	}
	return pick(g, localValues)
}

// localValues is a list of one to three values.
func (g *generator) localList(most int) string {
	out := []string{g.localValue()}
	for len(out) < most && g.chance(3) {
		out = append(out, g.localValue())
	}
	return strings.Join(out, ", ")
}

// stmt is a random statement of a body that goes straight on, with
// blocks down to depth, or a declaration of local types.
func (g *generator) stmt(depth int) string {
	switch g.random.IntN(31) {
	case 0, 1, 2:
		lhs := pick(g, locals)
		for g.chance(3) {
			lhs += ", " + pick(g, locals)
		}
		return lhs + " " + pick(g, assignOps) + " " + g.localList(3)
	case 3, 4:
		out := "var " + pick(g, []string{"x", "y", "z", "a", "x, y", "a, b", "_", "v"})
		if g.chance(2) {
			out += " " + g.typ(g.random.IntN(2))
			if g.chance(2) {
				return out
			}
		}
		return out + " = " + g.localList(2)
	case 5:
		return "const " + pick(g, []string{"c", "k", "x", "c, k"}) + " = " + g.leaf(pick(g, kinds))
	case 6:
		return pick(g, []string{"x", "y", "z", "s[0]", "m[1]", "*p", "t.n", "c", "s"}) + pick(g, []string{"++", "--"})
	case 7:
		return pick(g, []string{"ch", "x", "c", "rc", "sc"}) + " <- " + g.localValue()
	case 8:
		return pick(g, []string{"go ", "defer "}) + g.called(g.localValue)
	case 9:
		if g.chance(3) {
			return "return"
		}
		return "return " + g.localList(3)
	case 10:
		if depth > 0 {
			return g.block(depth - 1)
		}
	case 11:
		return "_ = " + pick(g, locals)
	case 12:
		return g.called(g.localValue)
	case 13:
		if g.chance(4) {
			return ";"
		}
		return "panic(" + g.localValue() + ")"
	case 14:
		return g.localValue()
	case 15, 16:
		if depth > 0 {
			return pick(g, []string{"f", "x", "q", "_"}) + " " + pick(g, []string{":=", "=", ":="}) + " " + g.funcLit(depth-1)
		}
	case 17:
		if depth > 0 {
			return pick(g, []string{"", "", "go ", "defer "}) + g.funcLit(depth-1) + "(" + g.localList(2) + ")"
		}
	case 18, 19:
		if g.chance(4) {
			return "type (\n\t" + g.typeSpec() + "\n\t" + g.typeSpec() + "\n)"
		}
		return "type " + g.typeSpec()
	case 20, 21:
		if depth > 0 {
			return g.ifStmt(depth - 1)
		}
	case 22, 23:
		if depth > 0 {
			return g.switchStmt(depth - 1)
		}
	case 24, 25:
		if depth > 0 {
			return g.forStmt(depth - 1)
		}
	case 26, 27:
		return pick(g, []string{"break", "continue", "fallthrough", "break L", "continue L", "goto L", "goto M", "break M"})
	case 28, 29, 30:
		if depth > 0 {
			return pick(g, []string{"L", "M", "L", "_"}) + ":" + pick(g, []string{" ", "\n\t"}) + g.stmt(depth-1)
		}
	}
	return pick(g, []string{"x", "y", "z", "a"}) + " := " + g.localValue()
}

// condition is a random condition, now and then no boolean.
func (g *generator) condition() string {
	return pick(g, []string{"x == y", "ok", "true", "x < 1", "b", "!ok", "x", "nil", "1", "c"})
}

// header is a random simple statement before a condition, or none.
func (g *generator) header() string {
	return pick(g, []string{"", "", "", "x := 1; ", "x, ok := 1, true; ", "x++; ", "f(); ", "ok = x == 1; "})
}

// ifStmt is a random if statement with blocks down to depth.
func (g *generator) ifStmt(depth int) string {
	out := "if " + g.header() + g.condition() + " " + g.block(depth)
	switch g.random.IntN(3) {
	case 0:
		out += " else " + g.block(depth)
	case 1:
		out += " else " + g.ifStmt(depth)
	}
	return out
}

// switchStmt is a random expression switch with clauses down to
// depth.
func (g *generator) switchStmt(depth int) string {
	out := "switch " + g.header()
	if g.chance(2) {
		out += pick(g, []string{"x", "y", "1", "c", "s", "x + 1", "f", "any(x)", "m", "nil", "\"s\"", "1.5"}) + " "
	}
	out += "{\n"
	for range g.random.IntN(5) {
		if g.chance(5) {
			out += "\tdefault:\n"
		} else {
			out += "\tcase " + g.localList(3) + ":\n"
		}
		for range g.random.IntN(3) {
			out += "\t\t" + g.stmt(depth) + "\n"
		}
	}
	return out + "}"
}

// forStmt is a random for statement without range with a body down
// to depth.
func (g *generator) forStmt(depth int) string {
	switch g.random.IntN(4) {
	case 0:
		return "for " + g.block(depth)
	case 1:
		return "for " + g.condition() + " " + g.block(depth)
	}
	post := pick(g, []string{"", "i++", "i += 2", "x = 1", "f()", "i := 1", "i--"})
	return "for " + pick(g, []string{"", "i := 0", "i, j := 0, 1", "x = 1"}) + "; " + pick(g, []string{"", "i < 3", "ok", "1"}) + "; " + post + " " + g.block(depth)
}

// block is a random block of statements.
func (g *generator) block(depth int) string {
	out := "{\n"
	for range g.random.IntN(6) {
		out += "\t" + g.stmt(depth) + "\n"
	}
	return out + "}"
}

// funcLit is a random function literal whose body has blocks down to
// depth.
func (g *generator) funcLit(depth int) string {
	out := "func(" + pick(g, funcParams) + ")"
	if result := pick(g, funcResults); result != "" {
		out += " " + result
	}
	return out + " " + g.block(depth)
}
