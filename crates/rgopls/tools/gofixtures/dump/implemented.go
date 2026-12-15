package main

import (
	"strconv"
	"strings"
)

// implKinds is a text for the file e.go of the folder defs with what
// gopls finds implementations of: interfaces with value and pointer
// methods behind them, an interface that embeds another, promoted
// methods, a type that implements error, generic types and
// interfaces, an empty interface, a type in a function, function
// types, func literals, dynamic calls and a static one.
const implKinds = `package def

import "example.com/defs/lib"

// Greeter greets.
type Greeter interface {
	Hello() string
}

type Shape interface {
	Area() int
	Perimeter() int
}

type Sized interface {
	Area() int
}

type Solid interface {
	Shape
	Volume() int
}

type Square struct{ side int }

func (s Square) Area() int { return s.side * s.side }

func (s *Square) Perimeter() int { return 4 * s.side }

type Circle struct{ r int }

func (k Circle) Area() int { return 3 * k.r * k.r }

func (k Circle) Perimeter() int { return 6 * k.r }

type Boxed struct {
	Square
}

func (b Boxed) Volume() int { return b.side * b.Area() }

type Failure struct{}

func (Failure) Error() string { return "failure" }

type Stack[V any] struct{ items []V }

func (s *Stack[V]) Push(v V) { s.items = append(s.items, v) }

type Pusher[V any] interface {
	Push(V)
}

type IntPusher interface {
	Push(int)
}

type Empty interface{}

type Handler func(int) string

func handle(n int) string { return "" }

func dispatch(h Handler, g Greeter, f func(int) string, sh Shape) {
	_ = h(1)
	_ = f(2)
	_ = g.Hello()
	_ = sh.Area()
	_ = handle(3)
	var show = func(n int) string { return "" }
	_ = show(4)
	type local struct{ Square }
	_ = local{}
	_ = lib.New("x").Hello()
	_ = Square.Area
}

var (
	_ Solid     = &Boxed{}
	_ Sized     = Circle{}
	_ Greeter   = lib.Named{}
	_ error     = Failure{}
	_ IntPusher = &Stack[int]{}
)
`

// implLib is a text for the file l.go of the library of the folder
// defs, with what d.go uses of it and interfaces whose methods differ
// from those of implAcross in one part of their signatures each: the
// direction of a channel, a variadic parameter, byte and int8, the
// length of an array, fields with and without a package, a map, a
// type parameter, results, an unexported method, any and an
// interface, error, and a type whose methods another package's type
// embeds.
const implLib = `// Package lib is a library.
package lib

// Named has a name.
type Named struct{ Name string }

// Hello greets.
func (n Named) Hello() string { return "hello " + n.Name }

// Count counts.
var Count, é, Other = 1, "", 2

// New makes one.
func New(name string) *Named { return &Named{Name: name} }

type Sender interface{ Send(chan<- int) }

type Receiver interface{ Send(<-chan int) }

type Varied interface{ Sum(...int) int }

type Listed interface{ Sum([]int) int }

type Bytes interface{ Put(byte) }

type Int8s interface{ Put(int8) }

type Arrays interface{ Fill([4]int) }

type Shaped interface{ Take(struct{ a int }) }

type Open interface{ Show(struct{ A int }) }

type Mapped interface{ Map(map[string]int) }

type Generic[T any] interface{ Get() T }

type Pair interface{ Swap(int, string) (string, int) }

type hidden interface{ secret() }

type Anyish interface{ Keep(any) }

type Iface interface{ Hold(interface{ M() }) }

type Errs interface{ Fail() error }

type Impl struct{}

func (Impl) Send(chan<- int) {}

func (Impl) Sum(...int) int { return 0 }

func (*Impl) Put(byte) {}

func (Impl) secret() {}

var _ hidden = Impl{}

type Faulty struct{ error }

type Wide interface{ Hold2(interface{ M(); N() }) }

type Rec[T any] interface{ Wrap(T) []T }

type Cell[T any] struct{ v T }

type Celled interface{ Use(Cell[int]) }

type Anon = struct{ a int }
`

// implAcross is a text for the file e.go of the folder defs with a
// type for each interface of implLib, and one that misses it by a
// part, for the search of the other package by fingerprints, and
// interfaces of its own for the search of its package, a generic
// method, a type that implements error, and calls of an element of a
// slice and of an instance of a generic function.
const implAcross = `package def

import "example.com/defs/lib"

type Out struct{}

func (Out) Send(chan<- int) {}

type In struct{}

func (In) Send(<-chan int) {}

type Many struct{}

func (Many) Sum(...int) int { return 0 }

type List struct{}

func (List) Sum([]int) int { return 0 }

type B struct{}

func (B) Put(byte) {}

type I8 struct{}

func (I8) Put(int8) {}

type Arr struct{}

func (Arr) Fill([4]int) {}

type Arr5 struct{}

func (Arr5) Fill([5]int) {}

type Sh struct{}

func (Sh) Take(struct{ a int }) {}

type Op struct{}

func (Op) Show(struct{ A int }) {}

type Tagged struct{}

func (Tagged) Show(struct {
	A int ` + "`json:\"a\"`" + `
}) {
}

type Mp struct{}

func (Mp) Map(map[string]int) {}

type Got struct{}

func (Got) Get() int { return 0 }

type Sw struct{}

func (Sw) Swap(int, string) (string, int) { return "", 0 }

type Sec struct{}

func (Sec) secret() {}

type Kp struct{}

func (Kp) Keep(any) {}

type Hd struct{}

func (Hd) Hold(interface{ M() }) {}

type Fl struct{}

func (Fl) Fail() error { return nil }

type Wrapped struct{ lib.Impl }

type Ali = lib.Impl

type Putter interface{ Put(byte) }

type Secret interface{ secret() }

type LocalSender interface{ Send(chan<- int) }

type LocalVaried interface{ Sum(...int) int }

type LocalArrays interface{ Fill([4]int) }

type LocalOpen interface{ Show(struct{ A int }) }

type LocalTagged interface {
	Show(struct {
		A int ` + "`json:\"a\"`" + `
	})
}

type LocalGeneric[T any] interface{ Get() T }

type LocalPair interface{ Swap(int, string) (string, int) }

type Converter interface{ Conv(int) int }

type Conv struct{}

func (Conv) Conv[U any](u U) U { return u }

type Bad struct{}

func (Bad) Error() string { return "" }

func gen[T any](t T) T { return t }

var fs []func() int

func calls() {
	_ = fs[0]()
	_ = gen[int](1)
	_ = gen(2)
}

type Hd2 struct{}

func (Hd2) Hold2(interface{}) {}

type Box[U any] struct{}

func (Box[U]) Wrap(u U) U { return u }

type Sw1 struct{}

func (Sw1) Swap(int) (string, int) { return "", 0 }

type Us struct{}

func (Us) Use(lib.Cell[string]) {}

type Failer interface{ Error() string }

type LocalPick interface{ Pick(Arr) }

type Pk struct{}

func (Pk) Pick(Arr5) {}

type LocalGrab interface{ Grab(lib.Anon) }

type Gr struct{}

func (Gr) Grab(struct{ a int }) {}

var _ = lib.Count
`

// implementedAt asks for the implementations of what the file name
// has at the place at, line:character. A selection is the range of
// placeAsk.
func implementedAt(id any, name, at string, selection ...string) step {
	return placeAsk("textDocument/implementation", id, name, at, "", selection...)
}

// implementedSeeds are sessions in which an editor asks for
// implementations: at every token of the files of the folder defs
// and of a file with each kind of query, with the package's test
// variant, with ranges over several nodes, and of files of other
// kinds; or, across, at every token of implAcross and implLib.
func implementedSeeds(across bool) [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const d, e, l = "defs/d.go", "defs/e.go", "defs/lib/l.go"
	tokens := func(id int, name, text string) []step {
		return tokenAsks(id, text, true, func(id int, at string) step { return implementedAt(id, name, at) })
	}
	var seeds [][]step
	// A session ends well before gopls refreshes its cache of
	// imports in the background, 30 seconds in, which it logs.
	chunked := func(packages string, first []step, steps []step) {
		for len(steps) > 0 {
			n := min(len(steps), 100)
			seeds = append(seeds, defsWith(packages, never, append(append([]step{}, first...), append(steps[:n:n], stop)...)...))
			steps = steps[n:]
		}
	}
	if across {
		// Types of two packages, with the library open as another text.
		// The library is asked from its first interface on: the
		// other seeds ask at what d.go uses of it.
		opens := []step{opened(1, e, "go", 1, implAcross), opened(2, l, "go", 1, implLib)}
		used := len(tokens(0, l, implLib[:strings.Index(implLib, "type Sender")]))
		chunked(defsAll, opens, append(tokens(3, e, implAcross), tokens(1000, l, implLib)[used:]...))
		return seeds
	}
	chunked(defsAll, []step{opened(1, d, "go", 1, defsD)}, tokens(2, d, defsD))
	chunked(defsAll, nil, append(tokens(1, e, defsE), tokens(100, l, defsLib)...))
	chunked(defsAll, []step{opened(1, e, "go", 1, implKinds)}, tokens(2, e, implKinds))
	at := func(needle string, off int) string { return placeOf(implKinds, needle, off) }
	span := func(needle string, from, to int) string { return at(needle, from) + "-" + at(needle, to) }
	// The test variant of the package, which has the types twice.
	seeds = append(seeds, defsWith(defsTested(), never, opened(1, e, "go", 1, implKinds),
		implementedAt(2, e, at("Greeter interface", 0)), implementedAt(3, e, at("Area() int\n\tPerimeter", 0)),
		implementedAt(4, e, at("Square struct", 0)), implementedAt(5, e, at("Error() string", 0)),
		implementedAt(6, d, placeOf(defsD, "T struct", 0)), implementedAt(7, d, placeOf(defsD, "Method(n", 0)), stop))
	lines := strings.Count(implKinds, "\n")
	seeds = append(seeds, defsWith(defsAll, never, opened(1, e, "go", 1, implKinds),
		// Ranges over several nodes, over a keyword and blanks.
		implementedAt(2, e, at("type Shape", 0), span("type Shape", 0, 10)),
		implementedAt(3, e, at("_ = g.Hello", 0), span("_ = g.Hello", 4, 13)),
		implementedAt(4, e, at("func dispatch", 0), span("func dispatch", 0, 13)),
		implementedAt(5, e, at("_ = h(1)", 5), span("_ = h(1)", 5, 8)),
		implementedAt(6, e, "0:0", "0:0-"+strconv.Itoa(lines+3)+":0"),
		// Files of other kinds, and one the go command did not list.
		implementedAt(7, "defs/go.mod", "0:3"), implementedAt(8, "defs/a.s", "0:0"),
		implementedAt(9, "defs/lib/../e.go", at("package def", 9)), stop))
	return seeds
}
