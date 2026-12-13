package main

// builtinDocs is a text for the file that stands in for Go's
// builtin.go, opened by the editor so that gopls reads it in place of
// the one on disk: doc comments on declarations, specs, fields and a
// group, a group whose names line up, line comments, the made-up types that gopls writes as common
// ones, a doc link, and no declaration of append.
const builtinDocs = "// Package builtin stands in for Go's.\n" +
	"package builtin\n\n" +
	"// Type is here for the documentation.\n" +
	"type Type int\n\n" +
	"// IntegerType stands for any integer.\n" +
	"type IntegerType int\n\n" +
	"type FloatType float32\n\n" +
	"type ComplexType complex64\n\n" +

	"type string string\n\n" +
	"// Numbers of two lengths line up in a group.\n" +
	"type (\n" +
	"\tcomplex128 complex128 // 128 bits.\n" +
	"\tuint8      uint8      // 8 bits.\n" +
	"\tint        int        // Signed.\n" +
	")\n\n" +
	"// The error built-in interface type is the conventional interface for\n" +
	"// representing an error condition.\n" +
	"type error interface {\n" +
	"\t// Error returns the text.\n" +
	"\tError() string\n" +
	"}\n\n" +
	"// true and false are the two untyped boolean values.\n" +
	"const (\n" +
	"\ttrue  = 0 == 0 // Untyped bool.\n" +
	"\tfalse = 0 != 0 // Untyped bool.\n" +
	")\n\n" +
	"// iota is a predeclared identifier.\n" +
	"const iota = 0 // Untyped int.\n\n" +
	"// nil is the zero value for a pointer, channel, func, interface, map, or\n" +
	"// slice type.\n" +
	"var nil Type // Type must be a pointer.\n\n" +
	"// The len built-in function returns the length of v, according to its type:\n" +
	"//\n" +
	"//\tArray: the number of elements in v.\n" +
	"//\n" +
	"// See [Type] and [IntegerType] for more.\n" +
	"func len(v Type) int\n\n" +
	"func cap(v Type) int\n\n" +
	"// The make built-in function allocates.\n" +
	"func make(t Type, size ...IntegerType) Type\n\n" +
	"// The real built-in function returns the real part of c.\n" +
	"func real(c ComplexType) FloatType\n\n" +
	"// The complex built-in function makes a complex value.\n" +
	"func complex(r, i FloatType) ComplexType\n\n" +
	"// any is an alias for interface{}.\n" +
	"type any = interface{}\n"

// defsBuiltins is a text for e.go with uses of built-ins: functions,
// types, constants, nil, the method of error, one that builtin.go
// does not declare, and names of unsafe.
const defsBuiltins = "package def\n\n" +
	"import \"unsafe\"\n\n" +
	"func b(s []int, e error) {\n" +
	"\t_ = len(s) + cap(s)\n" +
	"\t_ = make([]int, 2)\n" +
	"\t_ = real(complex(1, 2))\n" +
	"\t_, _ = true, false\n" +
	"\tvar p *int = nil\n" +
	"\t_ = p\n" +
	"\t_ = e.Error()\n" +
	"\tvar _ any\n" +
	"\tvar _ int\n" +
	"\tvar _ string\n" +
	"\tvar _ complex128\n" +
	"\tvar _ uint8\n" +
	"\t_ = append(s, 1)\n" +
	"\t_ = unsafe.Sizeof(s)\n" +
	"\tvar _ unsafe.Pointer\n" +
	"\tconst c = iota\n" +
	"\t_ = c\n" +
	"}\n"

// builtinAsks are the places of defsBuiltins that gopls shows a
// built-in at.
var builtinAsks = []hoverAsk{
	{"len(s)", 0}, {"cap(s)", 1}, {"make(", 2}, {"real(", 0}, {"complex(1", 3}, {"true, false", 0},
	{"false\n", 2}, {"nil\n", 0}, {"Error()", 2}, {"any\n", 1}, {"int\n", 0}, {"string\n", 3},
	{"append(", 0}, {"Sizeof", 2}, {"Pointer", 2}, {"iota", 1}, {"[]int, e error", 2}, {"e error", 2},
	{"complex128\n", 1}, {"uint8\n", 0},
}

// inBuiltinAsks are the places of builtinDocs that gopls shows a
// built-in at, or nothing: a name it finds in the universe, the
// method of error, and names and keywords that are no built-in.
var inBuiltinAsks = []hoverAsk{
	{"\tint ", 1}, {"\tError()", 2}, {"\ttrue", 1}, {"func len", 5}, {"func len", 1}, {"type Type", 6},
	{"(v Type)", 1}, {"type any", 6}, {"var nil", 4}, {"const iota", 7}, {"func make", 6}, {"[Type]", 2},
}

// hoveredBuiltinSeeds are sessions in which an editor asks for the
// hover of built-ins, at their uses and in the file of the built-ins,
// in the formats and details that show their parts.
func hoveredBuiltinSeeds() [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const e, builtin = "defs/e.go", "defs/builtin/builtin.go"
	with := func(formats, options string) []step {
		steps := []step{opened(1, builtin, "go", 1, builtinDocs), opened(2, e, "go", 1, defsBuiltins)}
		for i, ask := range builtinAsks {
			steps = append(steps, hoverAt(3+i, e, placeOf(defsBuiltins, ask.needle, ask.off)))
		}
		for i, ask := range inBuiltinAsks {
			steps = append(steps, hoverAt(100+i, builtin, placeOf(builtinDocs, ask.needle, ask.off)))
		}
		return hoverWith(formats, never+options, append(steps, stop)...)
	}
	// The file on disk, which gopls reads when the editor has not
	// opened it.
	disk := []step{opened(1, e, "go", 1, defsBuiltins)}
	for i, ask := range builtinAsks {
		disk = append(disk, hoverAt(2+i, e, placeOf(defsBuiltins, ask.needle, ask.off)))
	}
	return [][]step{
		hoverWith("", never, append(disk, stop)...),
		with("", ""),
		with("", `,"hoverKind":"SingleLine"`),
		with("", `,"hoverKind":"Structured"`),
		with(`["plaintext"]`, `,"hoverKind":"FullDocumentation"`),
		with("", `,"hoverKind":"NoDocumentation"`),
	}
}
