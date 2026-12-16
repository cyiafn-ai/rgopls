package main

import (
	"fmt"
	"strings"
)

// renameMethods is a text for the file e.go of the folder defs with
// what a renaming of a method follows: interfaces that embed others
// and share a method, methods of value and pointer receivers, methods
// promoted at several depths, one of the library behind a local
// interface, a generic type and an interface of it, and a concrete
// type that meets an interface in every way that gopls's satisfy
// finds: assignments, declarations, calls, results, sends, map keys
// and values, composite literals, conversions, comparisons, type
// switches, ranges and function literals.
const renameMethods = `package def

import "example.com/defs/lib"

type Reader interface {
	Read() int
	Close() error
}

type ReadCloser interface {
	Reader
	Reset()
}

type Closer interface{ Close() error }

type Twice interface {
	Read() int
	Size() int
}

type File struct{ n int }

func (f *File) Read() int    { return f.n }
func (f *File) Close() error { return nil }
func (f File) Reset()        {}
func (f File) Size() int     { return f.n }

type Pipe struct{ File }

func (p Pipe) Flush() {}

type Deep struct{ Pipe }

func (Deep) Close() error { return nil }

type Greeter interface{ Hello() string }

type Wrapped struct{ lib.Named }

type Counter interface{ Count() int }

type Inner struct{}

func (Inner) Count() int { return 0 }

type Left struct{}

func (Left) Size() int { return 0 }

type Right struct{}

func (Right) Size() int { return 0 }

type Outer struct{ Inner }

func (Outer) Size() int { return 1 }

type Mixed struct {
	Inner
	Left
}

type Both struct {
	Left
	Right
}

func (Both) Count() int { return 2 }

func use(r Reader, c Closer) {}

func flows(f *File, d *Deep, ch chan Closer, m map[Closer]Reader) Reader {
	var r Reader = f
	var c Closer
	c = d
	use(f, c)
	ch <- f
	m[f] = f
	_ = []Closer{f, d}
	_ = map[string]Reader{"a": f}
	_ = struct{ C Closer }{C: d}
	_ = Closer(f)
	_ = r == f
	_ = c != Closer(nil)
	switch x := c.(type) {
	case *File:
		_ = x
	case Reader:
		_ = x.Read()
	}
	for k, v := range m {
		_, _ = k, v
	}
	var g Greeter = Wrapped{}
	_ = g.Hello()
	go use(f, d)
	defer use(f, f)
	_ = f.Size() + d.Read()
	_ = func() Closer { return d }()
	var _ Counter = Outer{}
	var _ Counter = Mixed{}
	var _ Counter = Both{}
	return f
}

type Gen[T any] struct{ v T }

func (g Gen[T]) Value() T { return g.v }

type Valuer[T any] interface{ Value() T }

var _ Valuer[int] = Gen[int]{}

func pick[V Valuer[int]](v V) int { return v.Value() }

var _ = pick(Gen[int]{})

var _ Twice = &File{}
`

// renamedMethodSeeds are sessions in which an editor renames methods
// and what is around them: at every token of renameMethods to a new
// name and to two names that its types have, and in packages with a type
// error and with a syntax error, where gopls checks no method.
func renamedMethodSeeds(part int) [][]step {
	never := `"diagnosticsDelay":"1h"`
	const d, e = "defs/d.go", "defs/e.go"
	session := func(steps ...step) []step { return defsWith(defsAll, never, steps...) }
	renamed := func(id int, text, newName string) []step {
		return tokenAsks(id, text, true, func(id int, at string) step { return renameAt(id, e, at, newName) })
	}
	// d.go of the folder has errors, which stop gopls's checks of
	// methods: it is open with a text without.
	clean := opened(1000000, d, "go", 1, "package def\n")
	first := func(text string) []step { return []step{clean, opened(1, e, "go", 1, text)} }
	switch part {
	case 1:
		return inHundreds(session, first(renameMethods), renamed(2, renameMethods, "Size"))
	case 3:
		return inHundreds(session, first(renameMethods), renamed(2, renameMethods, "Close"))
	case 2:
		typed := renameMethods + "\nvar _ int = \"x\"\n"
		broken := strings.Replace(renameMethods, "func (p Pipe) Flush() {}", "func (p Pipe) Flush() {", 1)
		at := func(text, needle string) step { return renameAt(2, e, placeOf(text, needle, 0), "Renamed") }
		var sessions [][]step
		for _, text := range []string{typed, broken} {
			for _, needle := range []string{"Read() int\n\tClose", "Count() int { return 0 }", "Value() T {", "Flush"} {
				sessions = append(sessions, session(append(first(text), at(text, needle), call("s", "shutdown"))...))
			}
		}
		return sessions
	}
	return inHundreds(session, first(renameMethods), renamed(2, renameMethods, "Renamed"))
}

// satisfyUses are the ways a package can need the type T%[1]d to
// satisfy the interface I%[1]d, each its only use of them, one of
// x/tools' satisfy cases each; some are where x/tools finds no
// constraint (a comma-ok index, which it assigns the wrong way round,
// an instance, a method expression).
var satisfyUses = []string{
	"var _ I%[1]d = T%[1]d{}",
	"func use%[1]d() {\n\tvar v I%[1]d\n\tv = T%[1]d{}\n\t_ = v\n}",
	"func take%[1]d(I%[1]d) {}\n\nfunc use%[1]d() { take%[1]d(T%[1]d{}) }",
	"func many%[1]d(int, ...I%[1]d) {}\n\nfunc use%[1]d() { many%[1]d(1, T%[1]d{}, T%[1]d{}) }",
	"func use%[1]d() I%[1]d { return T%[1]d{} }",
	"func pair%[1]d() (T%[1]d, int) { return T%[1]d{}, 0 }\n\nfunc use%[1]d() (I%[1]d, int) { return pair%[1]d() }",
	"func use%[1]d(ch chan I%[1]d) { ch <- T%[1]d{} }",
	"func use%[1]d(m map[I%[1]d]int) { m[T%[1]d{}] = 1 }",
	"var _ = []I%[1]d{T%[1]d{}}",
	"var _ = map[I%[1]d]int{T%[1]d{}: 1}",
	"var _ = map[int]I%[1]d{1: T%[1]d{}}",
	"var _ = struct{ F I%[1]d }{F: T%[1]d{}}",
	"var _ = struct {\n\tA int\n\tF I%[1]d\n}{1, T%[1]d{}}",
	"var _ = I%[1]d(T%[1]d{})",
	"func use%[1]d(x I%[1]d) bool { return x == T%[1]d{} }",
	"func use%[1]d(x I%[1]d) bool { return T%[1]d{} != x }",
	"func use%[1]d(x I%[1]d) { _ = x.(T%[1]d) }",
	"func use%[1]d(x I%[1]d) { _, _ = x.(T%[1]d) }",
	"func use%[1]d(x I%[1]d) {\n\tswitch x.(type) {\n\tcase nil, T%[1]d:\n\t}\n}",
	"func use%[1]d(x I%[1]d) {\n\tswitch y := x.(type) {\n\tcase T%[1]d:\n\t\t_ = y\n\t}\n}",
	"func use%[1]d(x I%[1]d) {\n\tswitch x {\n\tcase T%[1]d{}:\n\t}\n}",
	"func use%[1]d(k I%[1]d) {\n\tfor k = range map[T%[1]d]int{} {\n\t}\n}",
	"func use%[1]d(v I%[1]d) {\n\tfor _, v = range []T%[1]d{} {\n\t}\n}",
	"func use%[1]d(v I%[1]d) {\n\tfor _, v = range &[1]T%[1]d{} {\n\t}\n}",
	"func use%[1]d(k I%[1]d, ch chan T%[1]d) {\n\tfor k = range ch {\n\t}\n}",
	"var _ = func() I%[1]d { return T%[1]d{} }",
	"var _ = append([]I%[1]d{}, T%[1]d{})",
	"func use%[1]d(m map[I%[1]d]int) { _, _ = m[T%[1]d{}] }",
	"func use%[1]d(m map[I%[1]d]int) { delete(m, T%[1]d{}) }",
	"func pair%[1]d() (T%[1]d, int) { return T%[1]d{}, 0 }\n\nfunc use%[1]d() {\n\tvar a I%[1]d\n\ta, _ = pair%[1]d()\n\t_ = a\n}",
	"func take%[1]d(I%[1]d) {}\n\nfunc use%[1]d() {\n\tgo take%[1]d(T%[1]d{})\n\tdefer take%[1]d(T%[1]d{})\n}",
	"func gen%[1]d[V I%[1]d](v V) {}\n\nvar _ = gen%[1]d[T%[1]d]",
	"var _ = T%[1]d.M%[1]d",
	"type Big%[1]d interface {\n\tM%[1]d()\n\tN%[1]d()\n}\n\nfunc use%[1]d(b Big%[1]d) I%[1]d { return b }",
	"func use%[1]d() {\n\tvar a, b I%[1]d = T%[1]d{}, nil\n\t_, _ = a, b\n}",
	"func use%[1]d() {\n\tvar a I%[1]d\n\ta, b := T%[1]d{}, 1\n\t_, _ = a, b\n}",
	"func use%[1]d(p *I%[1]d) { *p = T%[1]d{} }",
	"func use%[1]d() any { return []I%[1]d{0: T%[1]d{}} }",
	"func use%[1]d(f func(I%[1]d)) { f(T%[1]d{}) }",
	"const c%[1]d = 1\n\nfunc use%[1]d(x I%[1]d) bool { return x == T%[1]d{} && c%[1]d == 1 }",
}

// renameSatisfied is a text for the file e.go of the folder defs
// with an interface I and a type T of one method M each for each of
// satisfyUses, and that use.
func renameSatisfied() string {
	var text strings.Builder
	// Doc links name the methods of exported types, with a star or
	// without, but not those of interfaces or unexported types.
	text.WriteString("// Package def links [T0.M0], [*T1.M1], [I2.M2], [T3.M3.x], [t.M] and [P.M].\npackage def\n")
	text.WriteString("\ntype t struct{}\n\nfunc (t) M() {}\n\ntype P struct{}\n\nfunc (*P) M() {}\n")
	for k, use := range satisfyUses {
		fmt.Fprintf(&text, "\ntype I%[1]d interface{ M%[1]d() }\n\ntype T%[1]d struct{}\n\nfunc (T%[1]d) M%[1]d() {}\n\n", k)
		fmt.Fprintf(&text, use+"\n", k)
	}
	return text.String()
}

// renamedSatisfiedSeeds are sessions in which an editor renames the
// method of each interface and each type of renameSatisfied: one in
// a constraint takes the other along, and the type's alone makes the
// type no longer satisfy the interface.
func renamedSatisfiedSeeds() [][]step {
	never := `"diagnosticsDelay":"1h"`
	const d, e = "defs/d.go", "defs/e.go"
	text := renameSatisfied()
	steps := []step{opened(1000000, d, "go", 1, "package def\n"), opened(1, e, "go", 1, text)}
	for k := range satisfyUses {
		abstract := placeOf(text, fmt.Sprintf("M%d() }", k), 0)
		concrete := placeOf(text, fmt.Sprintf("M%d() {}", k), 0)
		steps = append(steps, renameAt(2*k+2, e, abstract, "Renamed"), renameAt(2*k+3, e, concrete, "Renamed"))
	}
	// The method of an interface that another interface must satisfy,
	// the method of the other renamed to a name the first has, and
	// methods whose doc links have stars or are of no exported type.
	for k, use := range satisfyUses {
		if strings.Contains(use, "Big") {
			steps = append(steps, renameAt(1000, e, placeOf(text, fmt.Sprintf("\tM%d()\n\tN", k), 1), "Renamed"),
				renameAt(1003, e, placeOf(text, fmt.Sprintf("M%d() }", k), 0), fmt.Sprintf("N%d", k)))
		}
	}
	steps = append(steps, renameAt(1001, e, placeOf(text, "func (t) M", 9), "Renamed"), renameAt(1002, e, placeOf(text, "func (*P) M", 10), "Renamed"))
	return [][]step{defsWith(defsAll, never, append(steps, call("s", "shutdown"))...)}
}

// renamedAcrossSeeds are sessions in which an editor renames a
// method of the library of the folder refs that the package top
// calls through the package between, which top sees without an
// import of the library, and an interface method of the package
// between that the library's type must satisfy.
func renamedAcrossSeeds() [][]step {
	never := `"diagnosticsDelay":"1h"`
	const l, m, t = "refs/lib/l.go", "refs/mid/m.go", "refs/top/t.go"
	lib := refsLib + "\n// Greet greets.\nfunc (n Named) Greet() string { return n.Name }\n"
	top := refsTop + "\nvar Greeting = mid.Middle.Greet()\n"
	greeter := refsMid + "\n// Greeter greets.\ntype Greeter interface{ Greet() string }\n"
	var sessions [][]step
	// With the assignment, renaming Greet breaks it; without, the rename
	// edits the library, the use in top and the interface of mid.
	for _, mid := range []string{greeter + "\nvar _ Greeter = lib.Named{}\n", greeter} {
		// The folder's own package has type errors on disk.
		open := []step{opened(1, l, "go", 1, lib), opened(2, t, "go", 1, top), opened(3, m, "go", 1, mid),
			opened(4, "refs/r.go", "go", 1, "package ref\n"), opened(5, "refs/s.go", "go", 1, "package ref\n")}
		asks := []step{
			renameAt(10, l, placeOf(lib, "Greet() string {", 0), "Hail"),
			renameAt(11, t, placeOf(top, "Greet()", 0), "Hail"),
			renameAt(12, m, placeOf(mid, "Greet() string }", 0), "Hail"),
		}
		for _, packages := range []string{refsAll, refsTested()} {
			steps := append(append(append([]step{}, open...), asks...), call("s", "shutdown"))
			sessions = append(sessions, refsWith(packages, never, steps...))
		}
	}
	return sessions
}
