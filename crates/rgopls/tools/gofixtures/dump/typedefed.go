package main

import (
	"strconv"
	"strings"
)

// defsKinds is a text for the file e.go of the folder defs with the
// kinds of type gopls finds names in for a type definition: defined
// and generic types, pointers, slices, arrays, channels, maps,
// structs, functions with no result, one or two, basic types of the
// universe and of unsafe, untyped constants, nil, a label, a package
// name, a built-in function, the name of a type switch and the names of the
// statement before it.
const defsKinds = `package def

import (
	"unsafe"

	"example.com/defs/lib"
)

type Pair[K comparable, V any] struct {
	k K
	v V
}

func both() (*T, lib.Named) { return nil, lib.Named{} }

func none() {}

var (
	m    = map[string]T{}
	s    = struct{ A int }{}
	ch   chan []*E
	arr  [2]Num
	f    = both
	g    = none
	pr   Pair[int, T]
	b    byte
	r    rune
	bo   = true
	nilv = nil
	k    = 1 << 3
	an   any
	er   error
	pt   = &T{}
	fr   func() (int, string)
	up   = unsafe.Pointer(nil)
)

func cases(x any) {
	switch v := x.(type) {
	case int:
		_ = v
	}
	switch x.(type) {
	}
	switch y := pt; w := x.(type) {
	default:
		_, _ = y, w
	}
	_ = len("a") + cap([]int{})
	_ = lib.New("n").Hello()
here:
	goto here
	_ = []T{{N: 1}}
	_ = m["a"].N
	_ = f
	_ = Pair[string, int]{}
	_ = 'a' + 1.5
	_ = [...]E{}
	var _ = struct{}{}
}
`

// typedefAt asks for the type definition of what the file name has
// at the place at, line:character. A selection is the range of
// placeAsk.
func typedefAt(id any, name, at string, selection ...string) step {
	return placeAsk("textDocument/typeDefinition", id, name, at, "", selection...)
}

// typedefedSeeds are sessions in which an editor asks for type
// definitions: at every token of the files of the folder defs and of
// a file with each kind of type, with ranges over several nodes, of
// blanks and outside the file, of files of other kinds, and with the
// files that stand in for Go's builtin.go and unsafe.go open.
func typedefedSeeds() [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const d, e, l = "defs/d.go", "defs/e.go", "defs/lib/l.go"
	with := func(steps ...step) []step { return defsWith(defsAll, never, steps...) }
	tokens := func(id int, name, text string) []step {
		return tokenAsks(id, text, true, func(id int, at string) step { return typedefAt(id, name, at) })
	}
	var seeds [][]step
	// A session ends well before gopls refreshes its cache of
	// imports in the background, 30 seconds in, which it logs.
	chunked := func(first []step, steps []step) {
		for len(steps) > 0 {
			n := min(len(steps), 100)
			seeds = append(seeds, with(append(append([]step{}, first...), append(steps[:n:n], stop)...)...))
			steps = steps[n:]
		}
	}
	chunked([]step{opened(1, d, "go", 1, defsD)}, tokens(2, d, defsD))
	chunked(nil, append(tokens(1, e, defsE), tokens(100, l, defsLib)...))
	chunked([]step{opened(1, e, "go", 1, defsKinds)}, tokens(2, e, defsKinds))
	at := func(needle string, off int) string { return placeOf(defsKinds, needle, off) }
	span := func(needle string, from, to int) string { return at(needle, from) + "-" + at(needle, to) }
	lines := strings.Count(defsKinds, "\n")
	seeds = append(seeds, with(opened(1, e, "go", 1, defsKinds),
		// Ranges over several nodes, over blanks and a keyword, and
		// one that ends past the file.
		typedefAt(2, e, at("m    =", 0), span("m    = map", 0, 18)),
		typedefAt(3, e, at("lib.New", 0), span("lib.New(\"n\").Hello()", 0, 20)),
		typedefAt(4, e, at("\tswitch v", 0), span("\tswitch v", 0, 1)),
		typedefAt(5, e, at("func cases", 0), span("func cases", 0, 4)),
		typedefAt(6, e, at("pr   Pair", 0), span("pr   Pair", 2, 5)),
		typedefAt(7, e, "0:0", "0:0-"+strconv.Itoa(lines+3)+":0"),
		typedefAt(8, e, strconv.Itoa(lines+3)+":0"),
		typedefAt(9, e, at("both()", 0), span("both()", 0, 6)),
		// Files of other kinds, and one the go command did not list.
		typedefAt(10, "defs/go.mod", "0:3"), typedefAt(11, "defs/a.s", "0:0"),
		typedefAt(12, "defs/lib/../e.go", at("package def", 9)), stop))
	// The files that stand in for Go's builtin.go and unsafe.go,
	// open with other texts: a basic type the file does not declare.
	builtins := "package builtin\n\ntype int int\n\ntype error interface {\n\tError() string\n}\n\ntype any = interface{}\n"
	unsafes := "package unsafe\n\ntype Pointer *int\n"
	seeds = append(seeds, with(opened(1, "defs/builtin/builtin.go", "go", 1, builtins), opened(2, e, "go", 1, defsKinds),
		typedefAt(3, e, at("b    byte", 0)), typedefAt(4, e, at("r    rune", 0)), typedefAt(5, e, at("bo   =", 0)),
		typedefAt(6, e, at("an   any", 0)), typedefAt(7, e, at("er   error", 0)), typedefAt(8, e, at("fr   func", 0)),
		opened(9, "defs/unsafe/unsafe.go", "go", 1, unsafes), typedefAt(10, e, at("up   =", 0)),
		typedefAt(11, d, placeOf(defsD, "p    = unsafe", 0)), stop))
	return seeds
}
