package main

// defsTypes is a text for the file e.go of the folder defs with the
// names gopls shows as types: structs with comments, tags and
// unexported fields, a struct that wastes space, embedded fields that
// promote fields (through a pointer, through an unexported type, a
// cycle), methods on values and pointers, exported and not, interfaces
// with methods of their own and embedded ones, aliases of defined
// types in this file, in another file and in another package, and of
// a basic type, generic types, a type parameter, a defined pointer
// type, an alias of a pointer, sizes with and without a size class and
// waste, a field of a struct type that wastes space, and a local type.
const defsTypes = "package def\n\n" +
	"import \"example.com/defs/lib\"\n\n" +
	"// Point is a point.\n" +
	"type Point struct {\n" +
	"\tX, Y int // coordinates\n" +
	"\t// Label names it.\n" +
	"\tLabel  string `json:\"label\"`\n" +
	"\thidden bool\n" +
	"}\n\n" +
	"// Area has a value receiver.\n" +
	"func (p Point) Area() int { return p.X * p.Y }\n\n" +
	"func (p *Point) Move(dx int) { p.X += dx }\n\n" +
	"func (p Point) private() {}\n\n" +
	"type Wasteful struct {\n" +
	"\ta bool\n" +
	"\tb int64\n" +
	"\tc bool\n" +
	"\td int64\n" +
	"\te bool\n" +
	"}\n\n" +
	"// Outer embeds.\n" +
	"type Outer struct {\n" +
	"\tPoint\n" +
	"\t*lib.Named\n" +
	"\tlib.Inner\n" +
	"\tinner\n" +
	"\tOwn int\n" +
	"}\n\n" +
	"type inner struct {\n" +
	"\tDeep  float64\n" +
	"\tshade int\n" +
	"}\n\n" +
	"func (inner) Paint() {}\n\n" +
	"// Shape is an interface.\n" +
	"type Shape interface {\n" +
	"\tArea() int\n" +
	"\t// Perimeter is around.\n" +
	"\tPerimeter() int\n" +
	"\tstringer\n" +
	"}\n\n" +
	"type stringer interface {\n" +
	"\tString() string\n" +
	"\treset()\n" +
	"}\n\n" +
	"type Small interface{ Name() string }\n\n" +
	"type PointAlias = Point\n\n" +
	"type PointPtr = *Point\n\n" +
	"type Some struct {\n" +
	"\ta int32\n" +
	"\tb int64\n" +
	"\tc int32\n" +
	"}\n\n" +
	"type LibAlias = lib.Named\n\n" +
	"type IntAlias = int\n\n" +
	"type Num2 = Num\n\n" +
	"type Celsius float64\n\n" +
	"func (c Celsius) String() string { return \"\" }\n\n" +
	"type List[V any] struct {\n" +
	"\thead *List[V]\n" +
	"\tval  V\n" +
	"}\n\n" +
	"func (l *List[V]) Push(v V) {}\n\n" +
	"type Fn func(int) (string, error)\n\n" +
	"type Chans struct {\n" +
	"\tin  <-chan int\n" +
	"\tout chan<- []string\n" +
	"}\n\n" +
	"type Cycle struct {\n" +
	"\t*Cycle\n" +
	"\tNext int\n" +
	"}\n\n" +
	"type Empty struct{}\n\n" +
	"type Nums [4]int64\n\n" +
	"type Big struct{ data [100]byte }\n\n" +
	"type Huge [70000]byte\n\n" +
	"type ptrToPoint *Point\n\n" +
	"type Mixed struct {\n" +
	"\tn int\n" +
	"\tOuter\n" +
	"\tW Wasteful\n" +
	"}\n\n" +
	"func generic[P stringer](x P) {}\n\n" +
	"func usesTypes() {\n" +
	"\ttype local struct{ a, b int }\n" +
	"\tvar _ local\n" +
	"\tvar _ Point\n" +
	"\tvar _ = Outer{}\n" +
	"\tvar _ Shape\n" +
	"\tvar _ PointAlias\n" +
	"\tvar _ lib.Named\n" +
	"\tvar _ List[int]\n" +
	"\tvar _ T\n" +
	"\tvar _ Alias\n" +
	"\tvar _ Mixed\n" +
	"}\n"

// libTypes is the file l.go of the library with a type of fields
// that are exported and not, and a method that is not exported, which
// gopls leaves out of the hover of a type in another package.
const libTypes = defsLib + "\n// Inner is embedded.\ntype Inner struct{ secret, Open int }\n\nfunc (n Named) quiet() {}\n"

// typeAsks are the places of defsTypes that gopls shows a type at.
var typeAsks = []hoverAsk{
	{"type Point", 5}, {"type Wasteful", 5}, {"type Outer", 5}, {"type inner", 5}, {"type Shape", 5},
	{"type stringer", 5}, {"type Small", 5}, {"type PointAlias", 5}, {"type LibAlias", 5},
	{"type IntAlias", 5}, {"type Num2", 5}, {"type Celsius", 5}, {"type List", 5}, {"type Fn", 5},
	{"type Chans", 5}, {"type Cycle", 5}, {"type Empty", 5}, {"type Nums", 5}, {"type Big", 5},
	{"type Huge", 5}, {"type ptrToPoint", 5}, {"type Mixed", 5}, {"[P stringer", 1}, {"x P)", 2},
	{"type local", 5}, {"_ local", 2}, {"_ Point", 2}, {"_ = Outer", 4}, {"_ Shape", 2},
	{"_ PointAlias", 2}, {"_ lib.Named", 6}, {"_ List[int]", 2}, {"_ T\n", 2}, {"_ Alias", 2},
	{"_ Mixed", 2}, {"= Num\n", 2}, {"\tstringer\n", 1}, {"type PointPtr", 5}, {"type Some", 5},
	{"\tW Wasteful", 1},
}

// hoveredTypeSeeds are sessions in which an editor asks for the hover
// of types, in the formats and details that show their parts.
func hoveredTypeSeeds() [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const e = "defs/e.go"
	with := func(formats, options string) []step {
		steps := []step{opened(1, "defs/lib/l.go", "go", 1, libTypes), opened(2, e, "go", 1, defsTypes)}
		for i, ask := range typeAsks {
			steps = append(steps, hoverAt(3+i, e, placeOf(defsTypes, ask.needle, ask.off)))
		}
		return hoverWith(formats, never+options, append(steps, stop)...)
	}
	return [][]step{
		with("", ""),
		with("", `,"hoverKind":"SingleLine"`),
		with("", `,"hoverKind":"Structured"`),
		with("", `,"hoverKind":"NoDocumentation"`),
		with(`["plaintext"]`, `,"hoverKind":"FullDocumentation"`),
	}
}
