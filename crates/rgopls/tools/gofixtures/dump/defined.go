package main

import (
	"fmt"
	"go/scanner"
	"go/token"
	"math/rand"
	"strings"

	"golang.org/x/tools/gopls/internal/protocol"
)

// The files of the folder defs on disk: a package of two files and an
// assembly file that imports a library and unsafe, the library, and
// files that stand in for Go's builtin and unsafe packages. No
// comment has square brackets, no line is a linkname or embed
// directive: gopls reads those too, and that is not built. The texts
// after them are what an editor has of a file.
const (
	defsD = `package def

import (
	"unsafe"

	lib "example.com/defs/lib"
	two "example.com/defs/lib"
)

// T embeds.
type T struct {
	lib.Named
	*E
	N, M int
	f    func(int) error
}

// E is embedded.
type E struct{ X int }

type (
	Alias = T
	Num   int
)

// Method is a method.
func (t *T) Method(n int) (res int, err error) {
	if n > 0 {
		return t.N + n, nil
	}
	return
}

func sum(xs ...int) (total int) {
	for i, x := range xs {
		if x < 0 {
			continue
		}
		if i > 10 {
			break
		}
		total += x
	}
	return total
}

func flow(n int, v any) string {
outer:
	for {
		switch n {
		case 1:
			break
		case 2:
			break outer
		case 3:
			continue outer
		default:
			goto done
		}
		select {
		default:
			break
		}
	}
done:
	switch x := v.(type) {
	case int, string:
		_ = x
		break
	case T:
		return x.Name + x.Hello()
	case nil:
	}
	f := func() int {
		return len("x")
	}
	goto missing
	return two.New("a").Hello() + string(rune(f())) + lib.Named{Name: "b"}.Name
}

func bare() {
	return
	break
	continue lost
}

var (
	p    = unsafe.Pointer(nil)
	size = unsafe.Sizeof(Num(0))
	e    error
	msg  = e.Error()
	ok   = true && false
	c    = cap(make([]int, 0, iota))
	t    = T{N: 1, E: &E{X: 2}}
	u    = t.X + t.E.X + t.N + int(Pi) + undefined + inE
	lit  = &Alias{}
	ptr  *T
	fn   = (*T).Method
	l    = lib.Count + two.Other
)

// Pi is about three.
const Pi = 3.14

// asm is in assembly.
func asm(x int) int

func noasm()
`
	defsE   = "// Package def is documented in this file.\npackage def\n\nvar inE = len(msg) + int(size)\n"
	defsLib = "// Package lib is a library.\npackage lib\n\n// Named has a name.\ntype Named struct{ Name string }\n\n// Hello greets.\nfunc (n Named) Hello() string { return \"hello \" + n.Name }\n\n// Count counts.\nvar Count, é, /*\U0001F600*/ Other = 1, \"\", 2\n\n// New makes one.\nfunc New(name string) *Named { return &Named{Name: name} }\n"
	defsAsm = "#include \"textflag.h\"\n\n// é TEXT 1·asm<A>(SB) and ·asm(SB)\nTEXT ·asm(SB), NOSPLIT, $0-16\n\tRET\n"
	// The names a file of the package asks about, but for rune.
	defsBuiltin = "// Package builtin stands in for Go's.\npackage builtin\n\ntype Type int\n\ntype int int\n\ntype string string\n\ntype error interface {\n\tError() string\n}\n\nconst (\n\ttrue  = 0 == 0\n\tfalse = 0 != 0\n)\n\nconst iota = 0\n\nvar nil Type\n\nfunc len(v Type) int\n\nfunc cap(v Type) int\n\nfunc make(t Type, size ...int) Type\n\ntype any = interface{}\n"
	defsUnsafe  = "package unsafe\n\ntype ArbitraryType int\n\ntype Pointer *ArbitraryType\n\nfunc Sizeof(x ArbitraryType) uintptr\n"
	defsIn      = "package in\n\n// V is a value.\nvar V = 1\n"
	defsTest    = "package def\n\nfunc TestSum() int { return sum(1, 2) + testOnly }\n\nvar testOnly = inE\n"
	// A file that names the library by its own name, and one whose
	// names follow characters of two bytes and of two UTF-16 units.
	defsPlain = "package def\n\nimport \"example.com/defs/lib\"\n\nvar inE = lib.New(\"e\").Name + lib.Other\n"
	defsWide  = "package def\n\nvar é, ü = \"日本\", \"\U0001F600\" + é\n\nfunc w() { var ö int; _ = \"\U0001F600\" + ü /* \U0001F600 */; _ = ö + inE; _ = lib.Other }\n\nvar inE = 1\n"
	defsBad   = "package def\n\nfunc broken( {\n\tvar x int\n\treturn x\n}\n\nvar y = sum(1) +\n"
	// A file with what gopls reads besides the syntax, where a
	// request is about none of it, and with labels, a function
	// literal and type switches inside one another.
	defsMore = `package def

// A [link] in a comment.
var inE = 1

//go:linkname local remote.name
func local()

//go:embed f.txt
var embedded string

func loops(v any) {
outer:
	for {
	inner:
		for {
			break outer
			continue outer
			break missing
		}
		func() {
			break
			continue
		}()
		switch a := v.(type) {
		case int:
			switch b := v.(type) {
			case string:
				_, _ = a, b
			}
		}
		goto inner
	}
}
`
	// A second file of the library, with an import declaration, and
	// a second assembly file of the package, both on disk. The go
	// command lists them in one session.
	defsLibMore = "// Package lib has two files.\npackage lib\n\nimport ()\n\n// M is more.\nvar M = 1\n"
	defsAsmMore = "TEXT ·asm(SB), $0\n\tRET\n\nTEXT ·noasm(SB), $0 // TEXT\n\tRET\n"
)

// defsPackage is a package of the folder defs as the go command lists
// it: its path below the module, its name, its files and what else
// the command says of it.
func defsPackage(path, name string, files []string, more string) string {
	importPath, dir := "example.com/defs", workspace+"/defs"
	if path != "" {
		importPath, dir = importPath+"/"+path, dir+"/"+path
	}
	list := `["` + strings.Join(files, `","`) + `"]`
	module := `"Module":{"Path":"example.com/defs","Main":true,"Dir":"` + workspace + `/defs","GoMod":"` + workspace + `/defs/go.mod","GoVersion":"1.27"}`
	return `{"ImportPath":"` + importPath + `","Dir":"` + dir + `","Name":"` + name + `","GoFiles":` + list + `,"CompiledGoFiles":` + list + `,` + module + more + `}` + "\n"
}

// What the go command lists in the folder defs.
var (
	defsImports = `,"SFiles":["a.s"],"Imports":["example.com/defs/lib","unsafe"]`
	defsRoot    = defsPackage("", "def", []string{"d.go", "e.go"}, defsImports)
	defsLibPkg  = defsPackage("lib", "lib", []string{"l.go"}, "")
	defsOthers  = `{"ImportPath":"unsafe","Dir":"` + workspace + `/defs/unsafe","Name":"unsafe","GoFiles":["unsafe.go"],"CompiledGoFiles":["unsafe.go"],"Standard":true}` + "\n" +
		`{"ImportPath":"builtin","Dir":"` + workspace + `/defs/builtin","Name":"builtin","GoFiles":["builtin.go"],"CompiledGoFiles":["builtin.go"],"Standard":true}` + "\n"
	defsAll = defsRoot + defsLibPkg + defsOthers
)

// defsTested is what the go command lists of the package def with a
// test file in it: the package and the one made for its test.
func defsTested() string {
	files := []string{"d.go", "e.go", "d_test.go"}
	tested := defsPackage("", "def", files, defsImports+`,"ForTest":"example.com/defs"`)
	return defsAll + strings.Replace(tested, `{"ImportPath":"example.com/defs",`, `{"ImportPath":"example.com/defs [example.com/defs.test]",`, 1)
}

// defsWith is a session in the folder defs with a go command that
// lists packages, the settings options and plain capabilities.
func defsWith(packages, options string, steps ...step) []step {
	session := viewed([]string{"defs"}, options, `"capabilities":{}`, steps...)
	session[0] = tool(typedLists(packages))
	return session
}

// placeAsk is the request method about what the file name has at the
// place at, line:character, with the members more after the
// position. With a selection,
// startLine:startCharacter-endLine:endCharacter, the request has
// gopls's range beside the position.
func placeAsk(method string, id any, name, at, more string, selection ...string) step {
	place := func(at string) string {
		line, character, _ := strings.Cut(at, ":")
		return `{"line":` + line + `,"character":` + character + `}`
	}
	if len(selection) > 0 {
		start, end, _ := strings.Cut(selection[0], "-")
		more += `,"range":{"start":` + place(start) + `,"end":` + place(end) + `}`
	}
	return call(id, method, `{"textDocument":{"uri":"`+uriOf(name)+`"},"position":`+place(at)+more+`}`)
}

// definitionAt asks for the definition of what the file name has at
// the place at, line:character. A selection is the range of
// placeAsk.
func definitionAt(id any, name, at string, selection ...string) step {
	return placeAsk("textDocument/definition", id, name, at, "", selection...)
}

// definedTokens are requests for the definition at the start of
// every token of text, the text of the file name, and at the end of
// every second name, numbered from id.
func definedTokens(id int, name, text string) []step {
	return tokenAsks(id, text, true, func(id int, at string) step { return definitionAt(id, name, at) })
}

// definedCode is definedTokens without the comments of the text.
func definedCode(id int, name, text string) []step {
	return tokenAsks(id, text, false, func(id int, at string) step { return definitionAt(id, name, at) })
}

// tokenAsks are the requests that ask makes of a number and a place,
// line:character, for the start of every token of text and the end
// of every second name, numbered from id, with the comments of the
// text or without.
func tokenAsks(id int, text string, comments bool, ask func(id int, at string) step) []step {
	mapper := protocol.NewMapper("file:///f/d.go", []byte(text))
	fset := token.NewFileSet()
	file := fset.AddFile("d.go", -1, len(text))
	var s scanner.Scanner
	s.Init(file, []byte(text), nil, scanner.ScanComments)
	var steps []step
	asked := func(offset int) {
		at, err := mapper.OffsetPosition(offset)
		if err != nil {
			panic(err)
		}
		steps = append(steps, ask(id+len(steps), fmt.Sprintf("%d:%d", at.Line, at.Character)))
	}
	for names := 0; ; {
		pos, tok, lit := s.Scan()
		if tok == token.EOF {
			break
		}
		if tok == token.SEMICOLON && lit == "\n" || tok == token.COMMENT && !comments {
			continue
		}
		asked(file.Offset(pos))
		if tok == token.IDENT {
			if names++; names%2 == 0 {
				asked(file.Offset(pos) + len(lit))
			}
		}
	}
	return steps
}

// definedAsks are requests of method at n places of the file name
// with the text text that an editor may ask about, numbered from id.
func definedAsks(rng *rand.Rand, method string, id int, name, text string, n int) []step {
	if method == "codeAction/resolve" {
		return resolvedAsks(rng, id, name, text, n)
	}
	if method == "workspace/executeCommand" {
		return executedAsks(rng, id, name, text, n)
	}
	if method == soughtMethod {
		return soughtAsks(rng, id, text, n)
	}
	var steps []step
	for i, at := range highlightSelections(rng, text, n) {
		start := fmt.Sprintf("%d:%d", at.Start.Line, at.Start.Character)
		if method == fillMethod {
			end := fmt.Sprintf("%d:%d", at.End.Line, at.End.Character)
			steps = append(steps, actionAt(id+i, name, start+"-"+end, pick(rng, fillContexts)))
			continue
		}
		if method == hintMethod {
			end := fmt.Sprintf("%d:%d", at.End.Line+uint32(rng.Intn(4)), at.End.Character)
			if rng.Intn(3) == 0 {
				end = start
			}
			steps = append(steps, hintAt(id+i, name, start+"-"+end))
			continue
		}
		if method == tokensMethod {
			end := fmt.Sprintf("%d:%d", at.End.Line+uint32(rng.Intn(3)), at.End.Character)
			if rng.Intn(3) == 0 {
				steps = append(steps, tokensFull(id+i, name))
			} else {
				steps = append(steps, tokensRange(id+i, name, start+"-"+end))
			}
			continue
		}
		if method == "textDocument/codeAction" {
			end := fmt.Sprintf("%d:%d", at.End.Line, at.End.Character)
			steps = append(steps, actionAt(id+i, name, start+"-"+end, pick(rng, actionContexts)))
			continue
		}
		asked, more := method, ""
		if method == "textDocument/references" {
			more = fmt.Sprintf(`,"context":{"includeDeclaration":%t}`, rng.Intn(3) > 0)
		}
		if method == "textDocument/rename" {
			// Half the requests ask whether the editor can rename.
			if rng.Intn(2) == 0 {
				asked = "textDocument/prepareRename"
			} else {
				more = `,"newName":` + quote(pick(rng, renameNames))
			}
		}
		if at.Start == at.End {
			steps = append(steps, placeAsk(asked, id+i, name, start, more))
		} else {
			steps = append(steps, placeAsk(asked, id+i, name, start, more, spanned(at)))
		}
	}
	return steps
}

// placeOf is the place off bytes into the first needle of text, as
// line:character.
func placeOf(text, needle string, off int) string {
	at := strings.Index(text, needle)
	if at < 0 {
		panic("no " + needle)
	}
	place, err := protocol.NewMapper("file:///f/d.go", []byte(text)).OffsetPosition(at + off)
	if err != nil {
		panic(err)
	}
	return fmt.Sprintf("%d:%d", place.Line, place.Character)
}

// definedSeeds are sessions in which an editor asks for definitions:
// in every state of the session, of files on disk and open, at every
// token of a file with each kind of thing gopls finds a definition
// for, with and without a range, at places outside the file, of files
// of other kinds and files without a package, in a package made for a
// test, in broken files, and right after a change. Assembly and
// template files are left out: their definitions are not built.
func definedSeeds() [][]step {
	stop := call("s", "shutdown")
	never := `"diagnosticsDelay":"1h"`
	const d, e, l, test = "defs/d.go", "defs/e.go", "defs/lib/l.go", "defs/d_test.go"
	with := func(steps ...step) []step { return defsWith(defsAll, never, steps...) }
	// Asks about the file name, whose text is text, at off bytes
	// into needle.
	ask := func(id any, name, text, needle string, off int) step {
		return definitionAt(id, name, placeOf(text, needle, off))
	}
	field := placeOf(defsD, "t.N + n", 2)
	// Places in the line of that field, by their distance from it.
	line, _, _ := strings.Cut(field, ":")
	at := func(off int) string { return placeOf(defsD, "t.N + n", 2+off) }
	span := func(from, to int) string { return at(from) + "-" + at(to) }
	next := placeOf(defsD, "t.N + n, nil\n", 13)
	moved := "package def\n\n\n\n// It moved.\nvar other, inE = 1, 2\n"
	apart := strings.Replace(defsLib, "// Count counts.", "// Count counts.\n\n", 1)
	unlisted := strings.Replace(defsPlain, "defs/lib\"", "defs/lib\"\nimport \"missing/pkg\"", 1)
	wide := strings.Replace(defsWide, "package def\n", "package def\n\nimport \"example.com/defs/lib\"\n", 1)
	tested := "package def\n\nvar inE = testOnly\n"
	builtins := "package builtin\n\nvar int, int Type\n\nfunc len()\n\nfunc len(v Type) int\n\n" +
		"type error interface {\n\tError() string\n\tMore()\n}\n\nfunc (x Type) cap() {}\n\nfunc init() {}\n"
	unsafes := "package unsafe\n\n// It moved.\ntype Pointer *ArbitraryType\n\nvar Sizeof = 1\n"
	seeds := [][]step{
		// Without a view there is nothing to ask, in every state.
		{definitionAt("a", d, field), initialize, definitionAt("b", d, field), initialized, definitionAt("c", d, field),
			opened(3, d, "go", 1, defsD), definitionAt("d", d, field), shutdown, definitionAt("e", d, field)},
		// Files on disk: a name in its file, in the other file of the
		// package and in another package, an import, the package
		// name, a built-in, and after the shutdown.
		with(definitionAt(1, d, field), ask(2, e, defsE, "len(msg)", 4), ask(3, d, defsD, "lib.Named", 4),
			ask(4, d, defsD, "\"example.com/defs/lib\"", 3), ask(5, d, defsD, "package def", 9), ask(6, e, defsE, "len(msg)", 0),
			ask(7, l, defsLib, "n.Name }", 2), ask(8, e, defsE, "package def", 9), stop, definitionAt(9, d, field)),
		// The range: all zero, around the position, the position at
		// its ends, outside it, and a range that ends before it starts.
		with(opened(1, d, "go", 1, defsD),
			definitionAt(2, d, field, "0:0-0:0"), definitionAt(3, d, field, span(0, 1)), definitionAt(4, d, field, span(0, 0)),
			definitionAt(5, d, at(1), span(0, 1)), definitionAt(6, d, at(2), span(0, 1)), definitionAt(7, d, at(-1), span(0, 1)),
			definitionAt(8, d, field, span(1, 0)), definitionAt(9, d, "0:0", span(0, 1)), definitionAt(10, d, field, at(-11)+"-"+next),
			definitionAt(11, d, field, field+"-400:0"), definitionAt(12, d, field, span(-2, 5)), definitionAt(13, d, "5:6", "5:1-5:28"),
			call(14, "textDocument/definition", `{"textDocument":{"uri":"`+uriOf(d)+`"}}`),
			call(15, "textDocument/definition", `{"textDocument":{"uri":"`+uriOf(d)+`"},"position":{"line":`+line+`,"character":11},"range":null}`),
			definitionAt(16, d, at(-7), span(-9, -3)), definitionAt(17, d, "0:8", "0:0-0:11"), definitionAt(18, d, field, span(-2, -1)),
			definitionAt(19, d, at(-2), span(-2, -2)), definitionAt(20, d, at(-1), span(-2, -1)), stop),
		// Places that are not in the file.
		with(definitionAt(1, d, "400:0"), definitionAt(2, d, "9:200"), definitionAt(3, e, "4:0"),
			definitionAt(4, e, "5:0"), definitionAt(5, d, "9:5", "9:5-9:200"), stop),
		// Files of other kinds, files that are not there, and files
		// no package has: on disk, open, and asked about twice.
		with(definitionAt(1, "defs/go.mod", "0:0"), definitionAt(2, "defs/f.txt", "0:0"),
			definitionAt(3, "defs", "0:0"), definitionAt(4, "defs/none.go", "0:0"), definitionAt(5, "defs/none.go", "0:0"),
			definitionAt(6, "defs/in/in.go", "3:4"), opened(7, "defs/o.go", "go", 1, defsE), definitionAt(8, "defs/o.go", "3:4"),
			definitionAt(9, "defs/o.go", "3:4"), definitionAt(10, "b.go", "0:0"), stop),
		// What the editor calls an open file counts before its name.
		with(opened(1, d, "plaintext", 1, defsD), definitionAt(2, d, field),
			opened(3, "defs/f.txt", "go", 1, defsE), definitionAt(4, "defs/f.txt", "3:4"),
			opened(5, e, "go.mod", 1, defsE), definitionAt(6, e, "3:4"), stop),
		// A package made for a test beside the package itself: a
		// name of the test file is no name in the package itself,
		// which is the one asked about a file of both.
		defsWith(defsTested(), never, opened(1, test, "go", 1, defsTest),
			ask(2, test, defsTest, "sum(1, 2)", 0), ask(3, test, defsTest, "testOnly }", 0), ask(4, test, defsTest, "= inE", 2),
			opened(5, e, "go", 1, tested), ask(6, e, tested, "testOnly", 0), ask(7, e, tested, "inE", 0),
			ask(8, test, defsTest, "= inE", 2), ask(9, d, defsD, "package def", 9), stop),
		// Files that do not parse, and the other file of the package.
		with(opened(1, d, "go", 1, defsBad), ask(2, d, defsBad, "return x", 7), ask(3, d, defsBad, "var x", 4),
			ask(4, d, defsBad, "sum(1)", 0), ask(5, d, defsBad, "return x", 0), ask(6, e, defsE, "len(msg)", 4),
			ask(7, d, defsBad, "broken", 0), ask(8, d, defsBad, "y = sum", 0), stop),
		// Right after a change, also to the file the definition is
		// in, and after the files are closed again.
		with(opened(1, e, "go", 1, defsE), ask(2, d, defsD, "+ inE", 2),
			edited(3, e, 2, whole(moved)), ask(4, d, defsD, "+ inE", 2),
			opened(5, l, "go", 1, apart), ask(6, d, defsD, "two.Other", 4),
			ask(7, d, defsD, "\"example.com/defs/lib\"", 3), edited(8, l, 2, whole("package lib\n\nvar Other = 1\n")),
			ask(9, d, defsD, "two.Other", 4), ask(10, d, defsD, "lib.Count", 4), shut(11, l), shut(12, e),
			ask(13, d, defsD, "two.Other", 4), ask(14, d, defsD, "+ inE", 2), stop),
		// An import the go command did not list, the library under
		// its own name, and text outside ASCII, in UTF-16.
		with(opened(1, e, "go", 1, unlisted),
			ask(2, e, unlisted, "missing/pkg", 0), ask(3, e, unlisted, "example.com", 0), ask(4, e, unlisted, "lib.New", 0),
			edited(5, e, 2, whole(defsPlain)), ask(6, e, defsPlain, "lib.New", 0), ask(7, e, defsPlain, "lib.New", 4),
			ask(8, e, defsPlain, ".Name", 1), ask(9, e, defsPlain, "lib.Other", 4), ask(10, e, defsPlain, "example.com", 0),
			edited(11, e, 3, whole(wide)), ask(12, e, wide, "+ é", 2), ask(13, e, wide, "+ ü", 2), ask(14, e, wide, "ö + inE", 0),
			ask(15, e, wide, "+ inE", 2), ask(16, e, wide, "lib.Other", 4), ask(17, e, wide, "é, ü", 0), stop),
		// The files that stand in for Go's builtin.go and unsafe.go,
		// open with other texts: a built-in is where the text of the
		// editor declares it first, a name of a list where the list
		// has it last, and a method does not count.
		with(opened(1, "defs/builtin/builtin.go", "go", 1, builtins), ask(2, e, defsE, "len(msg)", 0),
			ask(3, d, defsD, "e.Error()", 2), ask(4, d, defsD, "int(Pi)", 0), ask(5, d, defsD, "func(int) error", 10),
			ask(6, d, defsD, "cap(make", 0), opened(7, "defs/unsafe/unsafe.go", "go", 1, unsafes),
			ask(8, d, defsD, "unsafe.Pointer", 7), ask(9, d, defsD, "unsafe.Sizeof", 7), stop),
	}
	// Every token of the two files of the package and of the
	// library. A session ends well before gopls refreshes its cache
	// of imports in the background, 30 seconds in, which it logs.
	steps := definedTokens(2, d, defsD)
	for len(steps) > 0 {
		n := min(len(steps), 100)
		seeds = append(seeds, with(append([]step{opened(1, d, "go", 1, defsD)}, append(steps[:n:n], stop)...)...))
		steps = steps[n:]
	}
	rest := append(definedTokens(1, e, defsE), definedTokens(100, l, defsLib)...)
	seeds = append(seeds, with(append(rest, stop)...))
	// Every token outside the comments of a file with a comment in
	// square brackets and with directives, where gopls looks for no
	// link and no directive, and ranges of two lines from a
	// directive, which gopls takes for no directive.
	linkname, embed := placeOf(defsMore, "//go:linkname", 0), placeOf(defsMore, "//go:embed", 0)
	local, embedded := placeOf(defsMore, "local()", 2), placeOf(defsMore, "embedded string", 3)
	more := append([]step{opened(1, e, "go", 1, defsMore)}, definedCode(2, e, defsMore)...)
	more = append(more, definitionAt(200, e, linkname, linkname+"-"+local), definitionAt(201, e, local, linkname+"-"+local),
		definitionAt(202, e, embed, embed+"-"+embedded),
		// A file that the editor names the long way round has no
		// package.
		definitionAt(203, "defs/lib/../e.go", placeOf(defsMore, "package def", 9)), stop)
	seeds = append(seeds, with(more...))
	// A library of two files and two assembly files, which the go
	// command lists in this session alone: an import leads to both
	// files, a package name to the first file with a comment, a
	// function to the first assembly file that has it. And an
	// import whose path is no string that Go can read.
	const m = "defs/lib/m.go"
	sFiles := strings.Replace(defsImports, `["a.s"]`, `["a.s","b.s"]`, 1)
	two := defsPackage("", "def", []string{"d.go", "e.go"}, sFiles) +
		defsPackage("lib", "lib", []string{"l.go", "m.go"}, "") + defsOthers
	odd := "package def\n\nimport \"a\\qb\"\n\nvar inE = 1\n"
	seeds = append(seeds, defsWith(two, never, ask(3, d, defsD, "\"example.com/defs/lib\"", 3), ask(4, m, defsLibMore, "package lib", 9),
		ask(5, l, defsLib, "package lib", 9), ask(6, d, defsD, "asm(x int)", 0), ask(7, d, defsD, "noasm()", 0),
		ask(8, d, defsD, "two.Other", 4), ask(9, m, defsLibMore, "M = 1", 0),
		opened(10, e, "go", 1, odd), ask(11, e, odd, "a\\qb", 1), ask(12, e, odd, "inE", 0), stop))
	return seeds
}

// definedSession is a session built at random in the folder defs: an
// editor opens, changes and closes the files of packages that the go
// command lists, and asks method between: definitions or type
// definitions.
func definedSession(rng *rand.Rand, method string) []step {
	packages := defsAll
	if rng.Intn(4) == 0 {
		packages = defsTested()
	}
	steps := defsWith(packages, `"diagnosticsDelay":"1h"`)
	names := []string{"defs/d.go", "defs/d.go", "defs/e.go", "defs/lib/l.go", "defs/d_test.go", "defs/o.go"}
	onDisk := map[string]string{"defs/d.go": defsD, "defs/e.go": defsE, "defs/lib/l.go": defsLib, "defs/d_test.go": defsTest}
	texts := map[string][]string{
		"defs/d.go":      {defsD, defsD, defsBad, defsWide},
		"defs/e.go":      {defsE, defsE, defsPlain, defsWide},
		"defs/lib/l.go":  {defsLib},
		"defs/d_test.go": {defsTest},
		"defs/o.go":      {defsE, defsPlain},
	}
	if method == "textDocument/rename" {
		texts["defs/e.go"] = append(texts["defs/e.go"], renameKinds, renameKinds)
		texts["defs/o.go"] = append(texts["defs/o.go"], renameKinds)
	}
	if method == "textDocument/implementation" || method == "textDocument/references" {
		texts["defs/e.go"] = append(texts["defs/e.go"], implKinds, implKinds)
		texts["defs/o.go"] = append(texts["defs/o.go"], implKinds)
	}
	if method == "codeAction/resolve" {
		steps = viewed([]string{"defs"}, `"diagnosticsDelay":"1h"`, actionCaps)
		steps[0] = tool(typedLists(packages))
		texts["defs/e.go"] = append(texts["defs/e.go"], resolveKinds, extractKinds)
		texts["defs/o.go"] = append(texts["defs/o.go"], resolveKinds, extractKinds)
	}
	if method == fillMethod {
		steps = viewed([]string{"defs"}, `"diagnosticsDelay":"1h"`, actionCaps)
		steps[0] = tool(typedLists(packages))
		texts["defs/e.go"] = append(texts["defs/e.go"], fillTexts()...)
		texts["defs/o.go"] = append(texts["defs/o.go"], fillKinds, fillNoImports)
		texts["defs/lib/l.go"] = []string{fillLib, fillLib, defsLib}
	}
	if method == tokensMethod {
		options := pick(rng, []string{`"diagnosticsDelay":"1h","semanticTokens":true`, `"diagnosticsDelay":"1h","semanticTokens":true`,
			`"diagnosticsDelay":"1h","semanticTokens":true,"noSemanticString":true`, `"diagnosticsDelay":"1h"`})
		steps = viewed([]string{"defs"}, options, tokenCaps(tokenTypes, tokenModifiers))
		steps[0] = tool(typedLists(packages))
		texts["defs/e.go"] = append(texts["defs/e.go"], tokenedText, tokenedText, implKinds)
		texts["defs/o.go"] = append(texts["defs/o.go"], tokenedText, implKinds)
	}
	if method == hintMethod {
		steps = defsWith(packages, hintSettings(rng))
		texts["defs/e.go"] = append(texts["defs/e.go"], hintedText, hintedText, tokenedText)
		texts["defs/o.go"] = append(texts["defs/o.go"], hintedText, implKinds)
	}
	if method == soughtMethod {
		steps = defsWith(packages, soughtSettings(rng))
		texts["defs/e.go"] = append(texts["defs/e.go"], soughtText, soughtText, tokenedText)
		texts["defs/o.go"] = append(texts["defs/o.go"], soughtText, implKinds)
	}
	if method == "textDocument/codeAction" {
		steps = viewed([]string{"defs"}, `"diagnosticsDelay":"1h"`, pick(rng, []string{actionCaps, actionCaps, `"capabilities":{}`}))
		steps[0] = tool(typedLists(packages))
		texts["defs/e.go"] = append(texts["defs/e.go"], actionKinds, actionKinds)
		texts["defs/o.go"] = append(texts["defs/o.go"], actionKinds)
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
			steps = append(steps, definedAsks(rng, method, id, name, has, 1+rng.Intn(3))...)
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
