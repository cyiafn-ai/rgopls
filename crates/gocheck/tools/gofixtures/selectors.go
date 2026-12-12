package main

var (
	// selected are the names after the dot of a selector: the names
	// of the fields and methods of the random types, some in other
	// letters, and names that nothing has.
	selected = []string{"x", "y", "z", "x", "y", "a", "b", "T", "U", "X", "m", "n", "o", "m", "x", "String", "Error", "M", "Y",
		"_", "int", "error", "Z", "t", "string", "V", "A"}
	// selectedUses are operands that select of the variables and
	// types of a package, and of what has nothing to select.
	selectedUses = []string{"a.x", "b.y", "c.m", "d.x.y", "a.T", "b.U.x", "T.m", "U.x", "(*T).m", "V.n", "A.x", "B.m", "a.m == nil",
		"a.x == b.x", "&a.x", "&b.y.z", "*a.x", "a.x + 1", "T(a).x", "U(b).m", "(*T)(nil).x", "(*U)(nil).m", "a.Error", "error.Error",
		"any.x", "nil.x", "len.x", "1 .x", "x.y", "a.b.c.d", "a._", "_.a", "T.T", "a.a", "struct{ x int }(a).x", "interface{ m() }.m",
		"interface{ m() }(nil).m", "struct{ T }.x", "(*struct{ T }).m", "(&a).x", "(*a).x", "(**a).y", "a.X", "b.M", "T.X", "U.M",
		"a.x.x", "T.m == nil", "T.m == U.m", "a.m == b.m", "<-a.x", "-a.y", "a.x << 1", "1 << a.x", "a.x()", "T.m(a)", "b.m()",
		"T.x(1)", "iota.x", "true.x", "\"s\".x", "int.x", "(*int).x", "a.error", "a.String", "a.string"}
)

// selector is an expression with a selected name behind it, now and
// then two.
func (g *generator) selector(x string) string {
	x += "." + pick(g, selected)
	if g.chance(4) {
		x += "." + pick(g, selected)
	}
	return x
}

var (
	// members are the names of the fields and methods of a selecting
	// file. They are few, so that a selector finds one often, and at
	// two places of a struct now and then.
	members = []string{"x", "y", "m", "n", "x", "y", "X"}
	// memberTypes are the types of the fields of a selecting file.
	memberTypes = []string{"int", "string", "T", "U", "V", "*T", "*U", "*V", "func()", "[2]int", "chan int", "interface{ m() }",
		"struct{ x, y int }", "*struct{ m string }", "error", "any", "[]T", "map[string]U", "func(T) U", "**T"}
	// embeds are the fields without a name of a selecting file.
	embeds = []string{"T", "U", "V", "*T", "*U", "*V", "T", "U", "error", "any", "int", "*int"}
	// selectingVars are the types of the variables of a selecting
	// file.
	selectingVars = []string{"T", "U", "V", "*T", "*U", "*V", "T", "U", "**T", "struct{ T }", "struct{ *U; x int }", "interface{ V }",
		"[]T", "error", "struct{ x, y int }", "*struct{ T; U }", "interface{ m(); n() int }", "func() T", "map[int]U", "chan V"}
	// selectingFroms are what a selector of a selecting file selects
	// of: its variables, its types, and both changed a little.
	selectingFroms = []string{"a", "b", "c", "d", "a", "b", "c", "T", "U", "V", "(*T)", "(*U)", "(&a)", "(*b)", "(**c)", "T(a)", "U(b)",
		"(*V)(nil)", "(*T)(&a)", "V(c)", "(a)", "(T)", "e", "(*d)", "(&b)", "x", "struct{ T }", "interface{ U }", "(*a)", "d"}
)

// selectingType is a struct or an interface type of a selecting file:
// a struct of fields with and without names, or an interface of
// methods and embedded types.
func (g *generator) selectingType() string {
	var list []string
	if g.chance(3) {
		for range g.random.IntN(4) {
			if g.chance(3) {
				list = append(list, pick(g, []string{"T", "U", "V", "error", "any", "int"}))
				continue
			}
			list = append(list, pick(g, members)+pick(g, []string{"()", "()", "(int)", "() int", "(x T) U", "(...int)", "(a, b string) (c, d int)"}))
		}
		return "interface{ " + join(list) + " }"
	}
	for range 1 + g.random.IntN(4) {
		if g.chance(3) {
			list = append(list, pick(g, embeds))
			continue
		}
		list = append(list, pick(g, members)+" "+pick(g, memberTypes))
	}
	return "struct{ " + join(list) + " }"
}

// join writes the lines of a struct or an interface type.
func join(list []string) string {
	out := ""
	for at, line := range list {
		if at > 0 {
			out += "; "
		}
		out += line
	}
	return out
}

// selecting is an expression of a selecting file: a selector, and
// what an expression does with one.
func (g *generator) selecting() string {
	x := pick(g, selectingFroms) + "." + pick(g, members)
	for g.chance(3) {
		x += "." + pick(g, []string{"x", "y", "m", "n", "T", "U", "V", "Error", "int", "z"})
	}
	switch g.random.IntN(16) {
	case 0:
		return "&" + x
	case 1:
		return x + " == nil"
	case 2:
		return x + " " + pick(g, []string{"==", "!=", "+", "<"}) + " " + g.selecting()
	case 3:
		return pick(g, []string{"T", "U", "V", "int", "string", "(*T)", "any"}) + "(" + x + ")"
	case 4:
		return pick(g, []string{"*", "<-", "-", "!"}) + x
	case 5:
		return x + pick(g, []string{"()", "(1)", "(a)", " + 1", " << 1", " + \"s\""})
	case 6:
		return "(" + x + ")"
	}
	return x
}

// selectingDecls are the declarations of a selecting file: the types
// T, U and V, struct and interface types whose fields and methods
// have few names, variables of them, and variables, constants and
// types that select.
func (g *generator) selectingDecls() []string {
	var out []string
	for _, name := range []string{"T", "U", "V"} {
		if g.chance(8) {
			continue
		}
		if g.chance(5) {
			name += " ="
		}
		name = g.declaring(name)
		out = append(out, "type "+name+" "+g.selectingType())
		g.tnames = nil
	}
	for _, name := range []string{"a", "b", "c", "d"}[:2+g.random.IntN(3)] {
		out = append(out, "var "+name+" "+pick(g, selectingVars))
	}
	for range 2 + g.random.IntN(6) {
		name := pick(g, []string{"f", "g", "h", "f, g", "_", "i", "j", "e"})
		switch g.random.IntN(16) {
		case 0:
			out = append(out, "const "+name+" = "+g.selecting())
		case 1:
			out = append(out, "var "+name+" "+pick(g, selectingVars)+" = "+g.selecting())
		case 2:
			out = append(out, "var "+name+" ["+g.selecting()+"]"+g.selecting())
		case 3:
			out = append(out, "type "+pick(g, []string{"A", "B", "T"})+" struct{ "+pick(g, members)+" ["+g.selecting()+"]int; "+pick(g, embeds)+" }")
		default:
			if g.asserts && g.chance(3) {
				out = append(out, "var "+name+" = "+g.asserted(pick(g, []string{"a", "b", "c", "d", "e"})))
				continue
			}
			out = append(out, "var "+name+" = "+g.selecting())
		}
	}
	g.random.Shuffle(len(out), func(i, j int) { out[i], out[j] = out[j], out[i] })
	return out
}
