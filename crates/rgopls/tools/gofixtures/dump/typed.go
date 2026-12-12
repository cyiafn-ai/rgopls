package main

import (
	"math/rand"
	"strings"
)

// The files of the folder typed on disk: a package with errors of the
// type checker in one file and none in the other, a package that
// imports another, and a package with a file that does not parse.
const (
	typedA    = "package typed\n\nfunc F() int {\n\tvar x string = 1\n\treturn y\n}\n"
	typedB    = "package typed\n\n// T is a type.\ntype T struct{ N int }\n\n// Helper helps.\nfunc Helper() int { return 1 }\n"
	typedSub  = "package sub\n\n// Twice is n twice.\nfunc Twice(n int) int { return n + n }\n\n// Name is a name.\nvar Name = \"sub\"\n"
	typedUse  = "package use\n\nimport \"example.com/typed/sub\"\n\n// U uses sub.\nfunc U() string { return sub.Twice(sub.Name) }\n"
	typedSynX = "package syn\n\nfunc F( {\n\tvar unused int\n}\n\nvar A int = \"a\"\n"
	typedSynY = "package syn\n\nvar B int = \"b\"\n\nvar C = A + D\n"
	typedIn   = "package x\n\n// V is a value.\nconst V = 1\n"
)

// typedModule is the module of the folder typed as the go command
// lists it, at the Go version version.
func typedModule(version string) string {
	return `"Module":{"Path":"example.com/typed","Main":true,"Dir":"` + workspace + `/typed","GoMod":"` + workspace + `/typed/go.mod","GoVersion":"` + version + `"}`
}

// typedPackage is a package of the folder typed as the go command
// lists it: its path below the module, its name, its files and what
// else the command says of it.
func typedPackage(path, name string, files []string, more string) string {
	importPath, dir := "example.com/typed", workspace+"/typed"
	if path != "" {
		importPath, dir = importPath+"/"+path, dir+"/"+path
	}
	list := `["` + strings.Join(files, `","`) + `"]`
	return `{"ImportPath":"` + importPath + `","Dir":"` + dir + `","Name":"` + name + `","GoFiles":` + list + `,"CompiledGoFiles":` + list + `,` + typedModule("1.27") + more + `}` + "\n"
}

// What the go command lists in the folder typed: the packages on
// disk, a package of another module that is internal to it, and
// the package unsafe.
var (
	typedRoot     = typedPackage("", "typed", []string{"a.go", "b.go"}, "")
	typedSubPkg   = typedPackage("sub", "sub", []string{"s.go"}, "")
	typedUsePkg   = typedPackage("use", "use", []string{"u.go"}, `,"Imports":["example.com/typed/sub"]`)
	typedSynPkg   = typedPackage("syn", "syn", []string{"x.go", "y.go"}, "")
	typedInternal = `{"ImportPath":"far.example/internal/x","Dir":"` + workspace + `/typed/in","Name":"x","GoFiles":["in.go"],"CompiledGoFiles":["in.go"],"Module":{"Path":"far.example","Dir":"` + workspace + `/typed/in","GoMod":"` + workspace + `/typed/in/go.mod"}}` + "\n"
	typedUnsafe   = `{"ImportPath":"unsafe","Dir":"` + workspace + `/typed/unsafe","Name":"unsafe","GoFiles":["unsafe.go"],"CompiledGoFiles":["unsafe.go"],"Standard":true}` + "\n"
	typedAll      = typedRoot + typedSubPkg + typedUsePkg + typedSynPkg + builtinPackage
)

// Texts with errors of many kinds: what the checker says with a place
// of its own, with a start and an end, with parts that point to other
// places, and in a line that is not all ASCII.
const (
	typedKinds = `package typed

import "example.com/typed/sub"

var a, a int

type T struct{ N int }

type R struct{ r R }

type I interface{ M(); N() }

type S struct{}

func (S) M() {}
func (S) M() {}

var _ I = S{}

var v = w
var w = v

const big int8 = 1000

func two() (int, string) { return 1 }

func G(n int) int {
	var unused int
	_, y := two(), 1
	n = "s" + 1
	G()
	G(1, 2)
	n.f()
	for n > 0 {
		break out
	}
	switch n {
	case 1:
	case 1:
	}
loop:
	if n > 0 {
		return
	}
}
`
	typedWide = "package typed\n\nvar é, ü = \"日本\" + 1, \"\U0001F600\" - é\n\nfunc f() { var ö int; _ = \"\U0001F600\" - ö /* \U0001F600 */; _ = é.ü }\n"
	typedLine = "package typed\n\n//line other.go:100\nvar p int = \"s\"\n\n/*line :7:9*/ var q string = 1\n"
	typedMain = "package typed\n\nimport (\n\t\"unsafe\"\n\tu \"unsafe\"\n)\n\nvar size = unsafe.Sizeof(0) + \"x\"\n\nfunc init() int { return 0 }\n\nfunc main() {}\n"
	typedOld  = "//go:build go1.21\n\npackage typed\n\nfunc r() {\n\tfor i := range 10 {\n\t\t_ = i\n\t}\n\tvar m = min(1, 2)\n}\n"
	typedTest = "package typed\n\nfunc TestF() { var t int = F }\n"
	typedFine = "package typed\n\n// F is fine.\nfunc F() int { return Helper() }\n"
)

// typedLists is a go command that lists packages for the folder
// typed, and has nothing to tidy.
func typedLists(packages string) standIn {
	s := loading(goodSizes, reply{out: packages})
	s.tidies = true
	return s
}

// typedWith is a session in the folder typed with the go command s,
// the settings options and the capabilities caps.
func typedWith(s standIn, options, caps string, steps ...step) []step {
	session := viewed([]string{"typed"}, options, caps, steps...)
	session[0] = tool(s)
	return session
}

// typedTested is what the go command lists of the package typed
// with a test file in it: the package and the one made for its test.
func typedTested() string {
	tested := typedRoot + typedPackage("", "typed", []string{"a.go", "b.go", "a_test.go"}, `,"ForTest":"example.com/typed"`)
	return strings.Replace(tested, `{"ImportPath":"example.com/typed","Dir":"`+workspace+`/typed","Name":"typed","GoFiles":["a.go","b.go","a_test.go"]`,
		`{"ImportPath":"example.com/typed [example.com/typed.test]","Dir":"`+workspace+`/typed","Name":"typed","GoFiles":["a.go","b.go","a_test.go"]`, 1)
}

// typedOuter is what the go command lists of the tests outside the
// package typed, in the file a_test.go.
func typedOuter() string {
	outer := typedPackage("", "typed_test", []string{"a_test.go"}, `,"ForTest":"example.com/typed"`)
	return strings.Replace(outer, `{"ImportPath":"example.com/typed"`, `{"ImportPath":"example.com/typed_test [example.com/typed.test]"`, 1)
}

// typedSeeds are sessions in a folder whose packages the go command
// lists, so that gopls checks their types and tells the editor what
// is wrong with them: files on disk and open, errors of every shape,
// editors with and without related information, packages that import
// each other, files that do not parse, a package made for a test, a
// module of an older Go, an older go command, a package in testdata,
// and changes that mend and break a file.
func typedSeeds() [][]step {
	stop := call("s", "shutdown")
	plain := `"capabilities":{}`
	related := `"capabilities":{"textDocument":{"publishDiagnostics":{"relatedInformation":true}}}`
	soon := `"diagnosticsDelay":"20ms"`
	loud := soon + `,"verboseOutput":true`
	lists, with := typedLists, typedWith
	all := lists(typedAll)
	const a, b = "typed/a.go", "typed/b.go"
	tested := typedTested()
	older := strings.ReplaceAll(typedRoot, `"GoVersion":"1.27"`, `"GoVersion":"1.20"`)
	newer := strings.ReplaceAll(typedRoot, `"GoVersion":"1.27"`, `"GoVersion":"1.99"`)
	unversioned := strings.ReplaceAll(typedRoot, `,"GoVersion":"1.27"`, "")
	aged := lists(unversioned)
	aged.tags = reply{out: "[go1.1 go1.2 go1.19 go1.20]\n"}
	internal := typedRoot + typedInternal + strings.Replace(typedUsePkg, `"Imports":["example.com/typed/sub"]`, `"Imports":["far.example/internal/x","unsafe"]`, 1) + typedUnsafe
	return [][]step{
		// The files on disk, plainly and with the setting verboseOutput.
		with(all, soon, plain, stop),
		with(all, loud, plain, stop),
		with(all, `"diagnosticsDelay":"0s"`, plain, opened(1, a, "go", 1, typedA), stop),
		// An open file: as on disk, mended, broken another way, closed.
		with(all, soon, plain, opened(1, a, "go", 1, typedA), edited(2, a, 2, whole(typedFine)),
			edited(3, a, 3, whole(typedKinds)), edited(4, a, 4, span(4, 4, 4, 7, "")), shut(5, a), stop),
		// Errors of every shape, for an editor without and with
		// related information.
		with(lists(typedRoot+typedSubPkg), soon, plain, opened(1, a, "go", 1, typedKinds), opened(2, b, "go", 1, "package typed\n"), stop),
		with(lists(typedRoot+typedSubPkg), soon, related, opened(1, a, "go", 1, typedKinds), opened(2, b, "go", 1, "package typed\n"), stop),
		with(all, soon, related, opened(1, a, "go", 1, typedWide), edited(2, a, 2, whole(typedLine)), stop),
		// The site the codes link to.
		with(all, soon+`,"linkTarget":"example.org/x"`, plain, opened(1, a, "go", 1, typedA), stop),
		with(all, soon+`,"linkTarget":""`, plain, opened(1, a, "go", 1, typedA), stop),
		// A file that does not parse says so and no more, and the
		// other file of its package keeps its errors.
		with(all, soon, plain, opened(1, "typed/syn/x.go", "go", 1, typedSynX),
			edited(2, "typed/syn/x.go", 2, whole("package syn\n\nvar A int = \"a\"\n")),
			edited(3, "typed/syn/x.go", 3, whole("package syn\n\nvar A = 1 +\n")), opened(4, "typed/syn/y.go", "go", 1, typedSynY),
			edited(5, "typed/syn/y.go", 2, whole("package syn\n\nfunc (\n")), stop),
		// A package that imports another: a change to the imported
		// one changes what is wrong with the importing one.
		with(all, soon, plain, opened(1, "typed/use/u.go", "go", 1, typedUse), opened(2, "typed/sub/s.go", "go", 1, typedSub),
			edited(3, "typed/sub/s.go", 2, whole("package sub\n\nfunc Twice(s string) string { return s + s }\n\nvar Name = \"sub\"\n")),
			edited(4, "typed/sub/s.go", 3, whole("package sub\n\nfunc Twice(s string) string { return s + s }\n\nvar Name = 2\n")),
			shut(5, "typed/sub/s.go"), stop),
		// A file with another name than its package, and a package
		// whose only file has no name: the package keeps the name
		// the go command gave it.
		with(all, soon, plain, opened(1, b, "go", 1, "package other\n\nfunc Helper() int { return 1 }\n"), opened(2, a, "go", 1, typedFine),
			opened(3, "typed/sub/s.go", "go", 1, "packag+e sub\n\nfunc Twice(n int) int { return n }\n"),
			opened(4, "typed/use/u.go", "go", 1, typedUse), stop),
		// A package that is internal to another module, and unsafe.
		with(lists(internal), soon, plain, opened(1, "typed/use/u.go", "go", 1,
			"package use\n\nimport (\n\t\"unsafe\"\n\n\t\"far.example/internal/x\"\n)\n\nvar P unsafe.Pointer = x.V\n"), stop),
		with(lists(typedRoot+typedUnsafe), soon, plain, opened(1, a, "go", 1, typedMain), stop),
		// A package made for a test beside the package itself.
		with(lists(tested), soon, plain, opened(1, "typed/a_test.go", "go", 1, typedTest), opened(2, a, "go", 1, typedA),
			edited(3, a, 2, whole(typedFine)), stop),
		// The Go version of the module: older than the file needs,
		// newer than gopls's own Go, and none.
		with(lists(older), soon, plain, opened(1, a, "go", 1, typedOld), edited(2, a, 2, whole(strings.TrimPrefix(typedOld, "//go:build go1.21\n\n"))), stop),
		with(lists(newer), soon, plain, opened(1, a, "go", 1, typedOld), stop),
		with(lists(unversioned), soon, plain, opened(1, a, "go", 1, typedOld), stop),
		// A change that is diagnosed on save only, and a long delay,
		// so that only the look at the changed file tells of it.
		with(all, soon+`,"diagnosticsTrigger":"Save"`, plain, opened(1, a, "go", 1, typedA), edited(2, a, 2, whole(typedFine)), saved(3, a), stop),
		with(all, `"diagnosticsDelay":"1h"`, plain, opened(1, a, "go", 1, typedA), edited(2, a, 2, whole(typedFine)),
			edited(3, a, 3, whole(typedKinds)), stop),
		// An import that nothing uses.
		with(all, soon, plain, opened(1, "typed/use/u.go", "go", 1, "package use\n\nimport \"example.com/typed/sub\"\n"), stop),
		// A package in a directory testdata, which a list of the
		// whole folder leaves out.
		with(lists(typedRoot+typedPackage("testdata/t", "t", []string{"t.go"}, "")), soon, plain, stop),
		// A module without a Go version and a go command of an older
		// release: the package is checked at that release.
		with(aged, soon, plain, opened(1, a, "go", 1, strings.TrimPrefix(typedOld, "//go:build go1.21\n\n")), stop),
	}
}

// typedTexts are the texts of the files of the package typed that a
// random session starts from, and typedPieces what a random edit puts in.
var (
	typedTexts  = []string{typedA, typedB, typedKinds, typedWide, typedLine, typedOld, typedFine, typedMain, "package typed\n", ""}
	typedPieces = []string{" ", "\n", ";", "{", "}", "(", ")", "x", "y", "F", "T", "int", "string", "é", "1", "\"s\"", "+", "=", ":=", ".", ",",
		"var z = 1\n", "func g() {}\n", "return ", "Helper()", "// c\n", "type U int\n", "const c = 2\n", "sub.Twice(1)", "import \"example.com/typed/sub\"\n", "nil", "*", "&", "[]", "if ", "for "}
)

// typedMutated is text with up to most random edits: pieces put in
// and bytes taken out.
func typedMutated(rng *rand.Rand, text string, most int) string {
	for n := rng.Intn(most + 1); n > 0; n-- {
		at := 0
		if len(text) > 0 {
			at = rng.Intn(len(text) + 1)
		}
		if rng.Intn(3) > 0 {
			text = text[:at] + pick(rng, typedPieces) + text[at:]
		} else if at < len(text) {
			text = text[:at] + text[at+1:]
		}
	}
	return strings.ToValidUTF8(text, "�")
}

// typedSession is a session built at random in the folder typed: an
// editor opens, changes and closes the files of packages that the go
// command lists, with texts that have errors of the type checker.
func typedSession(rng *rand.Rand) []step {
	s := loading(goodSizes, reply{out: typedAll})
	s.tidies = true
	caps := `"capabilities":{}`
	if rng.Intn(2) == 0 {
		caps = `"capabilities":{"textDocument":{"publishDiagnostics":{"relatedInformation":true}}}`
	}
	options := `"diagnosticsDelay":"` + pick(rng, []string{"0s", "20ms", "20ms"}) + `"`
	steps := viewed([]string{"typed"}, options, caps)
	steps[0] = tool(s)
	names := []string{"typed/a.go", "typed/a.go", "typed/b.go", "typed/sub/s.go", "typed/use/u.go", "typed/syn/y.go"}
	text := func(name string) string {
		switch name {
		case "typed/sub/s.go":
			return typedMutated(rng, typedSub, rng.Intn(4))
		case "typed/use/u.go":
			return typedMutated(rng, typedUse, rng.Intn(4))
		case "typed/syn/y.go":
			return typedMutated(rng, typedSynY, rng.Intn(4))
		}
		return typedMutated(rng, pick(rng, typedTexts), rng.Intn(5))
	}
	version := map[string]int{}
	id := 10
	for n := 1 + rng.Intn(6); n > 0; n-- {
		id++
		name := pick(rng, names)
		switch roll := rng.Intn(10); {
		case version[name] == 0 || roll < 2:
			version[name] = 1
			steps = append(steps, opened(id, name, "go", 1, text(name)))
		case roll < 9:
			version[name]++
			steps = append(steps, edited(id, name, version[name], whole(text(name))))
		default:
			version[name] = 0
			steps = append(steps, shut(id, name))
		}
	}
	if rng.Intn(3) > 0 {
		steps = append(steps, call("s", "shutdown"))
	}
	return steps
}
