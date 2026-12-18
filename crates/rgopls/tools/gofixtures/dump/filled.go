package main

import (
	"go/ast"
	"go/parser"
	"go/token"
	"strconv"
	"strings"
)

// fillLib is a text for lib/l.go of the folder defs with an enum and an
// interface that def switches over: exported and unexported constants
// and implementations by value and by pointer.
const fillLib = `// Package lib is a library.
package lib

// Named has a name.
type Named struct{ Name string }

// Count counts.
var Count = 1

// Color is an enum of another package.
type Color int

const (
	Red Color = iota
	Green
	blue
)

// Animal is an interface of another package.
type Animal interface{ Sound() string }

type Dog struct{}

func (Dog) Sound() string { return "" }

type cat struct{}

func (cat) Sound() string { return "" }

type Bird struct{}

func (*Bird) Sound() string { return "" }

type Pet = Dog
`

// fillHead is the head of fillKinds, which the variants of fillVariant
// replace.
const fillHead = `package def

import (
	"example.com/defs/lib"
)
`

// fillKinds is a text for e.go with each kind of switch gopls's fill
// switch tells apart: over an enum of the package and of lib, over
// interfaces of both, with some cases, all cases and a default, with a
// tag that is a dotted path and one that is not, with an assignment in
// the guard, and over types that are no enum.
const fillKinds = fillHead + `
type Kind int

const (
	Circle Kind = iota
	Square
	Triangle
	hidden
)

const Other = 5

type Shape interface{ Area() int }

type Box struct{}

func (Box) Area() int { return 1 }

type Ptr struct{}

func (*Ptr) Area() int { return 2 }

type Alias = Box

// KindAlias is no defined type, so a switch on it gets no cases.
type KindAlias = Kind

// BoxPtr has a pointer for its underlying type.
type BoxPtr *Box

// broken is a constant of Kind whose value is wrong, so its use as a
// case is no constant.
const broken Kind = "x"

type holder struct {
	k Kind
	s Shape
}

func kinds(k Kind, h holder, hs []holder, s Shape, c lib.Color, a lib.Animal) {
	switch k {
	case Circle:
	}
	switch h.k {
	}
	switch hs[0].k {
	case Square, Circle:
	}
	switch Kind(1) {
	}
	switch s.(type) {
	case Box:
	}
	switch v := s.(type) {
	case *Ptr:
		_ = v
	}
	switch h.s.(type) {
	default:
	}
	switch c {
	case lib.Red:
	}
	switch a.(type) {
	case *lib.Bird, nil:
	}
	switch x := 3; x {
	}
	switch {
	}
	var e error
	switch e.(type) {
	}
	switch k {
	case Circle, Square, Triangle, hidden:
	}
	switch k {
	case Circle:
		switch h.k {
		}
	}
}

func wrong(ka KindAlias, k Kind, b Box, bp BoxPtr) {
	switch ka {
	}
	switch k {
	case broken:
	}
	switch s := Shape(b); s.(type) {
	case b:
	}
	switch b.(type) {
	}
	switch bp.(type) {
	}
}
`

// fillVariant is fillKinds with its head replaced by head, where fmt
// is imported in other ways or not at all.
func fillVariant(head string) string {
	return strings.Replace(fillKinds, fillHead, head, 1)
}

// fillHeads are the heads of the variants: fmt imported, under another
// name, with a dot, after a standard package, ungrouped, and a file
// whose only import is lib written alone.
var fillHeads = []string{
	"package def\n\nimport (\n\t\"fmt\"\n\n\t\"example.com/defs/lib\"\n)\n\nvar _ = fmt.Sprint\n",
	"package def\n\nimport (\n\tf \"fmt\"\n\t\"example.com/defs/lib\"\n)\n\nvar _ = f.Sprint\n",
	"package def\n\nimport (\n\t. \"fmt\"\n\t\"example.com/defs/lib\"\n)\n\nvar _ = Sprint\n",
	"package def\n\nimport (\n\t\"unsafe\"\n\n\t\"example.com/defs/lib\"\n)\n\nvar _ = unsafe.Sizeof(0)\n",
	"package def\n\nimport \"example.com/defs/lib\"\n",
	"package def\n\nimport (\n\t\"example.com/defs/lib\"\n)\n\n// fmt shadows the package.\nvar fmt, fmt0 = 1, 2\n",
	"package def\n\nimport (\n\t_ \"fmt\"\n\t\"example.com/defs/lib\"\n)\n",
	"// Package def has a doc.\npackage def\n\nimport \"example.com/defs/lib\" // lib\n\n// Doc of the first declaration.\n",
	"package def\n\nimport ()\n\nimport \"example.com/defs/lib\"\n",
	"package def\n\nimport \"example.com/defs/lib\"\n\nvar fmt = 1\n",
	"package def\n\nimport (\n\t. \"fmt\"\n\t\"example.com/defs/lib\"\n)\n\nvar _ = Sprint\n\n// Sprintf hides the one of the dot import.\nfunc Sprintf() {}\n",
}

// fillRenamed is fillKinds with lib imported under another name, which
// the titles and the cases of its types write.
var fillRenamed = strings.ReplaceAll(strings.Replace(fillKinds, "\t\"example.com/defs/lib\"", "\tl \"example.com/defs/lib\"", 1), "lib.", "l.")

// fillNoImports is a file without imports, whose first declaration has
// a doc comment, and one without declarations before its switch's
// function.
const fillNoImports = `package def

// Mode is an enum.
type Mode int

const (
	On Mode = iota
	Off
)

func modes(m Mode, ms map[string]Mode) {
	switch m {
	}
	switch ms["a"] {
	case On:
	}
}
`

// fillBroken is fillKinds with a selector left dangling before its
// first switch, which gopls's repair completes with a name, so that
// the text it checks is longer than the text as given.
var fillBroken = strings.Replace(fillKinds, "\tswitch k {\n\tcase Circle:\n\t}", "\t_ = h.\n\tswitch k {\n\tcase Circle:\n\t}", 1)

// switchEnds are the places, as line:character, where each switch
// statement of text ends.
func switchEnds(text string) []string {
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, "e.go", text, 0)
	if err != nil {
		panic(err)
	}
	var ends []string
	ast.Inspect(file, func(n ast.Node) bool {
		switch n.(type) {
		case *ast.SwitchStmt, *ast.TypeSwitchStmt:
			end := fset.Position(n.End())
			ends = append(ends, strconv.Itoa(end.Line-1)+":"+strconv.Itoa(end.Column-1))
		}
		return true
	})
	return ends
}

// filledSeeds are sessions in which an editor asks to fill switches:
// with part 1 at every node of fillKinds, and with parts 0 and 2 in
// each half of its variants at the whole file and at each switch.
func filledSeeds(part int) [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const d, e, l = "defs/d.go", "defs/e.go", "defs/lib/l.go"
	clean := opened(1000000, d, "go", 1, "package def\n")
	lib := opened(1000002, l, "go", 1, fillLib)
	with := func(steps ...step) []step {
		session := viewed([]string{"defs"}, never, actionCaps, steps...)
		session[0] = tool(typedLists(defsAll))
		return session
	}
	fill := `"only":["refactor.rewrite.fillSwitch"]`
	var seeds [][]step
	if part == 1 {
		steps := nodeAsks(1, fillKinds, func(id int, span string) step { return actionAt(id, e, span, fill) })
		for len(steps) > 0 {
			n := min(len(steps), 100)
			opening := opened(1000001, e, "go", 1, fillKinds)
			seeds = append(seeds, with(append([]step{clean, lib, opening}, append(steps[:n:n], stop)...)...))
			steps = steps[n:]
		}
		return seeds
	}
	// The variants take two files of the gate.
	texts := append(fillTexts()[1:], fillBroken, fillRenamed)
	half := len(texts) / 2
	texts = [][]string{texts[:half], texts[half:]}[part/2]
	for _, text := range texts {
		lines := strings.Count(text, "\n")
		steps := []step{clean, lib, opened(1000001, e, "go", 1, text),
			actionAt(1, e, "0:0-"+strconv.Itoa(lines)+":0", fill),
			actionAt(2, e, "0:0-"+strconv.Itoa(lines)+":0", `"only":["refactor.rewrite"]`)}
		for i, at := range switchPlaces(text) {
			steps = append(steps, actionAt(10+i, e, at, fill))
		}
		if text == fillKinds {
			for i, at := range switchEnds(text) {
				steps = append(steps, actionAt(100+i, e, at, fill))
			}
		}
		seeds = append(seeds, with(append(steps, stop)...))
	}
	return seeds
}

// switchPlaces are the places of each word switch of text, which is
// ASCII, as line:character.
func switchPlaces(text string) []string {
	var places []string
	for off := 0; ; off++ {
		at := strings.Index(text[off:], "switch ")
		if at < 0 {
			return places
		}
		off += at
		line := strings.Count(text[:off], "\n")
		character := off - strings.LastIndex(text[:off], "\n") - 1
		places = append(places, strconv.Itoa(line)+":"+strconv.Itoa(character))
	}
}

// fillMethod names the random sessions of definedSession that ask to
// fill switches.
const fillMethod = "fillSwitch"

// fillContexts are the contexts of their requests.
var fillContexts = []string{
	`"only":["refactor.rewrite.fillSwitch"]`, `"only":["refactor.rewrite.fillSwitch"]`,
	`"only":["refactor.rewrite"]`, `"only":["refactor.rewrite.fillSwitch"],"triggerKind":2`,
}

// fillTexts are the texts with switches for e.go: fillKinds twice, its
// variants and the file without imports.
func fillTexts() []string {
	texts := []string{fillKinds, fillKinds, fillNoImports}
	for _, head := range fillHeads {
		texts = append(texts, fillVariant(head))
	}
	return texts
}
