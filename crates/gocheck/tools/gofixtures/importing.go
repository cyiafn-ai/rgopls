package main

import "strings"

var (
	// importPaths are what a random file imports: the paths of the
	// packages that a random record may bring, paths that no package
	// has, and what is no path.
	importPaths = []string{`"q"`, `"q"`, `"q"`, `"q"`, `"q"`, `"q"`, `"q"`, `"q"`, `"r"`, `"r"`, `"r"`, `"r"`, `"x/q"`, `"x/q"`,
		`"x/q"`, `"dep"`, `"dep"`, `"dep"`, `"missing"`, `"q/v2"`, "`q`", `"\x71"`, `""`, `"a b"`, `"q\\r"`, `"./q"`, `"p"`,
		`"é"`, `"a\x00"`, `"q/"`, `"q!"`, "\"\xff\"", `"unsafe"`, `"C"`, `q`, `1`, `'q'`}
	// importNames are the names a random import gives its package:
	// mostly none.
	importNames = []string{"", "", "", "", "", "", "", "", "", "", "", "", ".", ".", "_", "q", "r", "other", "other", "other",
		"a", "T", "init", "x", "main", "int", "dep"}
	// qualifiers are what stands before the dot of a random qualified
	// name: the names of the packages and names that are none.
	qualifiers = []string{"q", "q", "q", "q", "q", "r", "r", "other", "dep", "x", "a", "T", "v2", "missing"}
	// packageTypes are the types a random qualified name asks a package
	// for: what the packages of a record export, keep to themselves or
	// do not have.
	packageTypes = []string{"T", "T", "T", "U", "U", "N", "I", "J", "E", "Fn", "Pub", "t", "V", "A", "B", "Missing", "C"}
	// packageValues are the values a random qualified name asks a
	// package for, and what is selected of them.
	packageValues = []string{"C", "C", "c", "S", "F64", "Big", "K", "V", "V", "v", "W", "X", "Err", "Anon", "Hidden", "F", "G",
		"f", "R", "T", "x", "Missing", "M", "W.A", "W.b", "W.U", "X.U.G", "W.f", "V.X", "V.y", "K.M()", "K.m()", "F(1)", "G()",
		"T{}", "T{A: 1}", "T{b: \"a\"}", "U{1, 2}", "U{G: 1}", "Pub{1, \"a\"}", "Pub{1}", "N(1)", "W.P", "X.P()", "W.v",
		"T.v", "I.M", "I.m", "(*T).P", "Anon.A", "Hidden.a", "W.Um()", "t(1)", "E{}", "Fn(nil)"}
	// importingDecls are declarations that use the packages of a
	// record as a whole program does, for a random file to hold some
	// of.
	importingDecls = []string{
		"type Emb struct{ q.T }",
		"type EmbP struct {\n\t*q.T\n\tr.T\n}",
		"type Face interface {\n\tq.I\n\tn()\n}",
		"type impl int\n\nfunc (impl) M() int { return 0 }\nfunc (impl) m()     {}",
		"var _ q.I = impl(0)",
		"var _ q.J = impl(0)",
		"var _ q.I = q.N(0)",
		"var _ q.J = r.U(0)",
		"var _ = Emb{}.A + Emb{}.U.G",
		"var _ = Emb{}.b",
		"var _ = EmbP{}.T",
		"var _ = Emb{}.P",
		"func (q.T) local() {}",
		"func (t *q.N) local() {}",
		"var _ = q.T{1, \"a\", q.U{}}",
		"var _ = q.T{A: 1, b: \"a\"}",
		"var _ = q.T{a: 1}",
		"var _ = q.Pub{1, \"a\"}",
		"var _ = q.U{G: 1, f: 2}",
		"var _, _ = q.F(q.C)",
		"var _ = q.G(q.K, impl(0))",
		"var _ = any(q.W).(q.I)",
		"var _ = q.I(nil).(impl)",
		"var _ r.T = q.T{}",
		"var _ = q.V + r.R",
		"var _ = [q.C]int{q.C: 0}",
		"func _() {\n\tq := 1\n\t_ = q.C\n}",
		"func _() {\n\tvar q q.T\n\t_ = q\n}",
		"func _() {\n\t_ = q.W\n\ttype q int\n\tvar _ q\n}",
		"func _() {\n\tswitch x := any(nil).(type) {\n\tcase q.T, *q.T:\n\t\t_ = x\n\tcase q.I:\n\t\tx.M()\n\tcase impl:\n\t}\n}",
		"func _() {\n\tq.F(1)\n\tq.f()\n\tq.X.P()\n\t_ = q.W.v\n}",
		"func _() (q.T, r.T) { return q.W, r.V }",
		"func _() {\n\tq.V = 1\n\tq.C = 2\n\tq.W.A++\n\tq = nil\n}",
		"func _() {\n\tfor i, x := range q.Anon.A {\n\t\t_, _ = i, x\n\t}\n\tfor range q.C {\n\t}\n}",
		"const _ = q.C + len(q.S)",
		"const _ q.N = q.K << q.C",
		"var _ = other.T{} == q.T{}",
		"var _ map[q.T]other.T = 1",
		"var _ = other.V.X + dep.V",
		"var _ dep.T = q.W",
		"var _ = C + K",
		"var _ T = W",
		"var _ = F64 + V.X",
		"type q int",
		"var r = 1",
		"func C() {}",
		"const T = 1",
		"var W, other int",
		"var _ = q",
		"var _ q",
		"var _ = q.T.A",
		"var _ = (q).C",
		"var _ = q.q.C",
	}
	// depOther is a second package named q, for the names of types in
	// errors to need their paths.
	depOther = "package q\n\ntype T struct{ X int }\n\ntype N int\n\nvar V T\n\nconst C = 2\n\nfunc F() T { return V }\n"
)

// imported is a random use of a package: a qualified name, a name
// that a dot import may bring, or the name of a package alone.
func (g *generator) imported() string {
	switch g.random.IntN(12) {
	case 0:
		return pick(g, packageValues)
	case 1:
		return pick(g, qualifiers)
	case 2:
		return pick(g, qualifiers) + "." + pick(g, packageTypes)
	}
	return pick(g, qualifiers) + "." + pick(g, packageValues)
}

// importedType is a random type of a package.
func (g *generator) importedType() string {
	if g.chance(10) {
		return pick(g, qualifiers)
	}
	return pick(g, qualifiers) + "." + pick(g, packageTypes)
}

// importDecls are the import declarations of a random file.
func (g *generator) importDecls() string {
	spec := func() string {
		name := pick(g, importNames)
		if name != "" {
			name += " "
		}
		return name + pick(g, importPaths)
	}
	out := ""
	for range 1 + g.random.IntN(3) {
		if g.chance(4) {
			out += "import (\n"
			for range g.random.IntN(4) {
				out += "\t" + spec() + "\n"
			}
			out += ")\n"
			continue
		}
		out += "import " + spec() + "\n"
	}
	return out + "\n"
}

// importing are some of the declarations that use the packages of a
// record.
func (g *generator) importing() string {
	out := ""
	for _, decl := range importingDecls {
		if g.chance(6) {
			out += decl + "\n"
		}
	}
	return out
}

// source is the text of a file as a record holds it: one that an edit
// made start with a colon would be read as the path of a package.
func source(text string) string {
	if strings.HasPrefix(text, ":") {
		return " " + text
	}
	return text
}

// dependencies are the packages that a random package may import,
// behind its own files: each a path after a colon and the files of
// the package. A package can import the ones after it, so their order
// is random too. They are packages written here, now and then with a
// token changed, and one of random files.
func (g *generator) dependencies() []string {
	written := func(text string) string {
		if g.chance(8) {
			text = g.edit(text)
		}
		return source(text)
	}
	var all [][]string
	if !g.chance(8) {
		text := depQ
		switch g.random.IntN(12) {
		case 0:
			text = depBroken
		case 1, 2:
			text = depChain
		}
		all = append(all, []string{":q", written(text)})
	}
	if g.chance(2) {
		all = append(all, []string{":r", written(depR)})
	}
	if g.chance(3) {
		text := depOther
		if g.chance(3) {
			text = depQ
		}
		all = append(all, []string{":x/q", written(text)})
	}
	if g.chance(3) {
		name := "dep"
		if g.chance(6) {
			name = pick(g, []string{"q", "_", "main", "p", "init", "r"})
		}
		dep := []string{":dep", source(g.file(name))}
		if g.chance(5) {
			dep = append(dep, source(g.file(name)))
		}
		all = append(all, dep)
	}
	g.random.Shuffle(len(all), func(i, j int) { all[i], all[j] = all[j], all[i] })
	var out []string
	for _, dep := range all {
		out = append(out, dep...)
	}
	return out
}
