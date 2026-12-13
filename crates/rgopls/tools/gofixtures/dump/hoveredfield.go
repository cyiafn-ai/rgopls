package main

import "strings"

// defsFields is a text for the file e.go of the folder defs with
// fields of every kind gopls shows: with doc comments and comments at
// the end, tags of both kinds, embedded by name, by pointer and from
// a library, in an anonymous struct, in a generic struct before and
// after a field whose type has a type parameter, in a local type, of
// sizes below ten, above it and between size classes, and selected
// through embedded fields from this package and from the library.
const defsFields = "package def\n\n" +
	"import \"example.com/defs/lib\"\n\n" +
	"// Rec has fields.\n" +
	"type Rec struct {\n" +
	"\t// Small has a doc.\n" +
	"\tSmall byte `json:\"small\"`\n" +
	"\tBig   [33]int64 \"raw tag\" // big one\n" +
	"\thid   string\n" +
	"\t*E\n" +
	"\tlib.Named\n" +
	"\tInner struct {\n" +
	"\t\tDeep int16 // deep\n" +
	"\t}\n" +
	"\tWide [1025]byte\n" +
	"}\n\n" +
	"type secret struct {\n" +
	"\tOpen int\n" +
	"\tRec\n" +
	"}\n\n" +
	"// Gen is generic.\n" +
	"type Gen[P any] struct {\n" +
	"\tBefore int32\n" +
	"\tMany   []P\n" +
	"\tB      Box[P]\n" +
	"\tMid    P\n" +
	"\tAfter  int64\n" +
	"}\n\n" +
	"type Box[Q any] struct{}\n\n" +
	"type Ten struct {\n" +
	"\tA [10]byte\n" +
	"\tB byte\n" +
	"}\n\n" +
	"type Node struct {\n" +
	"\tNext *Node\n" +
	"\tVal  int\n" +
	"}\n\n" +
	"var _ = Gen[int]{}.After\n\n" +
	"func use(r Rec, s *secret, g Gen[string]) {\n" +
	"\t_ = r.Small + byte(r.X)\n" +
	"\t_ = r.Name + s.Name + s.hid\n" +
	"\t_ = r.Inner.Deep\n" +
	"\t_, _ = s.Open, s.Big\n" +
	"\t_ = g.Mid\n" +
	"\ttype local struct{ L, K uint16 }\n" +
	"\t_ = local{}.K\n" +
	"}\n"

// fieldAsks are the places of defsFields that gopls shows a field at.
var fieldAsks = []hoverAsk{
	{"Small byte", 0}, {"Big   [33]", 0}, {"hid   string", 0}, {"*E\n", 1}, {"lib.Named\n", 4}, {"Inner struct", 0},
	{"Deep int16", 0}, {"Wide [1025]", 0}, {"Open int", 0}, {"\tRec\n}", 1}, {"Before int32", 0}, {"Many   []P", 0}, {"B      Box", 0}, {"Mid    P", 0}, {"B byte", 0}, {"Next *Node", 0}, {"Val  int", 0},
	{"After  int64", 0}, {"}.After", 2}, {"r.Small", 2}, {"r.X)", 2}, {"r.Name", 2}, {"s.Name", 2}, {"s.hid", 2},
	{"r.Inner.Deep", 2}, {"r.Inner.Deep", 8}, {"s.Open", 2}, {"s.Big", 2}, {"g.Mid", 2}, {"L, K", 0}, {"L, K", 3},
	{"{}.K", 3}, {"s.Name", 0}, {"r.Small", 0},
}

// fieldElsewhere is a text for e.go whose use of the field Name of the
// library is at the offset that the field has in its own file: the
// size and offset show only where the declaration is in the hovered
// file.
func fieldElsewhere() string {
	head := "package def\n\nimport \"example.com/defs/lib\"\n\nvar _ = lib.Named{}."
	at := strings.Index(defsLib, "Name string")
	pad := "/*" + strings.Repeat("x", at-len(head)-5) + "*/"
	return strings.Replace(head, "var _", pad+"\nvar _", 1) + "Name\n"
}

// hoveredFieldSeeds are sessions in which an editor asks for the hover
// of fields, in the formats and details that show their parts.
func hoveredFieldSeeds() [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const e = "defs/e.go"
	with := func(formats, options string) []step {
		steps := []step{opened(1, e, "go", 1, defsFields)}
		for i, ask := range fieldAsks {
			steps = append(steps, hoverAt(2+i, e, placeOf(defsFields, ask.needle, ask.off)))
		}
		return hoverWith(formats, never+options, append(steps, stop)...)
	}
	// A module whose path has no dot, which gopls tells apart from the
	// standard library by its list of the packages there.
	dotless := hoverWith("", never, opened(1, e, "go", 1, defsFields), hoverAt(2, e, placeOf(defsFields, "Small byte", 0)), stop)
	root := strings.NewReplacer(`"ImportPath":"example.com/defs",`, `"ImportPath":"defs",`, `"Module":{"Path":"example.com/defs",`, `"Module":{"Path":"defs",`).Replace(defsRoot)
	dotless[0] = tool(typedLists(root + defsLibPkg + defsOthers))
	elsewhere := fieldElsewhere()
	return [][]step{
		dotless,
		hoverWith("", never, opened(1, e, "go", 1, elsewhere), hoverAt(2, e, placeOf(elsewhere, "}.Name", 2)), stop),
		with("", ""),
		with("", `,"hoverKind":"SingleLine"`),
		with("", `,"hoverKind":"Structured"`),
		with(`["plaintext"]`, `,"hoverKind":"NoDocumentation"`),
	}
}
