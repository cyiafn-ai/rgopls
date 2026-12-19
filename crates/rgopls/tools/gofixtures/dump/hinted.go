package main

import (
	"fmt"
	"math/rand"
	"strings"
)

// hintedText is a file of the package def with a hint of every kind,
// and calls whose dropped errors gopls lets pass.
const hintedText = `package def

import (
	"bytes"
	"fmt"
	"hash/maphash"
	"io"
	"strings"

	"example.com/defs/lib"
)

type Point struct{ X, Y int }

type Inner struct{ A int }

type Outer struct {
	Inner
	*lib.Named
	B string
}

type Pair[K comparable, V any] struct {
	Key K
	Val V
}

type Ééééééééééééééééé struct{ É int }

const (
	Zero = iota
	One
	Two          = One + One
	Str          = "s"
	Flag         = true
	Neg          = -1
	Big          = 1 << 100
	_            = 3
	Float        = 1.5 / 3
	Name, Other  = "a", "b"
	Calc, Lit    = 2 * 3, 4
	Paren        = (5)
	Not          = !Flag
	Long         = "a very long string constant that goes on and on and on and on and on and on and on"
	Bad          = undefined
	Few, Many    = 1
	Sum, More    = 1 + 1
	Once         = 1 + 1, 2
)

const Single = len("abc")

const Typed float64 = 2

func pairOf[K comparable, V any](k K, v V) Pair[K, V] { return Pair[K, V]{k, v} }

func three[A, B, C any](a A, b B, c C) {}

func sum(nums ...int) int { return 0 }

func move(x, y int, label string) error { return nil }

func fail() error { return nil }

func two() (int, error) { return 0, nil }

func (p Point) Scale(factor int) Point { return p }

func (p *Point) Shift(dx, dy int) error { return nil }

func call[F ~func(n int) error](f F) { f(1) }

func lits[S ~[]Point, M map[string]*Point](s S, m M) {
	_ = S{{1, 2}}
	_ = M{"a": {3, 4}}
}

func uses(names []string, m map[string]Point, ch chan int) {
	x := 1
	y, err := two()
	var z, w = 1.5, "w"
	var typed int = 3
	p := Point{1, 2}
	q := &Point{X: 1}
	o := Outer{A: 1, Name: "n", B: "b"}
	ps := []Point{{1, 2}, {3, 4}}
	pps := []*Point{{5, 6}}
	mp := map[string]Point{"a": {7, 8}}
	nested := [][]Point{{{1, 1}}}
	anon := []struct{ in, want string }{{"a", "b"}}
	long := map[string][]Pair[string, Ééééééééééééééééé]{}
	wide := []Ééééééééééééééééé{{1}}
	pair := pairOf("k", 2)
	pair2 := pairOf[string]("k", 2)
	three(1, "b", 2.5)
	three[int](1, "b", 2.5)
	three[int, string](1, "b", 2.5)
	lib.New("n")
	move(1, 2, "label")
	label := "l"
	move(x, y, label)
	sum(1, 2, 3)
	sum()
	_ = append(names, "x")
	p.Scale(2)
	p.Shift(1, 1)
	fail()
	fail() // ignore error
	fail() /* cannot fail */
	fail() // can't fail, really
	fail() // discard error
	fail() // other words
	two()
	(fail)()
	Point.Scale(p, 3)
	defer fail()
	go fail()
	fmt.Println("x")
	fmt.Errorf("e")
	fmt.Fprintln(nil, "x")
	var b bytes.Buffer
	b.WriteString("s")
	b.Read(nil)
	var sb strings.Builder
	sb.Write(nil)
	sb.Reset()
	_ = strings.Of("s", 1)
	_ = strings.Of[string]("s", 2)
	io.WriteString(&b, "s")
	io.ReadAll(&b)
	var h maphash.Hash
	h.Write(nil)
	for i, n := range names {
		_, _ = i, n
	}
	for k := range m {
		_ = k
	}
	for range ch {
	}
	for i := range 10 {
		_ = i
	}
	var j int
	for j = range names {
	}
	f := func(a, b int) int { c := a + b; return c }
	f(1, 2)
	undefined(1)
	_, _, _, _, _, _, _, _, _, _ = z, w, typed, q, o, ps, pps, mp, nested, anon
	_, _, _, _, _ = long, wide, pair, pair2, err
}
`

// hintedStd are files on disk that stand in for packages of Go's
// library whose dropped errors gopls lets pass, by import path.
var hintedStd = map[string]string{
	"fmt":          "package fmt\n\nfunc Println(a ...any) (n int, err error) { return 0, nil }\n\nfunc Errorf(format string, a ...any) error { return nil }\n\nfunc Fprintln(w any, a ...any) (n int, err error) { return 0, nil }\n",
	"bytes":        "package bytes\n\ntype Buffer struct{ b []byte }\n\nfunc (b *Buffer) WriteString(s string) (int, error) { return 0, nil }\n\nfunc (b *Buffer) Write(p []byte) (int, error) { return 0, nil }\n\nfunc (b *Buffer) Read(p []byte) (int, error) { return 0, nil }\n",
	"strings":      "package strings\n\ntype Builder struct{ b []byte }\n\nfunc (b *Builder) Write(p []byte) (int, error) { return 0, nil }\n\nfunc (b *Builder) Reset() {}\n\nfunc Of[T any](t T, n int) []T { return nil }\n",
	"io":           "package io\n\ntype Writer interface{ Write(p []byte) (int, error) }\n\ntype Reader interface{ Read(p []byte) (int, error) }\n\nfunc WriteString(w Writer, s string) (int, error) { return 0, nil }\n\nfunc ReadAll(r Reader) ([]byte, error) { return nil, nil }\n",
	"hash/maphash": "package maphash\n\ntype Hash struct{ n int }\n\nfunc (h *Hash) Write(b []byte) (int, error) { return 0, nil }\n",
}

// hintedStdPaths are the import paths of hintedStd in order.
var hintedStdPaths = []string{"bytes", "fmt", "hash/maphash", "io", "strings"}

// hintedPackages is what the go command lists in the folder defs with
// the packages of hintedStd, which the package def imports.
func hintedPackages() string {
	imports := `,"SFiles":["a.s"],"Imports":["` + strings.Join(hintedStdPaths, `","`) + `","example.com/defs/lib","unsafe"]`
	listed := defsPackage("", "def", []string{"d.go", "e.go"}, imports) + defsLibPkg + defsOthers
	for _, path := range hintedStdPaths {
		name := path[strings.LastIndex(path, "/")+1:]
		listed += `{"ImportPath":"` + path + `","Dir":"` + workspace + `/defs/std/` + path + `","Name":"` + name + `","GoFiles":["s.go"],"CompiledGoFiles":["s.go"],"Standard":true}` + "\n"
	}
	return listed
}

// hintKinds are the kinds of inlay hint, as the setting names them.
var hintKinds = []string{"assignVariableTypes", "constantValues", "parameterNames", "rangeVariableTypes", "compositeLiteralTypes", "compositeLiteralFields", "functionTypeParameters", "ignoredError"}

// hintOptions are settings with the kind of hint on alone, and the
// others off or misspelt when more is set.
func hintOptions(on string, more bool) string {
	hints := `"` + on + `":true`
	if more {
		for _, kind := range hintKinds {
			if kind != on {
				hints += `,"` + kind + `":false`
			}
		}
		hints += `,"` + strings.ToUpper(on[:1]) + on[1:] + `":true,"unknown":true`
	}
	return `"diagnosticsDelay":"1h","hints":{` + hints + `}`
}

// hintAt asks for the inlay hints of the file name in the range
// startLine:startCharacter-endLine:endCharacter.
func hintAt(id any, name, selection string) step {
	place := func(at string) string {
		line, character, _ := strings.Cut(at, ":")
		return `{"line":` + line + `,"character":` + character + `}`
	}
	start, end, _ := strings.Cut(selection, "-")
	return call(id, hintMethod, `{"textDocument":{"uri":"`+uriOf(name)+`"},"range":{"start":`+place(start)+`,"end":`+place(end)+`}}`)
}

// hintMethod names the random sessions that ask for inlay hints.
const hintMethod = "textDocument/inlayHint"

// hintRanges are requests for the hints of the file name with the
// text text: of all of it, of every other line, and of ranges that
// gopls reads oddly or that leave the file.
func hintRanges(id int, name, text string) []step {
	lines := strings.Count(text, "\n")
	steps := []step{hintAt(id, name, "0:0-0:0"), hintAt(id+1, name, fmt.Sprintf("0:0-%d:0", lines))}
	for line := 0; line < lines; line += 2 {
		steps = append(steps, hintAt(id+2+line, name, fmt.Sprintf("%d:0-%d:0", line, line+1)))
	}
	id += 2 + lines
	return append(steps,
		hintAt(id, name, "5:9-3:1"), hintAt(id+1, name, "9:3-9:9"), hintAt(id+2, name, "9:9-9:3"),
		hintAt(id+3, name, fmt.Sprintf("0:0-%d:0", lines+5)), hintAt(id+4, name, "0:0-0:400"),
		hintAt(id+5, name, "200:0-201:0"))
}

// hintedSeeds are sessions in which an editor asks for inlay hints, in
// five parts that each make a file under 1 MB: of two kinds each alone
// in the file of hintedText (parts 0 to 3), and in other files and
// kinds of file, with settings that turn every kind off or misspell
// it, and after changes (part 4).
func hintedSeeds(part int) [][]step {
	const e = "defs/e.go"
	packages := hintedPackages()
	var seeds [][]step
	if part < 4 {
		for _, kind := range hintKinds[2*part : 2*part+2] {
			steps := []step{opened(9, e, "go", 1, hintedText)}
			steps = append(steps, hintRanges(10, e, hintedText)...)
			seeds = append(seeds, defsWith(packages, hintOptions(kind, false), append(steps, call("s", "shutdown"))...))
		}
		return seeds
	}
	texts := []string{defsD, tokenedText, tokenedBroken, tokenedUnknown, implKinds, renameKinds, soughtText}
	for i, kind := range hintKinds {
		text := texts[i%len(texts)]
		steps := []step{opened(1, e, "go", 1, text)}
		steps = append(steps, hintAt(2, e, "0:0-0:0"), hintAt(3, "defs/d.go", "0:0-0:0"), hintAt(4, "defs/a.s", "0:0-0:0"),
			hintAt(5, "defs/lib/l.go", "0:0-0:0"), hintAt(6, "defs/f.txt", "0:0-0:0"), hintAt(7, "defs/in/in.go", "0:0-0:0"))
		seeds = append(seeds, defsWith(defsAll, hintOptions(kind, i%2 == 0), append(steps, call("s", "shutdown"))...))
	}
	for _, options := range []string{`"diagnosticsDelay":"1h"`, `"diagnosticsDelay":"1h","hints":{}`, `"diagnosticsDelay":"1h","hints":{"AssignVariableTypes":true,"parameterNames":false}`} {
		seeds = append(seeds, defsWith(packages, options, opened(9, e, "go", 1, hintedText), hintAt(10, e, "0:0-0:0"), hintAt(11, e, "200:0-201:0"), call("s", "shutdown")))
	}
	// A go.mod file that asks for other versions than the build
	// selects: one module each, as gopls takes the modules from a Go
	// map. The package def imports the module's package, as gopls keeps
	// only the packages that the listed ones import.
	const mod = "defs/go.mod"
	modText := "module example.com/defs\n\ngo 1.27\n\nrequire (\n\tfar.example v1.0.0\n\tnear.example v1.1.0 // indirect\n\tsame.example v1.0.0\n)\n\nreplace near.example => near.example v1.1.5\n\nreplace same.example v1.0.0 => ./same\n"
	dep := func(path, module string) string {
		return `{"ImportPath":"` + path + `","Dir":"` + workspace + `/defs/in","Name":"in","GoFiles":["in.go"],"CompiledGoFiles":["in.go"],"DepOnly":true,"Module":` + module + `}` + "\n"
	}
	for _, listed := range []string{
		dep("far.example", `{"Path":"far.example","Version":"v1.2.0","Dir":"`+workspace+`/defs/in"}`),
		dep("near.example", `{"Path":"near.example","Version":"v1.1.0","Replace":{"Path":"near.example","Version":"v1.3.0","Dir":"`+workspace+`/defs/in"},"Dir":"`+workspace+`/defs/in"}`),
		dep("same.example", `{"Path":"same.example","Version":"v1.0.0","Replace":{"Path":"./same","Dir":"`+workspace+`/defs/in"},"Dir":"`+workspace+`/defs/in"}`),
	} {
		path := listed[len(`{"ImportPath":"`):strings.Index(listed, `","Dir"`)]
		root := defsPackage("", "def", []string{"d.go", "e.go"}, `,"SFiles":["a.s"],"Imports":["example.com/defs/lib","`+path+`","unsafe"]`)
		seeds = append(seeds, defsWith(root+defsLibPkg+defsOthers+listed, hintOptions("parameterNames", false),
			hintAt(1, mod, "0:0-0:0"), opened(2, mod, "go.mod", 1, modText), hintAt(3, mod, "0:0-0:0"),
			edited(4, mod, 2, whole("module example.com/defs\n\nrequire (\n")), hintAt(5, mod, "0:0-0:0"), call("s", "shutdown")))
	}
	// Ranges inside every other line, which start the walk below a
	// declaration, at a spec whose parent says whether it declares
	// variables. More asks would pass the 30 s after which gopls logs
	// its background refresh of the imports cache.
	for i, kind := range []string{"assignVariableTypes", "assignVariableTypes", "constantValues"} {
		steps := []step{opened(9, e, "go", 1, hintedText)}
		for line := i % 2; line < strings.Count(hintedText, "\n"); line += 2 {
			steps = append(steps, hintAt(10+line, e, fmt.Sprintf("%d:5-%d:7", line, line)))
		}
		seeds = append(seeds, defsWith(packages, hintOptions(kind, false), append(steps, call("s", "shutdown"))...))
	}
	changed := strings.Replace(hintedText, "x := 1", "x := 1.5", 1)
	seeds = append(seeds, defsWith(packages, hintOptions("assignVariableTypes", false),
		hintAt(1, e, "0:0-0:0"), opened(2, e, "go", 1, hintedText), hintAt(3, e, "0:0-0:0"),
		edited(4, e, 2, whole(changed)), hintAt(5, e, "0:0-0:0"), shut(6, e), hintAt(7, e, "0:0-0:0"), call("s", "shutdown")))
	return seeds
}

// hintSettings are random settings with one kind of hint on.
func hintSettings(rng *rand.Rand) string {
	return hintOptions(pick(rng, hintKinds), rng.Intn(3) == 0)
}
