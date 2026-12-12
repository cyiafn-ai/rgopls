package main

import "strings"

var (
	// importPaths are what a random file imports: the paths of the
	// packages that a random record may bring, paths that no package
	// has, and what is no path.
	importPaths = []string{`"q"`, `"q"`, `"q"`, `"q"`, `"q"`, `"q"`, `"q"`, `"q"`, `"r"`, `"r"`, `"r"`, `"r"`, `"x/q"`, `"x/q"`,
		`"x/q"`, `"dep"`, `"dep"`, `"dep"`, `"missing"`, `"q/v2"`, "`q`", `"\x71"`, `""`, `"a b"`, `"q\\r"`, `"./q"`, `"p"`,
		`"é"`, `"a\x00"`, `"q/"`, `"q!"`, "\"\xff\"", `"unsafe"`, `"unsafe"`, `"unsafe"`, `"simd"`, `"C"`, `q`, `1`, `'q'`}
	// importNames are the names a random import gives its package:
	// mostly none.
	importNames = []string{"", "", "", "", "", "", "", "", "", "", "", "", ".", ".", "_", "q", "r", "other", "other", "other",
		"a", "T", "init", "x", "main", "int", "dep"}
	// qualifiers are what stands before the dot of a random qualified
	// name: the names of the packages and names that are none.
	qualifiers = []string{"q", "q", "q", "q", "q", "r", "r", "other", "dep", "x", "a", "T", "v2", "missing", "unsafe", "simd"}
	// packageTypes are the types a random qualified name asks a package
	// for: what the packages of a record export, keep to themselves or
	// do not have.
	packageTypes = []string{"T", "T", "T", "U", "U", "N", "I", "J", "E", "Fn", "Pub", "t", "V", "A", "B", "Missing", "C", "Pointer"}
	// packageValues are the values a random qualified name asks a
	// package for, and what is selected of them.
	packageValues = []string{"C", "C", "c", "S", "F64", "Big", "K", "V", "V", "v", "W", "X", "Err", "Anon", "Hidden", "F", "G",
		"f", "R", "T", "x", "Missing", "M", "W.A", "W.b", "W.U", "X.U.G", "W.f", "V.X", "V.y", "K.M()", "K.m()", "F(1)", "G()",
		"T{}", "T{A: 1}", "T{b: \"a\"}", "U{1, 2}", "U{G: 1}", "Pub{1, \"a\"}", "Pub{1}", "N(1)", "W.P", "X.P()", "W.v",
		"T.v", "I.M", "I.m", "(*T).P", "Anon.A", "Hidden.a", "W.Um()", "t(1)", "E{}", "Fn(nil)", "P", "Sizeof(1)"}
	// unsafeNames are the functions of package unsafe as a random
	// call names them, the pointer type, and names that the package
	// does not have or that need a dot import.
	unsafeNames = []string{"unsafe.Sizeof", "unsafe.Sizeof", "unsafe.Sizeof", "unsafe.Alignof", "unsafe.Alignof",
		"unsafe.Offsetof", "unsafe.Offsetof", "unsafe.Offsetof", "unsafe.Add", "unsafe.Add", "unsafe.Slice", "unsafe.Slice",
		"unsafe.SliceData", "unsafe.String", "unsafe.StringData", "unsafe.Pointer", "unsafe.Pointer", "(unsafe.Sizeof)",
		"other.Sizeof", "other.Offsetof", "other.Add", "Sizeof", "Offsetof", "Slice", "Pointer", "unsafe.Missing",
		"unsafe.sizeof", "q.Sizeof", "uintptr"}
	// unsafeArgs are arguments that a call of a function of unsafe
	// may get, besides the ones of any call: pointers, fields, and
	// values of types that are declared still.
	unsafeArgs = []string{"up", "up", "&a", "&x", "a.x", "x.f", "t.n", "T{}.n", "T{}", "new(byte)", "unsafe.Pointer(&a)",
		"unsafe.Pointer(up)", "uintptr(1)", "uintptr(up)", "q.W", "q.W.A", "q.W.U.G", "q.X.U", "q.W.G", "q.X.f", "q.V",
		"q.Anon.A", "q.P", "simd.V{}", "simd.V{}.a", "Emb{}.A", "Emb{}.U.G", "EmbP{}.A", "(a.x)", "(a).x", "US{}", "us.f",
		"us.g.f", "a.x.y", "q.T.A", "q.W.P", "nil", "\"s\"", "[]byte{}", "(*byte)(nil)", "(*int)(up)", "f()", "f().x"}
	// unsafeUses are uses of package unsafe that make sense of what
	// a package and the packages of a record may declare.
	unsafeUses = []string{"unsafe.Sizeof(a)", "unsafe.Sizeof(q.W)", "unsafe.Sizeof(q.V)", "unsafe.Alignof(q.W.A)",
		"unsafe.Offsetof(q.W.b)", "unsafe.Offsetof(q.W.G)", "unsafe.Offsetof(q.X.A)", "unsafe.Pointer(&a)",
		"unsafe.Pointer(q.X)", "uintptr(unsafe.Pointer(&q.V))", "(*q.T)(unsafe.Pointer(&q.W))", "unsafe.Add(up, 1)",
		"unsafe.Add(unsafe.Pointer(&a), q.C)", "unsafe.Slice(&a, 2)", "unsafe.Slice(q.X, q.C)", "unsafe.SliceData([]int{})",
		"unsafe.String(nil, 1)", "unsafe.StringData(q.S)", "unsafe.Sizeof(US{})", "unsafe.Offsetof(us.g)", "up",
		"unsafe.Sizeof(simd.V{})", "unsafe.Sizeof(q.T{}) + unsafe.Alignof(q.Anon)", "len(unsafe.Slice(&a, 1))",
		"unsafe.Sizeof", "unsafe", "q.F(unsafe.Pointer(nil))", "unsafe.Sizeof(up)", "up == nil", "unsafe.Pointer(nil)"}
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
		"var up unsafe.Pointer",
		"var up = unsafe.Pointer(&q.V)",
		"type US [unsafe.Sizeof(US{})]int",
		"type US struct {\n\tf int\n\tg [unsafe.Offsetof(us.g)]int\n}",
		"var us US",
		"var us struct {\n\tf int8\n\tg US\n}",
		"type EU struct{ unsafe.Pointer }",
		"type NU unsafe.Pointer\n\nfunc (NU) m() {}",
		"const _ = unsafe.Sizeof(q.T{}) + unsafe.Alignof(q.Anon) + unsafe.Offsetof(q.W.U)",
		"const _ = unsafe.Sizeof(q.V) + unsafe.Sizeof(q.W) + unsafe.Sizeof(q.X)",
		"const _ = unsafe.Sizeof(simd.V{}) + unsafe.Sizeof(simd.W{})",
		"var _ = unsafe.Offsetof(Emb{}.A) + unsafe.Offsetof(EmbP{}.A) + unsafe.Offsetof(Emb{}.G)",
		"var _ [unsafe.Sizeof(q.K)]int = [8]int{}",
		"var _ = (*q.T)(unsafe.Pointer(q.X))",
		"var _ = uintptr(up) + uintptr(unsafe.Pointer(&q.W.A))",
		"func _() {\n\t_ = unsafe.Slice(&q.V, 2)\n\t_ = unsafe.String(nil, q.C)\n\t_ = unsafe.Add(up, q.V)\n\tunsafe.Sizeof(q.W)\n}",
		"func _() {\n\tvar unsafe q.T\n\t_ = unsafe.A + unsafe.Sizeof(1)\n}",
		"var unsafe = 1",
		"func Sizeof(int) int { return 0 }",
		"type Pointer *int",
	}
	// depOther is a second package named q, for the names of types in
	// errors to need their paths.
	depOther = "package q\n\ntype T struct{ X int }\n\ntype N int\n\nvar V T\n\nconst C = 2\n\nfunc F() T { return V }\n"
	// depSized is a package q whose types have sizes that wait for
	// themselves, which it has asked for already, and pointers of
	// package unsafe.
	depSized = `package q

import "unsafe"

type U [2]U

type T struct {
	A T
	G unsafe.Pointer
}

type N [unsafe.Sizeof(N{})]int

type Pub struct {
	A int
	B string
}

type E = Pub

type NP unsafe.Pointer

var V T
var W struct {
	A int8
	b string
	U Pub
	G U
}
var X *Pub
var Anon struct{ A, B Pub }
var P unsafe.Pointer

const C = unsafe.Sizeof(V)
const K = unsafe.Sizeof(Anon)
const S = "s"

func F(unsafe.Pointer) uintptr { return 0 }
`
	// depSimd is a package of path simd with the type that the
	// compiler sizes.
	depSimd = "package simd\n\ntype _simd struct{}\n\ntype V struct {\n\t_simd\n\ta int\n}\n\ntype W struct{ v [2]V }\n"
)

// imported is a random use of a package: a qualified name, a name
// that a dot import may bring, or the name of a package alone.
func (g *generator) imported() string {
	if g.chance(6) {
		return pick(g, unsafeUses)
	}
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
	if g.chance(8) {
		return "unsafe.Pointer"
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
	if g.chance(3) {
		out += "import " + pick(g, []string{"", "", "", "", "", "", "other ", ". ", "_ ", "q "}) + "\"unsafe\"\n"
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
	for _, decl := range genericDecls {
		if g.generics && g.chance(4) || g.chance(30) {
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
		if g.chance(6) {
			text = pick(g, depHeaders) + text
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
		case 3, 4:
			text = depSized
		case 5, 6:
			text = depGeneric
			if g.chance(2) {
				text = depHeaders[0] + text
			}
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
			name = pick(g, []string{"q", "_", "main", "p", "init", "r", "unsafe"})
		}
		dep := []string{":dep", source(g.file(name))}
		if g.chance(5) {
			dep = append(dep, source(g.file(name)))
		}
		all = append(all, dep)
	}
	if g.chance(10) {
		all = append(all, []string{":simd", written(depSimd)})
	}
	g.random.Shuffle(len(all), func(i, j int) { all[i], all[j] = all[j], all[i] })
	var out []string
	for _, dep := range all {
		out = append(out, dep...)
	}
	return out
}
