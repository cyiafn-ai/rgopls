package main

import (
	"fmt"
	"math/rand"
	"os"
	"path/filepath"
	"strings"
)

// The files of the folder refs on disk: a library, a test inside it
// and one outside it, a package between the library and the root
// package, the root package of two files, and beside the folder a
// package of another module that the workspace only imports. No
// file declares a method: references to methods are not built.
const (
	refsLib = `// Package lib is a library.
package lib

// Named has a name.
type Named struct {
	Name   string
	Age    int
	hidden int
}

// Pair holds two.
type Pair struct{ Left, Right Named }

type inner struct{ Deep int }

// Sized has a field that is named as the constant below.
type Sized struct{ Limit int }

// Count counts.
var Count, Other = 1, 2

// Wrapped has a type that has no name outside.
var Wrapped inner

// Ünique follows a character of two UTF-16 units.
var /*😀*/ Ünique = len("é")

// Limit is a constant.
const Limit = 10

// New makes one.
func New(name string) *Named { return &Named{Name: name, hidden: Limit} }

func helper() int { return Count + Wrapped.Deep + local(Other) }

func local(n int) int {
	n += n
	return n + New("l").hidden + Ünique
}
`
	refsLibTest = `package lib

var testOnly = helper() + Count

// TestNew is no test.
func TestNew() *Named { return New("t") }

var again = testOnly + TestNew().Age
`
	refsOuterTest = `package lib_test

import (
	"example.com/refs/lib"
	"example.com/refs/mid"
)

// Named is a name of the test.
var Named = lib.New("x").Name + mid.Middle.Name

var count = lib.Count + lib.Limit + lib.TestNew().Age
`
	refsMid = `// Package mid is between.
package mid

import (
	"example.com/refs/lib"
	"far.example"
)

// Middle is a value of the library.
var Middle = lib.Named{Name: "m", Age: lib.Limit}

// Both is a pair.
var Both lib.Pair

// Alias is the type of the library by another name.
type Alias = lib.Named

// Holder embeds.
type Holder struct {
	lib.Named
	Extra int
}

// Count is not the library's.
var Count = lib.Count + 1

// Size reads the field that is named as a constant, twice.
var Size = lib.Sized{Limit: lib.Limit}.Limit + lib.Sized{}.Limit

// Box has that field.
var Box lib.Sized

func use() int {
	return Middle.Age + Both.Left.Age + lib.Count + lib.Wrapped.Deep + out.V + /*😀*/ lib.Ünique
}
`
	refsFar = `// Package out is outside the workspace.
package out

import "example.com/refs/lib"

// V is a value.
var V = lib.Count + lib.Limit

// W uses V.
var W = V + V
`
	refsR = `// Package ref refers.
package ref

import (
	"unsafe"

	"example.com/refs/mid"
)

// T embeds.
type T struct {
	mid.Holder
	*E
	N, M int
}

// E is embedded.
type E struct{ X int }

func far() string {
	h := mid.Holder{}
	h.Extra++
	return mid.Middle.Name + mid.Both.Right.Name + h.Name + h.Named.Name
}

func locals(v any, n int) int {
	total := n
outer:
	for i := 0; i < n; i++ {
		if i > total {
			break outer
		}
		total += i
	}
	switch x := v.(type) {
	case int:
		total += x
	case T:
		total += x.N + x.X + x.E.X
	case nil:
		_ = x
	}
	type point struct{ x, y int }
	p := point{x: 1}
	f := func(n int) int { return n + total + p.x + p.y }
	return f(total) + len("x") + int(unsafe.Sizeof(total))
}

var (
	t   = T{N: 1, E: &E{X: 2}}
	u   = t.X + t.E.X + t.N + undefined + inS
	ptr *T
	e   error
)

// Pi is about three.
const Pi = 3

var area = Pi * Pi
`
	refsS = `package ref

import (
	_ "example.com/refs/lib"
	two "example.com/refs/lib"
	. "example.com/refs/mid"
	away "far.example"
)

var inS = two.Count + two.Limit + Middle.Age + int(Pi) + away.V

var named two.Named

var alias, é = Alias{Name: "a"}, "😀" + named.Name

var both = two.Count + Count
`
	refsTop = `// Package top sees the library only through the package between.
package top

import "example.com/refs/mid"

// Sum reads fields of the library.
var Sum = mid.Middle.Age + mid.Size + len(mid.Both.Left.Name) + mid.Box.Limit
`
	// A package the checker of rgopls declines, which the go command
	// lists in no session here: a test of rgopls lists it in place
	// of another, to see that a package is not checked when no file
	// of it holds the name asked about. It holds no name that
	// another file of the folder declares.
	refsGen = `// Package gen has a type parameter.
package gen

// Same gives back what it gets.
func Same[T any](x T) T { return x }
`
	// A type with a parameter that takes its type arguments, and a
	// package that reads a field of two of its instances. The go
	// command lists them in one session.
	refsBox = `// Package box holds a type with a parameter.
package box

// Box holds one value.
type Box[T any] struct{ V T }

// B is a box of a number.
var B Box[int]

var n = B.V + Box[int]{V: 1}.V + len(Box[string]{V: "s"}.V)
`
	refsBoxUse = `// Package use reads the box.
package use

import "example.com/refs/box"

// N reads the field of two instances.
var N = box.B.V + len(box.Box[string]{V: "u"}.V)
`
	// What an editor has of the files: one that does not parse, one
	// that uses the library otherwise, and a library without the
	// names the others use.
	refsBad   = "package ref\n\nfunc broken( {\n\tvar x int\n\treturn x\n}\n\nvar inS = area +\n"
	refsOther = "package ref\n\nimport \"example.com/refs/lib\"\n\nvar inS = lib.Count + lib.Other + len(lib.New(\"s\").Name)\n"
	// An import whose path Go refuses, and a type switch without a
	// clause, whose name is no variable.
	refsOdd     = "package ref\n\nimport \"ex}ample.com/refs/lib\"\n\nfunc odd(v any) {\n\tswitch w := v.(type) {\n\t}\n}\n"
	refsLibLess = "// Package lib has less.\npackage lib\n\n// Named has a name.\ntype Named struct{ Name string }\n\n// Count counts.\nvar Count = 1\n\nvar extra = Count\n"
)

// refsFiles are the files of the folders refs and far, by their
// names below the workspace.
func refsFiles() map[string]string {
	return map[string]string{
		"refs/go.mod":           "module example.com/refs\n\ngo 1.27\n",
		"refs/r.go":             refsR,
		"refs/s.go":             refsS,
		"refs/lib/l.go":         refsLib,
		"refs/lib/l_test.go":    refsLibTest,
		"refs/lib/x_test.go":    refsOuterTest,
		"refs/mid/m.go":         refsMid,
		"refs/top/t.go":         refsTop,
		"refs/gen/g.go":         refsGen,
		"refs/box/b.go":         refsBox,
		"refs/box/use/u.go":     refsBoxUse,
		"refs/in/in.go":         defsIn,
		"refs/f.txt":            "text\n",
		"refs/unsafe/unsafe.go": defsUnsafe,
		"far/go.mod":            "module far.example\n\ngo 1.27\n",
		"far/o.go":              refsFar,
	}
}

// writeRefsFiles writes the files of refsFiles below dir, for the
// tests that read them there.
func writeRefsFiles(dir string) {
	files := refsFiles()
	for name, text := range movesFiles() {
		files[name] = text
	}
	for name, text := range files {
		path := filepath.Join(dir, filepath.FromSlash(name))
		if strings.HasSuffix(name, "/") {
			if err := os.MkdirAll(path, 0o755); err != nil {
				panic(err)
			}
			continue
		}
		if err := os.MkdirAll(filepath.Dir(path), 0o755); err != nil {
			panic(err)
		}
		if err := os.WriteFile(path, []byte(text), 0o644); err != nil {
			panic(err)
		}
	}
}

// refsPackage is a package of the module of the folder refs as the go
// command lists it: its path below the module, what the command
// calls it beyond its path, its name, its files and what else the
// command says of it.
func refsPackage(path, variant, name string, files []string, more string) string {
	importPath, dir := "example.com/refs", workspace+"/refs"
	if path != "" {
		importPath, dir = importPath+"/"+path, dir+"/"+path
	}
	if name == "lib_test" {
		importPath += "_test"
	}
	list := `["` + strings.Join(files, `","`) + `"]`
	module := `"Module":{"Path":"example.com/refs","Main":true,"Dir":"` + workspace + `/refs","GoMod":"` + workspace + `/refs/go.mod","GoVersion":"1.27"}`
	return `{"ImportPath":"` + importPath + variant + `","Dir":"` + dir + `","Name":"` + name + `","GoFiles":` + list + `,"CompiledGoFiles":` + list + `,` + module + more + `}` + "\n"
}

// What the go command lists in the folder refs.
const (
	refsLibPath = "example.com/refs/lib"
	refsMidPath = "example.com/refs/mid"
	// What the command calls a package made for the test of the
	// library, beyond its path.
	refsForTest = " [example.com/refs/lib.test]"
)

var (
	refsUnsafe = `{"ImportPath":"unsafe","Dir":"` + workspace + `/refs/unsafe","Name":"unsafe","GoFiles":["unsafe.go"],"CompiledGoFiles":["unsafe.go"],"Standard":true}` + "\n"
	refsLibPkg = refsPackage("lib", "", "lib", []string{"l.go"}, "")
	refsFarPkg = `{"ImportPath":"far.example","Dir":"` + workspace + `/far","Name":"out","GoFiles":["o.go"],"CompiledGoFiles":["o.go"],` +
		`"Module":{"Path":"far.example","Version":"v1.0.0","Dir":"` + workspace + `/far","GoMod":"` + workspace + `/far/go.mod","GoVersion":"1.27"},"Imports":["` + refsLibPath + `"]}` + "\n"
	refsMidPkg = refsPackage("mid", "", "mid", []string{"m.go"}, `,"Imports":["`+refsLibPath+`","far.example"]`)
	refsRoot   = refsPackage("", "", "ref", []string{"r.go", "s.go"}, `,"Imports":["`+refsLibPath+`","`+refsMidPath+`","far.example","unsafe"]`)
	refsTopPkg = refsPackage("top", "", "top", []string{"t.go"}, `,"Imports":["`+refsMidPath+`"]`)
	refsAll    = refsUnsafe + refsLibPkg + refsFarPkg + refsMidPkg + refsTopPkg + refsRoot
)

// refsTested is what the go command lists with the tests of the
// library: the library with its test file, the test outside it, and
// the package between as the test sees it, which imports the library
// with its test file.
func refsTested() string {
	forTest := `,"ForTest":"` + refsLibPath + `"`
	mapped := `"ImportMap":{"` + refsLibPath + `":"` + refsLibPath + refsForTest + `"`
	inner := refsPackage("lib", refsForTest, "lib", []string{"l.go", "l_test.go"}, forTest)
	between := refsPackage("mid", refsForTest, "mid", []string{"m.go"},
		forTest+`,"Imports":["`+refsLibPath+refsForTest+`","far.example"],`+mapped+`}`)
	outer := refsPackage("lib", refsForTest, "lib_test", []string{"x_test.go"},
		forTest+`,"Imports":["`+refsLibPath+refsForTest+`","`+refsMidPath+refsForTest+`"],`+
			mapped+`,"`+refsMidPath+`":"`+refsMidPath+refsForTest+`"}`)
	return refsAll + inner + between + outer
}

// refsBoxed is what the go command lists with the package of the
// type with a parameter and the package that uses it.
func refsBoxed() string {
	box := refsPackage("box", "", "box", []string{"b.go"}, "")
	use := refsPackage("box/use", "", "use", []string{"u.go"}, `,"Imports":["example.com/refs/box"]`)
	return refsAll + box + use
}

// refsWith is a session in the folder refs with a go command that
// lists packages, the settings options and plain capabilities.
func refsWith(packages, options string, steps ...step) []step {
	session := viewed([]string{"refs"}, options, `"capabilities":{}`, steps...)
	session[0] = tool(typedLists(packages))
	return session
}

// referencesAt asks for the references to what the file name has at
// the place at, line:character, with the declarations or without.
// A selection is the range of placeAsk.
func referencesAt(id any, name, at string, declarations bool, selection ...string) step {
	context := fmt.Sprintf(`,"context":{"includeDeclaration":%t}`, declarations)
	return placeAsk("textDocument/references", id, name, at, context, selection...)
}

// referencedTokens are requests for the references at the start of
// every token of text, the text of the file name, and at the end of
// every second name, numbered from id.
func referencedTokens(id int, name, text string, declarations bool) []step {
	return tokenAsks(id, text, true, func(id int, at string) step {
		return referencesAt(id, name, at, declarations)
	})
}

// referencedAsks are requests for the references at n places of the
// file name with the text text that an editor may ask about,
// numbered from id.
func referencedAsks(rng *rand.Rand, id int, name, text string, n int) []step {
	var steps []step
	for i, at := range highlightSelections(rng, text, n) {
		start := fmt.Sprintf("%d:%d", at.Start.Line, at.Start.Character)
		declarations := rng.Intn(3) > 0
		if at.Start == at.End {
			steps = append(steps, referencesAt(id+i, name, start, declarations))
		} else {
			steps = append(steps, referencesAt(id+i, name, start, declarations, spanned(at)))
		}
	}
	return steps
}

// inHundreds are the sessions made of first, at most a hundred of
// the steps asks, and a shutdown: a session ends well before gopls
// refreshes its cache of imports in the background, 30 seconds in,
// which it logs.
func inHundreds(session func(steps ...step) []step, first []step, asks []step) [][]step {
	var sessions [][]step
	for len(asks) > 0 {
		n := min(len(asks), 100)
		steps := append(append([]step{}, first...), asks[:n]...)
		sessions = append(sessions, session(append(steps, call("s", "shutdown"))...))
		asks = asks[n:]
	}
	return sessions
}

// referencedSeeds are sessions in which an editor asks for
// references: in every state of the session, of files on disk and
// open, to names of every kind in their package, in the packages
// that import it and in those further off, with the declarations and
// without, to a package by its name and by an import, with the tests
// of a package listed, with a range, at places outside the file, of
// files of other kinds and files without a package, in broken files,
// and right after a change. Assembly, template and go.mod files and
// methods are left out: their references are not built.
func referencedSeeds() [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const r, s, l, m, o = "refs/r.go", "refs/s.go", "refs/lib/l.go", "refs/mid/m.go", "far/o.go"
	const inner, outer = "refs/lib/l_test.go", "refs/lib/x_test.go"
	const box, boxUse = "refs/box/b.go", "refs/box/use/u.go"
	plain := func(steps ...step) []step { return refsWith(refsAll, never, steps...) }
	tested := func(steps ...step) []step { return refsWith(refsTested(), never, steps...) }
	// Asks about the file name, whose text is text, at off bytes
	// into needle, with the declarations, and bare without them.
	ask := func(id any, name, text, needle string, off int) step {
		return referencesAt(id, name, placeOf(text, needle, off), true)
	}
	bare := func(id any, name, text, needle string, off int) step {
		return referencesAt(id, name, placeOf(text, needle, off), false)
	}
	count := placeOf(refsLib, "Count, Other", 2)
	at := func(off int) string { return placeOf(refsLib, "Count, Other", 2+off) }
	span := func(from, to int) string { return at(from) + "-" + at(to) }
	line, _, _ := strings.Cut(count, ":")
	uri := `{"textDocument":{"uri":"` + uriOf(l) + `"}`
	gone := "// Package lib lost a name.\npackage lib\n\n// Named has a name.\ntype Named struct{ Name, Age string }\n\nvar Limit, Wrapped, Ünique = 1, struct{ Deep int }{}, 2\n\nfunc New(string) *Named { return nil }\n"
	seeds := [][]step{
		// Without a view there is nothing to ask, in every state.
		{referencesAt("a", l, count, true), initialize, referencesAt("b", l, count, true), initialized, referencesAt("c", l, count, false),
			opened(3, l, "go", 1, refsLib), referencesAt("d", l, count, true), shutdown, referencesAt("e", l, count, true)},
		// Files on disk: a variable from its declaration and from a
		// use in another package, with the declaration and without,
		// a field that packages further off use, a name no other
		// package sees, the name of an import and its path, a name
		// of the package beside the folder, a built-in, a name of
		// package unsafe, a keyword, a comment, and after the
		// shutdown.
		plain(referencesAt(1, l, count, true), referencesAt(2, l, count, false), ask(3, m, refsMid, "lib.Count", 4),
			bare(4, m, refsMid, "lib.Count", 4), ask(5, l, refsLib, "Name   string", 0), ask(6, l, refsLib, "helper()", 0),
			ask(7, m, refsMid, "lib.Count", 0), ask(8, m, refsMid, "\"example.com/refs/lib\"", 3), ask(9, s, refsS, "two \"", 0),
			ask(10, s, refsS, "away.V", 5), ask(11, o, refsFar, "V = lib", 0), ask(12, r, refsR, "len(\"x\")", 0),
			ask(13, r, refsR, "unsafe.Sizeof", 7), ask(14, r, refsR, "func far", 0), ask(15, r, refsR, "// T embeds", 4),
			ask(16, r, refsR, "undefined", 0), ask(17, r, refsR, "e   error", 6),
			// A name nothing uses, without its declaration; fields
			// that a package reads which does not import the
			// library; a field and a constant of one name; a name
			// that two packages have; the path of a named import.
			bare(19, r, refsR, "ptr *T", 0), ask(20, l, refsLib, "Age    int", 0), ask(21, l, refsLib, "Limit int }", 0),
			ask(22, l, refsLib, "Limit = 10", 0), ask(23, m, refsMid, "Count = lib", 0), ask(24, l, refsLib, "Left, Right", 0),
			ask(25, s, refsS, "two \"", 6), ask(26, "refs/top/t.go", refsTop, "Size +", 0), stop, referencesAt(18, l, count, true)),
		// A package by its name: the imports of the packages of the
		// workspace that import it and the clauses of its files, of
		// a package nothing imports, and of the package beside the
		// folder.
		plain(ask(1, l, refsLib, "package lib", 9), bare(2, l, refsLib, "package lib", 9), ask(3, r, refsR, "package ref", 9),
			ask(4, s, refsS, "package ref", 11), ask(5, m, refsMid, "package mid", 8), ask(6, o, refsFar, "package out", 9),
			ask(7, l, refsLib, "package lib", 0), ask(8, l, refsLib, "package lib", 7), stop),
		// The tests of the library listed: a name that the test
		// inside the library, the test outside it and the package
		// between use, a name of the test file, a name only the test
		// outside sees, and the package by its name from each file.
		tested(referencesAt(1, l, count, true), ask(2, inner, refsLibTest, "helper()", 0), ask(3, l, refsLib, "helper()", 0),
			ask(4, inner, refsLibTest, "testOnly", 0), ask(5, inner, refsLibTest, "TestNew()", 0), ask(6, outer, refsOuterTest, "TestNew", 0),
			ask(7, outer, refsOuterTest, "Named =", 0), ask(8, outer, refsOuterTest, ".Name +", 1), ask(9, l, refsLib, "Age ", 0),
			ask(10, inner, refsLibTest, "package lib", 9), ask(11, outer, refsOuterTest, "package lib_test", 9),
			ask(12, l, refsLib, "package lib", 9), ask(13, m, refsMid, "package mid", 9), ask(14, m, refsMid, "Middle =", 0),
			ask(15, outer, refsOuterTest, "\"example.com/refs/mid\"", 3), bare(16, inner, refsLibTest, "Count", 0),
			// The test outside the library has no package under
			// test to ask about, so gopls does not ask for the
			// packages that the close made stale.
			opened(20, s, "go", 1, refsOther), shut(21, s), ask(22, outer, refsOuterTest, "package lib_test", 9), stop),
		// The range: all zero, around the position, the position at
		// its ends and outside it, a range that ends before it
		// starts, one that reaches past the file, and none at all.
		plain(opened(1, l, "go", 1, refsLib),
			referencesAt(2, l, count, true, "0:0-0:0"), referencesAt(3, l, count, true, span(0, 1)), referencesAt(4, l, count, true, span(0, 0)),
			referencesAt(5, l, at(1), true, span(0, 1)), referencesAt(6, l, at(2), true, span(0, 1)), referencesAt(7, l, at(-1), true, span(0, 1)),
			referencesAt(8, l, count, true, span(1, 0)), referencesAt(9, l, count, true, count+"-400:0"), referencesAt(10, l, count, true, span(-2, 5)),
			call(11, "textDocument/references", uri+`}`),
			call(12, "textDocument/references", uri+`,"position":{"line":`+line+`,"character":5}}`),
			call(13, "textDocument/references", uri+`,"position":{"line":`+line+`,"character":5},"context":null,"range":null}`),
			call(14, "textDocument/references", uri+`,"position":{"line":`+line+`,"character":5},"context":{}}`),
			referencesAt(15, l, "1:9", true, "1:8-1:11"), referencesAt(16, l, "1:9", true, "1:7-1:11"), referencesAt(17, l, "1:9", true, "1:8-1:12"), stop),
		// Places that are not in the file.
		plain(referencesAt(1, l, "400:0", true), referencesAt(2, l, "1:200", true), referencesAt(3, l, "41:0", true),
			referencesAt(4, l, "42:0", true), referencesAt(5, l, "1:8", true, "1:8-1:200"), stop),
		// Files of other kinds, files that are not there, and files
		// no package has: on disk, open, asked about twice, by the
		// name of the package and by another name.
		plain(referencesAt(1, "refs/f.txt", "0:0", true), referencesAt(2, "refs", "0:0", true),
			referencesAt(3, "refs/none.go", "0:0", true), referencesAt(4, "refs/none.go", "0:0", true),
			referencesAt(5, "refs/in/in.go", "3:4", true), referencesAt(6, "refs/in/in.go", "0:9", true),
			opened(7, "refs/q.go", "go", 1, defsIn), referencesAt(8, "refs/q.go", "3:4", true),
			referencesAt(9, "refs/q.go", "0:9", true), referencesAt(10, "b.go", "0:0", true),
			referencesAt(11, "refs/lib/../r.go", "1:9", true), referencesAt(12, "refs/lib/../r.go", "11:6", true), stop),
		// What the editor calls an open file counts before its name.
		plain(opened(1, l, "plaintext", 1, refsLib), referencesAt(2, l, count, true),
			opened(3, "refs/f.txt", "go", 1, defsIn), referencesAt(4, "refs/f.txt", "3:4", true), stop),
		// Files that do not parse, and the other file of the package.
		plain(opened(1, s, "go", 1, refsBad), ask(2, s, refsBad, "return x", 7), ask(3, s, refsBad, "var x", 4),
			ask(4, s, refsBad, "area +", 0), ask(5, r, refsR, "area =", 0), ask(6, r, refsR, "+ inS", 2),
			ask(7, s, refsBad, "broken", 0), ask(8, s, refsBad, "package ref", 9), ask(9, r, refsR, "Pi = 3", 0),
			// An import that declares no name, and the name of a
			// type switch without a clause.
			edited(10, s, 2, whole(refsOdd)), ask(11, s, refsOdd, "ex}ample", 3), ask(12, s, refsOdd, "w := v", 0),
			ask(13, s, refsOdd, "v.(type)", 0), stop),
		// Right after a change: to the file with the declaration,
		// to a file with uses, to the library whose names the others
		// then lack, and after the files are closed again.
		plain(opened(1, s, "go", 1, refsS), ask(2, r, refsR, "+ inS", 2),
			edited(3, s, 2, whole(refsOther)), ask(4, r, refsR, "+ inS", 2), referencesAt(5, l, count, true),
			ask(6, s, refsOther, "lib.Other", 4), ask(7, l, refsLib, "package lib", 9),
			opened(8, l, "go", 1, refsLibLess), ask(9, l, refsLibLess, "Count = 1", 0), ask(10, l, refsLibLess, "Name string", 0),
			ask(11, m, refsMid, "lib.Limit", 4), ask(12, m, refsMid, "lib.Count", 4),
			edited(13, l, 2, whole(gone)), ask(14, m, refsMid, "lib.Count", 4), ask(15, m, refsMid, "Age: lib", 0),
			ask(16, s, refsOther, "lib.Count", 4), shut(17, l), shut(18, s),
			// A name no other package sees is found without the
			// stale packages; one they see waits for them, and so
			// does a package asked about by its name.
			ask(30, l, refsLib, "hidden int", 0), referencesAt(19, l, count, true), ask(20, r, refsR, "+ inS", 2),
			opened(21, s, "go", 1, refsOther), ask(22, l, refsLib, "package lib", 9),
			shut(23, s), ask(24, l, refsLib, "package lib", 9), stop),
		// A field of a type with a parameter, from its declaration
		// and from uses through two instances in its package and in
		// another, the type, its parameter and a variable of an
		// instance.
		refsWith(refsBoxed(), never, ask(1, box, refsBox, "V T", 0), ask(2, box, refsBox, "B.V + Box", 2),
			ask(3, boxUse, refsBoxUse, ".V + len", 1), ask(4, boxUse, refsBoxUse, "V: \"u\"", 0), ask(5, box, refsBox, "Box[T", 0),
			ask(6, box, refsBox, "T any", 0), ask(7, boxUse, refsBoxUse, "box.B", 4), ask(8, boxUse, refsBoxUse, "box.Box", 4), stop),
	}
	return seeds
}

// referencedTokenSeeds are sessions in which an editor asks for the
// references at every token of files of the folder refs, with the
// tests of the library listed: with library false the files of the
// packages that use the library, and with library true those of the
// library, of its tests and of the package between, and those of
// the library once more without the declarations. They are two
// groups of their own because a file of seeds stays under a megabyte.
func referencedTokenSeeds(library bool) [][]step {
	const r, s, t, o = "refs/r.go", "refs/s.go", "refs/top/t.go", "far/o.go"
	const l, m, inner, outer = "refs/lib/l.go", "refs/mid/m.go", "refs/lib/l_test.go", "refs/lib/x_test.go"
	tested := func(steps ...step) []step { return refsWith(refsTested(), `"diagnosticsDelay":"1h"`, steps...) }
	first := []step{opened(1, r, "go", 1, refsR)}
	files := [][2]string{{r, refsR}, {s, refsS}, {t, refsTop}, {o, refsFar}}
	if library {
		files = [][2]string{{l, refsLib}, {m, refsMid}, {inner, refsLibTest}, {outer, refsOuterTest}}
	}
	var asks []step
	for _, file := range files {
		asks = append(asks, referencedTokens(2+len(asks), file[0], file[1], true)...)
	}
	if library {
		asks = append(asks, referencedTokens(2+len(asks), l, refsLib, false)...)
	}
	return inHundreds(tested, first, asks)
}

// referencedSession is a session built at random in the folder refs:
// an editor opens, changes and closes the files of packages that the
// go command lists, and asks for references between.
func referencedSession(rng *rand.Rand) []step {
	packages := refsAll
	if rng.Intn(2) == 0 {
		packages = refsTested()
	}
	steps := refsWith(packages, `"diagnosticsDelay":"1h"`)
	names := []string{"refs/r.go", "refs/s.go", "refs/lib/l.go", "refs/lib/l.go", "refs/mid/m.go", "refs/top/t.go", "far/o.go", "refs/lib/l_test.go", "refs/lib/x_test.go", "refs/q.go"}
	onDisk := refsFiles()
	texts := map[string][]string{
		"refs/r.go":          {refsR, refsR, refsBad},
		"refs/s.go":          {refsS, refsS, refsOther, refsBad, refsOdd},
		"refs/lib/l.go":      {refsLib, refsLib, refsLibLess},
		"refs/mid/m.go":      {refsMid},
		"refs/top/t.go":      {refsTop},
		"far/o.go":           {refsFar},
		"refs/lib/l_test.go": {refsLibTest},
		"refs/lib/x_test.go": {refsOuterTest},
		"refs/q.go":          {refsOther, defsIn},
	}
	version := map[string]int{}
	now := map[string]string{}
	id := 10
	for n := 2 + rng.Intn(7); n > 0; n-- {
		id += 10
		name := pick(rng, names)
		switch roll := rng.Intn(10); {
		case roll < 5:
			has, open := now[name]
			if !open {
				has = onDisk[name]
			}
			steps = append(steps, referencedAsks(rng, id, name, has, 1+rng.Intn(3))...)
		case version[name] == 0 || roll < 6:
			version[name], now[name] = 1, typedMutated(rng, pick(rng, texts[name]), rng.Intn(3))
			steps = append(steps, opened(id, name, "go", 1, now[name]))
		case roll < 9:
			version[name]++
			now[name] = typedMutated(rng, pick(rng, texts[name]), rng.Intn(3))
			steps = append(steps, edited(id, name, version[name], whole(now[name])))
		default:
			version[name] = 0
			delete(now, name)
			steps = append(steps, shut(id, name))
		}
	}
	if rng.Intn(3) > 0 {
		steps = append(steps, call("s", "shutdown"))
	}
	return steps
}

// referencedMethodSeeds are sessions in which an editor asks for
// references, with the declarations, at every token of a file with
// interfaces and the types and methods behind them in the folder
// defs; or, with library false and true, at every token of
// implAcross and of implLib, whose methods correspond through
// interfaces of the other package. Each is a group of its own,
// because a file of seeds stays under a megabyte.
func referencedMethodSeeds(across, library bool) [][]step {
	const e, l = "defs/e.go", "defs/lib/l.go"
	session := func(steps ...step) []step { return defsWith(defsAll, `"diagnosticsDelay":"1h"`, steps...) }
	tokens := func(id int, name, text string) []step {
		return tokenAsks(id, text, true, func(id int, at string) step { return referencesAt(id, name, at, true) })
	}
	if across {
		opens := []step{opened(1, e, "go", 1, implAcross), opened(2, l, "go", 1, implLib)}
		if library {
			return inHundreds(session, opens, tokens(3, l, implLib))
		}
		return inHundreds(session, opens, tokens(3, e, implAcross))
	}
	seeds := inHundreds(session, []step{opened(1, e, "go", 1, implKinds)}, tokens(2, e, implKinds))
	// The test variant of the package, which has the types twice.
	at := func(needle string, off int) string { return placeOf(implKinds, needle, off) }
	tested := defsWith(defsTested(), `"diagnosticsDelay":"1h"`, opened(1, e, "go", 1, implKinds),
		referencesAt(2, e, at("Hello() string", 0), true), referencesAt(3, e, at("Area() int\n\tPerimeter", 0), false),
		referencesAt(4, e, at("Error() string", 0), true), referencesAt(5, "defs/d.go", placeOf(defsD, "Method(n", 0), true),
		call("s", "shutdown"))
	return append(seeds, tested)
}
