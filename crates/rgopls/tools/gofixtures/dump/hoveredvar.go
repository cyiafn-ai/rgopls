package main

import "strings"

// defsVars is a text for the file e.go of the folder defs with
// variables of every kind gopls shows: of the package with each place
// a doc comment may be in, local ones declared by assignments, specs,
// parameters, results, ranges and select cases, variables of a
// library that the file imports by two names, the name of a type
// switch and its clauses, and variables in selectors, which gopls
// links to the type they are selected from.
const defsVars = `package def

import (
	lib "example.com/defs/lib"
	l "example.com/defs/lib"
)

// Shown is a package variable.
// It has two sentences, e.g. this one.
var Shown = lib.New("x")

// Grouped vars share this.
var (
	// One has its own doc.
	One int
	Two, three = 2, "3" // trailing comment
	four       *l.Named
)

var Five = T{} // the comment at the end

/*
Six has a block comment: *stars* and _underscores_.

# A heading

	code
*/
var Six = map[string][]*T{}

// Copyright 2026 nobody.
var noticed int

var _ = Shown

// P is a defined pointer type, through which a field is selected.
type P *T

var Ptr P

type hidden struct{ H int }

var Hid hidden

func (t *T) vars(p int, // p is a parameter
	// q has a doc.
	q string) (r error) {
	// x is local.
	x := p
	y, z := 1, 2
		// two tabs.
		w := q
	// one tab is allowed
	v := w
	var u = x // u comment
	for i, c := range q {
		_, _ = i, c
	}
	_ = lib.Count + l.Other + 0
	_, _, _ = x, y, z
	_, _, _ = u, v, t
	Five.N = 1
	Local := T{}
	Local.N = 2
	type Inner struct{ M int }
	Pub := Inner{}
	Pub.M = 3
	Ptr.N = 4
	Hid.H = 5
	/* before */ m := 6
	// Both of them.
	k, j := m, 7
	_, _ = k, j
	local := &T{}
	_, _ = local.Method(1)
	Shown.Name = ""
	var iface any = x
	switch s := iface.(type) {
	case int:
		_ = s
	case *T, string:
		_ = s
	default:
		_ = s
	}
	ch := make(chan int)
	select {
	case got := <-ch:
		_ = got
	}
	_, _, _ = noticed, Six, four
	_, _ = One, three
	return r
}
`

// A hoverAsk is a place of a text: a piece of it and how far into the
// piece.
type hoverAsk struct {
	needle string
	off    int
}

// varAsks are the places of defsVars that gopls shows a variable at:
// a text of it and how far into the text.
var varAsks = []hoverAsk{
	{"var Shown", 4}, {"= Shown\n", 2}, {"One int", 0}, {"Two, three", 0}, {"Two, three", 5}, {"four       *l", 0},
	{"Five = T", 0}, {"Six = map", 0}, {"noticed int", 0}, {"p int, //", 0}, {"q string)", 0}, {"r error)", 0},
	{"x := p", 0}, {"y, z := 1", 0}, {"y, z := 1", 3}, {"w := q", 0}, {"v := w", 0}, {"u = x", 0}, {"i, c := range", 0},
	{"i, c := range", 3}, {"lib.Count", 4}, {"Other + 0", 0}, {"Five.N", 0}, {"Local := T", 0}, {"Local.N", 0},
	{"local.Method", 0}, {"Shown.Name", 0}, {"t *T) vars", 0}, {"u, v, t", 6}, {"iface any", 0}, {"s := iface", 0},
	{"_ = s\n\tcase *T", 4}, {"_ = s\n\tdefault", 4}, {"_ = s\n\t}", 4}, {"got := <-ch", 0}, {"_ = got", 4},
	{"ch := make", 0}, {"Pub.M", 0}, {"Ptr.N", 0}, {"Hid.H", 0}, {"m := 6", 0}, {"k, j", 0}, {"noticed, Six", 0}, {"Six, four", 0}, {"four\n", 0}, {"One, three", 0}, {"return r", 7},
}

// varTest is a text for the test file d_test.go of the folder defs
// with variables of its own package and of the library. gopls links
// to none in the package made for the test.
const varTest = "package def\n\nimport \"example.com/defs/lib\"\n\n// InTest is in a test.\nvar InTest = Shown\n\nvar _ = lib.Count\n"

// hoveredVarSeeds are sessions in which an editor asks for the hover
// of variables: at each kind, in every format and with every detail,
// with links turned off and to another site, with GOPRIVATE naming
// the library, and in a test file.
func hoveredVarSeeds() [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const e = "defs/e.go"
	asks := func(text string, first int) []step {
		var steps []step
		for i, ask := range varAsks {
			steps = append(steps, hoverAt(first+i, e, placeOf(text, ask.needle, ask.off)))
		}
		return steps
	}
	with := func(formats, options string) []step {
		steps := append([]step{opened(1, e, "go", 1, defsVars)}, asks(defsVars, 2)...)
		return hoverWith(formats, never+options, append(steps, stop)...)
	}
	plain := strings.NewReplacer("import (\n\tlib \"example.com/defs/lib\"\n\tl \"example.com/defs/lib\"\n)", "import \"example.com/defs/lib\"", "l.Other", "lib.Other", "*l.Named", "*lib.Named")
	seeds := [][]step{
		with("", ""),
		with("", `,"hoverKind":"SynopsisDocumentation"`),
		with("", `,"hoverKind":"Structured"`),
		with("", `,"hoverKind":"SingleLine"`),
		with("", `,"hoverKind":"NoDocumentation"`),
		with(`["plaintext"]`, ""),
		with(`["other","markdown"]`, ""),
		with("", `,"linksInHover":false`),
		with("", `,"linkTarget":"example.org/docs"`),
		with("", `,"linkTarget":""`),
		with(`["other"]`, `,"linkTarget":"godocs.io"`),
	}
	bare := plain.Replace(defsVars)
	steps := append([]step{opened(1, e, "go", 1, bare)}, asks(bare, 2)...)
	seeds = append(seeds, hoverWith("", never, append(steps, stop)...))
	private := hoverWith("", never, append(steps[:0:0], opened(1, e, "go", 1, defsVars), hoverAt(2, e, placeOf(defsVars, "var Shown", 4)),
		hoverAt(3, e, placeOf(defsVars, "lib.Count", 4)), stop)...)
	privately := typedLists(defsAll)
	privately.env = reply{out: strings.Replace(goodEnv.out, `"GOPRIVATE":""`, `"GOPRIVATE":"example.com/defs/lib,x"`, 1)}
	private[0] = tool(privately)
	seeds = append(seeds, private)
	// gopls's own documentation viewer links nowhere for a local
	// variable, and shows no link with a single line.
	viewer := func(options string, ask hoverAsk) []step {
		return hoverWith("", never+`,"linksInHover":"gopls"`+options, opened(1, e, "go", 1, defsVars), hoverAt(2, e, placeOf(defsVars, ask.needle, ask.off)), stop)
	}
	seeds = append(seeds, viewer("", hoverAsk{"x := p", 0}), viewer(`,"hoverKind":"SingleLine"`, hoverAsk{"var Shown", 4}))
	// The library as a module of its own with a version, replaced by
	// another: gopls links to what replaces it.
	versioned := hoverWith("", never, opened(1, e, "go", 1, defsVars), hoverAt(2, e, placeOf(defsVars, "lib.Count", 4)), stop)
	module := `"Module":{"Path":"example.com/defs/lib","Version":"v1.2.3","Replace":{"Path":"example.com/fork","Version":"v0.9.0"}`
	versioned[0] = tool(typedLists(defsRoot + strings.Replace(defsLibPkg, `"Module":{"Path":"example.com/defs","Main":true`, module, 1) + defsOthers))
	seeds = append(seeds, versioned)
	const test = "defs/d_test.go"
	tested := viewed([]string{"defs"}, never, `"capabilities":{}`,
		opened(1, e, "go", 1, defsVars), opened(2, test, "go", 1, varTest),
		hoverAt(3, test, placeOf(varTest, "InTest", 0)), hoverAt(4, test, placeOf(varTest, "Shown", 0)),
		hoverAt(5, test, placeOf(varTest, "Count", 0)), hoverAt(6, e, placeOf(defsVars, "var Shown", 4)), stop)
	tested[0] = tool(typedLists(defsTested()))
	return append(seeds, tested)
}
