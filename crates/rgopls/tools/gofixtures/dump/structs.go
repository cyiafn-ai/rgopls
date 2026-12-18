package main

import (
	"strconv"
	"strings"
)

// structLib is a text for lib/l.go of the folder defs with struct
// types of another package: exported and unexported fields, and an
// embedded struct.
const structLib = `// Package lib is a library.
package lib

// Named has a name.
type Named struct {
	Name  string
	Count int
}

// Hidden has a field another package cannot fill.
type Hidden struct {
	Visible int
	hidden  int
}

// Only has nothing another package can fill.
type Only struct{ only int }

// Embed embeds a struct of its package.
type Embed struct {
	Named
	Extra int
}

// Count counts.
var Count = 1
`

// structHead is the head of structKinds, which the variants of
// structVariant replace.
const structHead = `package def

import (
	"example.com/defs/lib"
	errlib "example.com/defs/lib"
	u "unsafe"
)

var _ = errlib.Count
`

// structKinds is a text for e.go with each kind of struct literal
// gopls's fill struct tells apart: every kind of field type, embedded
// and promoted fields, names in scope that fit, elided literals,
// literals of other packages, anonymous structs, comments and the
// errors of its fix.
const structKinds = structHead + `
type Inner struct {
	I1 int
	I2 string
}

type Ptr struct{ P1, P2 bool }

type Outer struct {
	Inner
	*Ptr
	O int
}

type Shadow struct {
	Inner
	I1 string
}

type All struct {
	B    bool
	N    int
	F    float64
	C    complex128
	S    string
	R    rune
	By   byte
	Sl   []int
	M    map[string]int
	Ar   [3]int
	Ch   chan int
	Cs   chan<- int
	Cr   <-chan int
	Cc   chan (<-chan int)
	Fn   func(a int, b ...string) (int, error)
	Fn0  func()
	Fn1  func(int) bool
	P    *int
	PS   *Inner
	PA   *[2]int
	PSl  *[]int
	PM   *map[int]int
	PE   *error
	PF   *func()
	PP   **int
	I    any
	E    error
	St   struct{ x, y int }
	Pt   u.Pointer
	FnU  func(u.Pointer)
	Lib  lib.Named
	LibP *lib.Named
	Nm   Names
	NmM  Mapped
	Gen  Box[int]
	Gen2 Pair[string, lib.Named]
	Al   Alias
	AlS  AliasSlice
	Arr  Arr
	If   interface{ M() }
	Bad  Undefined
}

type Tagged struct{ Label string }

const label = 4

type Number interface{ ~int | ~float64 }

type Weird struct {
	N  Number
	PN *Number
	PU *Undefined
	M  int
}

type Names []string

type Mapped map[int]string

type Box[T any] struct{ V T }

type Pair[K comparable, V any] struct {
	K K
	V V
}

type Alias = Inner

type AliasSlice = []int

type Arr [2]Inner

type Counter struct {
	Count int
	Total int
	Name  string
	Err   error
	Names Names
	Any   any
}

var global = 3

const untyped = 4

func uses(a All, n int, s string, err error, names Names) {
	var count, total int
	name := "x"
	_ = All{}
	_ = All{N: 1}
	_ = Inner{}
	_ = &Inner{I1: n}
	_ = []Inner{{}, {I1: 1}}
	_ = []*Inner{{}}
	_ = map[string]Inner{"a": {}}
	_ = Outer{}
	_ = Outer{I1: 1}
	_ = Outer{Inner: Inner{}, I1: 2}
	_ = Outer{P1: true}
	_ = Outer{I1: 1, I2: "", Ptr: nil, O: 3}
	_ = Shadow{I2: ""}
	_ = Inner{1, "x"}
	_ = Inner{1}
	_ = lib.Only{only: 1}
	_ = struct{ abc, abcd, e int }{}
	_ = Inner{I1: 1, I2: ""}
	_ = struct{ a, b int }{}
	_ = struct {
		Alpha, Beta, Gamma, Delta, Epsilon int
		zeta                               string
	}{}
	_ = lib.Named{}
	_ = lib.Hidden{}
	_ = lib.Only{}
	_ = lib.Embed{Extra: 1}
	_ = lib.Embed{Name: ""}
	_ = Box[int]{}
	_ = Pair[string, int]{}
	_ = Alias{}
	_ = Arr{{}}
	_ = Counter{}
	c, d := 1, Counter{Count: count}
	_ = Inner{
		// a comment
		I1: 1, // trailing
		/* before */ I2: "",
	}
	_ = Inner{ // after brace
	}
	_ = Outer{
		O: 1, // o
		// last
	}
	_ = Inner{I1: 1 /* inside */}
	_ = struct{ In Inner }{}
	_ = Outer{I1: 1, Inner: Inner{}}
	_ = Outer{O: 1/* tight */}
	_ = Outer{
		// a comment
		O: 1, // trailing
		/* before */ Ptr: nil,
	}
	_ = Outer{O: /* in */ 1, Ptr: nil}
	_ = Counter{Any: func() {
		// body
		x := 1/* tight */
		_ = x
	}, Count: 1}
	_, _, _, _, _ = count, total, name, c, d
}

func generic[T any, S ~struct{ X int }](t T) {
	_ = S{}
	_ = Box[T]{}
	_ = struct{ a, b, c, d, e T }{}
	type TA = T
	_ = struct {
		V TA
		W int
	}{}
}

func picks(anyCount, totalA, totalB int) {
	_ = Tagged{}
	_ = Counter{}
	_ = Weird{}
	_ = Counter{Any: func(each int) {}}
}
` + "\nfunc crlf() {\n\t_ = Outer{\n\t\tO: 1, /* one\r\n\t\ttwo */\n\t}\n}\n"

// structHeads are the variants of structHead: lib and unsafe under
// other names, lib dot-imported, and a file for Go 1.26, where a key
// cannot name a promoted field.
var structHeads = []string{
	"package def\n\nimport (\n\tl \"example.com/defs/lib\"\n\t\"unsafe\"\n)\n\ntype libNamed = l.Named\n",
	"package def\n\nimport (\n\t. \"example.com/defs/lib\"\n\t. \"unsafe\"\n)\n\nvar _ = Named{}\n",
	"//go:build go1.26\n\n" + structHead,
}

// structVariant is structKinds with the head head, its names of lib
// and unsafe written as head writes them.
func structVariant(head string) string {
	body := strings.TrimPrefix(structKinds, structHead)
	switch {
	case strings.Contains(head, "\tl \""):
		body = strings.ReplaceAll(body, "lib.", "l.")
		body = strings.ReplaceAll(body, "u.Pointer", "unsafe.Pointer")
	case strings.Contains(head, ". \""):
		body = strings.ReplaceAll(body, "lib.", "")
		body = strings.ReplaceAll(body, "u.Pointer", "Pointer")
	}
	return head + body
}

// structBroken is structKinds with a syntax error that gopls repairs.
const structBroken = structKinds + "\nfunc broken() {\n\t_ = Inner{I1: 1,\n}\n"

// structTexts are the texts with struct literals for e.go: structKinds
// twice, its variants and the broken one.
func structTexts() []string {
	texts := []string{structKinds, structKinds, structBroken}
	for _, head := range structHeads {
		texts = append(texts, structVariant(head))
	}
	return texts
}

// structMethod names the random sessions of definedSession that ask
// to fill struct literals.
const structMethod = "fillStruct"

// structContexts are the contexts of their requests for code actions.
var structContexts = []string{
	`"only":["refactor.rewrite.fillStruct"]`, `"only":["refactor.rewrite.fillStruct"]`,
	`"only":["refactor.rewrite"]`, `"only":["refactor.rewrite.fillStruct"],"triggerKind":2`,
}

// structSeeds are sessions in which an editor asks to fill struct
// literals: with parts 0 and 5 the titles at every node of each half
// of structKinds, with parts 1 and 2 the edits of the fix at every
// node of each half of it, and with parts 3 and 4 the titles and
// edits of each half of its variants at each literal.
func structSeeds(part int) [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const d, e, l = "defs/d.go", "defs/e.go", "defs/lib/l.go"
	clean := opened(1000000, d, "go", 1, "package def\n")
	lib := opened(1000002, l, "go", 1, structLib)
	with := func(steps ...step) []step {
		session := viewed([]string{"defs"}, never, actionCaps, steps...)
		session[0] = tool(typedLists(defsAll))
		return session
	}
	fill := `"only":["refactor.rewrite.fillStruct"]`
	batches := func(text string, steps []step) [][]step {
		var seeds [][]step
		for len(steps) > 0 {
			n := min(len(steps), 100)
			opening := opened(1000001, e, "go", 1, text)
			seeds = append(seeds, with(append([]step{clean, lib, opening}, append(steps[:n:n], stop)...)...))
			steps = steps[n:]
		}
		return seeds
	}
	if part < 3 || part == 5 {
		ask := func(id int, span string) step { return resolveAt(id, e, span, "fillstruct") }
		if part == 0 || part == 5 {
			ask = func(id int, span string) step { return actionAt(id, e, span, fill) }
		}
		steps := nodeAsks(1, structKinds, ask)
		half := len(steps) / 2
		if part == 2 || part == 5 {
			return batches(structKinds, steps[half:])
		}
		return batches(structKinds, steps[:half])
	}
	var seeds [][]step
	texts := structTexts()[2:4]
	if part == 4 {
		texts = structTexts()[4:]
	}
	for _, text := range texts {
		lines := strings.Count(text, "\n")
		steps := []step{actionAt(1, e, "0:0-"+strconv.Itoa(lines)+":0", fill)}
		for i, at := range bracePlaces(text) {
			steps = append(steps, actionAt(10+2*i, e, at, fill), resolveAt(11+2*i, e, at, "fillstruct"))
		}
		for i, span := range afterCloses(text) {
			steps = append(steps, actionAt(5000+i, e, span, fill))
		}
		if off := strings.Index(text, "(each"); off >= 0 {
			steps = append(steps, resolveAt(6000, e, bytePlace(text, off+5), "fillstruct"))
		}
		seeds = append(seeds, batches(text, steps)...)
	}
	return seeds
}

// bracePlaces are the places of each opening brace of a literal in
// text, which is ASCII: each { after a letter, ] or }, as
// line:character.
func bracePlaces(text string) []string {
	var places []string
	for off := 1; off < len(text); off++ {
		if text[off] != '{' {
			continue
		}
		before := text[off-1]
		if before != ']' && before != '}' && before != '{' && !(before >= 'a' && before <= 'z' || before >= 'A' && before <= 'Z' || before >= '0' && before <= '9') {
			continue
		}
		places = append(places, bytePlace(text, off))
	}
	return places
}

// bytePlace is the place of the byte at off in text, which is ASCII, as
// line:character.
func bytePlace(text string, off int) string {
	line := strings.Count(text[:off], "\n")
	character := off - strings.LastIndex(text[:off], "\n") - 1
	return strconv.Itoa(line) + ":" + strconv.Itoa(character)
}

// afterCloses are the ranges that start just after each closing brace
// in text and take the next two bytes, so that a literal ending where
// the range starts is in the asked subtree.
func afterCloses(text string) []string {
	var spans []string
	for off := 0; off+3 <= len(text); off++ {
		if text[off] == '}' {
			spans = append(spans, bytePlace(text, off+1)+"-"+bytePlace(text, off+3))
		}
	}
	return spans
}
