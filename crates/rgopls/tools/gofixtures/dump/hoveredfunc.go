package main

// defsFuncs is a text for the file e.go of the folder defs with the
// names gopls shows as functions, constants and labels: functions with
// and without doc comments, methods with named, blank and unnamed
// receivers on values and pointers (the checker does not check a
// method of a generic type yet), interface methods, methods promoted through embedded fields,
// methods and functions of the library, a generic function at its
// declaration, constants whose declaration differs from their value
// (iota, expressions, conversions, long strings, typed and untyped,
// big numbers, over lines), a method of an interface literal, and
// labels.
const defsFuncs = "package def\n\n" +
	"import \"example.com/defs/lib\"\n\n" +
	"// Fn does things.\n" +
	"//\n" +
	"// It has a second paragraph.\n" +
	"func Fn(a, b int, rest ...string) (n int, err error) { return }\n\n" +
	"func bare() {}\n\n" +
	"type Recv struct{ lib.Named }\n\n" +
	"// Value has a value receiver.\n" +
	"func (r Recv) Value() int { return 0 }\n\n" +
	"func (*Recv) Ptr(x func(int) bool) {}\n\n" +
	"func (_ Recv) blank() {}\n\n" +
	"type hidden struct{ Recv }\n\n" +
	"func (h hidden) Exp() {}\n\n" +
	"type PT *Recv\n\n" +
	"// Iface has methods.\n" +
	"type Iface interface {\n" +
	"\t// Do does.\n" +
	"\tDo(int) string\n" +
	"\tdone() // done\n" +
	"}\n\n" +
	"// Map is generic.\n" +
	"func Map[K comparable, V any](m map[K]V, f func(K) V) []V { return nil }\n\n" +
	"const (\n" +
	"\t// A is first.\n" +
	"\tA = iota * 10\n" +
	"\tB\n" +
	"\tC int64 = 1 << 40\n" +
	"\tD       = \"text\"\n" +
	"\tLate    = 'x' + 1 // Late is late\n" +
	"\tF       = 1.5e3\n" +
	"\tH       = A + B\n" +
	"\tLong    = \"0123456789012345678901234567890123456789012345678901234567890123456789\"\n" +
	"\tHuge    = 1 << 100\n" +
	"\tYes, Half = true, 3 / 2.0\n" +
	"\tneg     = -0x10\n" +
	"\tMulti   = 1 +\n" +
	"\t\t2 // over lines\n" +
	")\n\n" +
	"const typed uint8 = 255\n\n" +
	"var anon interface{ Anon() }\n\n" +
	"func use(r Recv, p *Recv, h hidden, i Iface) {\n" +
	"\t_, _ = Fn(1, 2), r.Value()\n" +
	"\tp.Ptr(nil)\n" +
	"\tr.blank()\n" +
	"\t_ = r.Hello() + h.Hello()\n" +
	"\th.Exp()\n" +
	"\t_ = i.Do(1)\n" +
	"\ti.done()\n" +
	"\t_ = lib.New(\"x\")\n" +
	"\t_ = A + B + C + Late + F + H + typed + neg\n" +
	"\t_, _, _, _, _ = D, Long, Huge > 0, Yes, Half\n" +
	"\tbare()\n" +
	"\tanon.Anon()\n" +
	"\t_ = Multi\n" +
	"outer:\n" +
	"\tfor {\n" +
	"\t\tbreak outer\n" +
	"\t}\n" +
	"\tf := Recv.Value\n" +
	"\t_ = f\n" +
	"}\n"

// funcAsks are the places of defsFuncs that gopls shows a function, a
// constant or a label at.
var funcAsks = []hoverAsk{
	{"func Fn", 5}, {"func bare", 5}, {") Value", 2}, {") Ptr", 2}, {") blank", 2}, {") Exp", 2},
	{"\tDo(int)", 1}, {"\tdone()", 1}, {"func Map", 5}, {"\tA = iota", 1}, {"\tB\n", 1}, {"\tC int64", 1},
	{"\tD   ", 1}, {"\tLate", 1}, {"\tF   ", 1}, {"\tH   ", 1}, {"\tLong", 1}, {"\tHuge", 1}, {"\tYes, Half", 1},
	{"\tYes, Half", 6}, {"\tneg", 1}, {"const typed", 6}, {"Fn(1", 0}, {"r.Value()", 2}, {"p.Ptr", 2}, {"r.blank", 2},
	{"r.Hello", 2}, {"h.Hello", 2}, {"h.Exp", 2}, {"i.Do", 2}, {"i.done", 2}, {"lib.New", 4},
	{"A + B + C", 0}, {"+ B + C", 2}, {"+ C + Late", 2}, {"+ Late + F", 2}, {"+ F + H", 2}, {"+ H + typed", 2},
	{"typed + neg", 0}, {"+ neg", 2}, {"D, Long", 0}, {"Long, Huge", 0}, {"Huge > 0", 0}, {", Yes, Half", 2},
	{", Half\n", 2}, {"bare()", 0}, {"outer:", 0}, {"break outer", 6}, {"Recv.Value", 5}, {"anon.Anon", 5}, {"{ Anon", 2}, {"\tMulti", 1}, {"_ = Multi", 4},
}

// defsGenerics is a text for e.go with uses of generic functions,
// where gopls shows the signature of the instance and the generic one
// after it: inferred, explicit (where gopls cannot infer them, since
// its analyzer that says so publishes late), and of 60 and 61 bytes, over 60 putting the
// generic one on a line of its own.
const defsGenerics = "package def\n\n" +
	"func Id[T any](x T) T { return x }\n\n" +
	"func Long[A comparable, B any](first A, second B, third []A) map[A]B { return nil }\n\n" +
	"func S60[T any](aaaaaaaaaaaaaaaaaaa T, b T) (T, int) { return b, 0 }\n\n" +
	"func S61[T any](aaaaaaaaaaaaaaaaaaaa T, b T) (T, int) { return b, 0 }\n\n" +
	"func gen() {\n" +
	"\t_ = Id(1) + 2\n" +
	"\t_ = Id[int]\n" +
	"\t_ = Long(\"x\", 1.5, nil)\n" +
	"\t_ = Long[string, int]\n" +
	"\t_, _ = S60(\"\", \"\")\n" +
	"\t_, _ = S61(\"\", \"\")\n" +
	"}\n"

// genericAsks are the places of defsGenerics that gopls shows a
// function at.
var genericAsks = []hoverAsk{{"func Id", 5}, {"Id(1)", 0}, {"Id[int]", 0}, {"Long(\"x", 0}, {"Long[string", 0}, {"S60(", 0}, {"S61(", 0}}

// hoveredFuncSeeds are sessions in which an editor asks for the hover
// of functions, constants and labels, in the formats and details that
// show their parts.
func hoveredFuncSeeds() [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const e = "defs/e.go"
	with := func(formats, options string) []step {
		steps := []step{opened(1, e, "go", 1, defsFuncs)}
		for i, ask := range funcAsks {
			steps = append(steps, hoverAt(2+i, e, placeOf(defsFuncs, ask.needle, ask.off)))
		}
		return hoverWith(formats, never+options, append(steps, stop)...)
	}
	generics := []step{opened(1, e, "go", 1, defsGenerics)}
	for i, ask := range genericAsks {
		generics = append(generics, hoverAt(2+i, e, placeOf(defsGenerics, ask.needle, ask.off)))
	}
	return [][]step{
		hoverWith("", never+`,"hoverKind":"Structured"`, append(generics, stop)...),
		with("", ""),
		with("", `,"hoverKind":"SingleLine"`),
		with("", `,"hoverKind":"Structured"`),
		with(`["plaintext"]`, `,"hoverKind":"FullDocumentation"`),
	}
}
