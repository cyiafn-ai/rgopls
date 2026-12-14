package main

// defsCases is a text for the file e.go of the folder defs with type
// switches whose clauses gopls tells the types of: over an interface
// of this package with types that implement it by value and by
// pointer, a generic type and an alias of it, over interfaces of the
// library (one that is sealed, one with unexported types), over an
// alias of an interface, over interfaces that nothing implements,
// over error and any, which belong to no package, over a value that is
// no interface, with clauses that are concrete, eclipsed, interfaces,
// aliases of pointers, nil and default, also before other clauses.
const defsCases = "package def\n\n" +
	"import \"example.com/defs/lib\"\n\n" +
	"// Value gets.\n" +
	"type Value interface{ Get() int }\n\n" +
	"type one int\n\n" +
	"func (one) Get() int { return 1 }\n\n" +
	"type Two struct{}\n\n" +
	"func (*Two) Get() int { return 2 }\n\n" +
	"type Six struct{}\n\n" +
	"func (*Six) Get() int { return 6 }\n\n" +
	"type TwoPtr = *Two\n\n" +
	"type three []int\n\n" +
	"func (three) Get() int { return 3 }\n\n" +
	"type Four map[string]int\n\n" +
	"func (Four) Get() int { return 4 }\n\n" +
	"type five func()\n\n" +
	"func (five) Get() int { return 5 }\n\n" +
	"type G[T any] struct{ t T }\n\n" +
	"func (G[T]) Get() int { return 6 }\n\n" +
	"type OneAlias = one\n\n" +
	"type Getter = Value\n\n" +
	"type Nothing interface{ Never() }\n\n" +
	"type sealedHere interface{ inner() }\n\n" +
	"type Sized interface {\n\tGet() int\n\tSize() int\n}\n\n" +
	"func (three) Size() int { return 0 }\n\n" +
	"func cases(v Value, s lib.Shape, z lib.Sealed, g Getter, n Nothing, e error, a any, h sealedHere, t Two) {\n" +
	"\tswitch x := v.(type) {\n" +
	"\tcase one: // a\n" +
	"\t\t_ = x\n" +
	"\tcase *Two, three: // b\n" +
	"\tcase Sized: // c\n" +
	"\tcase nil: // d\n" +
	"\tcase Four: // e\n" +
	"\tcase one: // f\n" +
	"\tcase interface{ Get() int }: // g\n" +
	"\tdefault: // h\n" +
	"\t}\n" +
	"\tswitch v.(type) {\n" +
	"\tdefault: // i\n" +
	"\t}\n" +
	"\tswitch s.(type) {\n" +
	"\tcase lib.Square: // j\n" +
	"\tcase *lib.Circle: // k\n" +
	"\tcase lib.Shape: // l\n" +
	"\tdefault: // m\n" +
	"\t}\n" +
	"\tswitch z.(type) {\n" +
	"\tcase lib.A: // n\n" +
	"\tdefault: // o\n" +
	"\t}\n" +
	"\tswitch g.(type) {\n" +
	"\tcase Value: // p\n" +
	"\tdefault: // q\n" +
	"\t}\n" +
	"\tswitch n.(type) {\n" +
	"\tcase nil: // r\n" +
	"\tdefault: // s\n" +
	"\t}\n" +
	"\tswitch e.(type) {\n" +
	"\tdefault: // t\n" +
	"\t}\n" +
	"\tswitch a.(type) {\n" +
	"\tdefault: // u\n" +
	"\t}\n" +
	"\tswitch h.(type) {\n" +
	"\tdefault: // v\n" +
	"\t}\n" +
	"\tswitch v.(type) {\n" +
	"\tcase TwoPtr: // x\n" +
	"\tdefault: // y\n" +
	"\tcase one: // z\n" +
	"\t}\n" +
	"\tswitch t.(type) {\n" +
	"\tdefault: // A\n" +
	"\t}\n" +
	"\tswitch y := 1; s := s.(type) {\n" +
	"\tcase lib.Shape: // w\n" +
	"\t\t_, _ = y, s\n" +
	"\t}\n" +
	"}\n"

// libCases is the file l.go of the library with an interface that
// types implement by value, by pointer, unexported and through an
// alias, and a sealed one.
const libCases = defsLib + "\n// Shape is drawn.\ntype Shape interface{ Area() float64 }\n\n" +
	"type Square struct{ S float64 }\n\nfunc (s Square) Area() float64 { return s.S * s.S }\n\n" +
	"type Circle struct{ R float64 }\n\nfunc (c *Circle) Area() float64 { return c.R }\n\n" +
	"type hidden struct{}\n\nfunc (hidden) Area() float64 { return 0 }\n\n" +
	"type Round = Circle\n\ntype Solid interface {\n\tArea() float64\n\tVolume() float64\n}\n\n" +
	"// Sealed has an unexported method.\ntype Sealed interface{ seal() }\n\n" +
	"type A struct{}\n\nfunc (A) seal() {}\n\ntype B struct{}\n\nfunc (*B) seal() {}\n\ntype c struct{}\n\nfunc (c) seal() {}\n"

// caseAsks are the places of defsCases at clauses of type switches:
// the keyword, its middle, the colon, and one byte past the colon.
var caseAsks = func() []hoverAsk {
	var asks []hoverAsk
	for _, mark := range "abcdefghijklmnopqrstuvwxyzA" {
		needle := ": // " + string(mark) + "\n"
		asks = append(asks, hoverAsk{needle, 0}, hoverAsk{needle, 1})
	}
	return append(asks, hoverAsk{"case one: // a", 0}, hoverAsk{"case one: // a", 2},
		hoverAsk{"default: // h", 3}, hoverAsk{"case lib.Square", 0}, hoverAsk{"\tdefault: // v", 0})
}()

// hoveredCaseSeeds are sessions in which an editor asks for the hover
// of clauses of type switches, in the formats and details that show
// their parts.
func hoveredCaseSeeds() [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const e = "defs/e.go"
	with := func(formats, options string) []step {
		steps := []step{opened(1, "defs/lib/l.go", "go", 1, libCases), opened(2, e, "go", 1, defsCases)}
		for i, ask := range caseAsks {
			steps = append(steps, hoverAt(3+i, e, placeOf(defsCases, ask.needle, ask.off)))
		}
		return hoverWith(formats, never+options, append(steps, stop)...)
	}
	return [][]step{
		with("", ""),
		with("", `,"hoverKind":"SingleLine"`),
		with("", `,"hoverKind":"Structured"`),
		with(`["plaintext"]`, `,"hoverKind":"FullDocumentation"`),
	}
}
