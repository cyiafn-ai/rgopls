package main

import (
	"math/rand"
	"strings"
)

// formatOf asks for the edits that format the file name.
func formatOf(id any, name string) step {
	return call(id, "textDocument/formatting", `{"textDocument":{"uri":"`+uriOf(name)+`"},"options":{"tabSize":4,"insertSpaces":false}}`)
}

// Texts that gofmt changes: imports out of order, spaces where tabs
// go, a list of declarations without a package clause, a broken file,
// text outside ASCII and lines that end in CR LF.
var (
	formattedMessy  = "package fold\n\nimport (\n\t\"os\"\n\t\"fmt\"\n)\n\nfunc  F( x int )  {\n  if x>1 {fmt.Println( os.Args )}\n}\nvar   y=[]int{1,2,\n3}\n"
	formattedWide   = "package fold\n\n// é \U0001F600 ü\nvar \U0001F600x,ö   =  \"日本\",   2\ntype T struct{ a int; bb string }\n"
	formattedCRLF   = "package fold\r\n\r\nvar  x = 1\r\nfunc f( ) { }\r\n"
	formattedDecls  = "func f( ) {}\n\nvar  x = 1\n"
	formattedBroken = "package fold\n\nfunc f() {\n\tif x\n}\n"
	formattedMod    = "module   example.com/fold\n\ngo 1.27\nrequire (\n\texample.com/a v1.0.0\n  example.com/b   v1.2.0 // c\n)\n"
	formattedWork   = "go   1.27\n\nuse (\n  ./m\n)\n"
)

// formattedSeeds are sessions in which an editor asks for the edits
// that format a file: Go files open and on disk, clean, messy and
// broken, go.mod and go.work files, files of other kinds, files that
// cannot be read, and gofumpt on a broken file. gofumpt on a file
// without errors is not built, and has no seed.
func formattedSeeds() [][]step {
	stop := call("s", "shutdown")
	soon := `"diagnosticsDelay":"20ms"`
	fold := []string{"fold"}
	const f = "fold/f.go"
	return [][]step{
		// Without a view there is nothing to ask, in every state.
		{formatOf("a", f), initialize, formatOf("b", f), initialized, formatOf("c", f), shutdown, formatOf("e", f)},
		// Files on disk: clean, broken, with bytes that are not UTF-8,
		// and the module file.
		viewed(fold, soon, `"capabilities":{}`, formatOf(1, f), formatOf(2, "fold/bad.go"),
			formatOf(3, "fold/testdata/go.mod"), formatOf(5, "fold/go.mod"), stop),
		// Open files of every shape, and after a change.
		viewed(fold, soon, `"capabilities":{}`,
			opened(1, "fold/m.go", "go", 1, formattedMessy), formatOf(2, "fold/m.go"),
			opened(3, "fold/w.go", "go", 1, formattedWide), formatOf(4, "fold/w.go"),
			opened(5, "fold/c.go", "go", 1, formattedCRLF), formatOf(6, "fold/c.go"),
			opened(7, "fold/d.go", "go", 1, formattedDecls), formatOf(8, "fold/d.go"),
			opened(9, "fold/b.go", "go", 1, formattedBroken), formatOf(10, "fold/b.go"),
			edited(11, "fold/b.go", 2, whole("package fold\n\nvar x = []int\n\nfunc (a.b) M(\n")), formatOf(12, "fold/b.go"),
			edited(13, "fold/b.go", 3, whole("")), formatOf(14, "fold/b.go"),
			edited(15, "fold/b.go", 4, whole("package fold\n")), formatOf(16, "fold/b.go"), stop),
		// go.mod and go.work files, open, broken and on disk.
		viewed(fold, soon, `"capabilities":{}`,
			opened(1, "fold/go.mod", "go.mod", 1, formattedMod), formatOf(2, "fold/go.mod"),
			edited(3, "fold/go.mod", 2, whole("module example.com/fold\n\nrequire (\n")), formatOf(4, "fold/go.mod"),
			edited(5, "fold/go.mod", 3, whole("module example.com/fold\nfoo bar\n")), formatOf(6, "fold/go.mod"),
			formatOf(11, "mod/go.mod"), formatOf(12, "work/go.work"), stop),
		viewed([]string{"work"}, soon, `"capabilities":{}`,
			opened(1, "work/go.work", "go.work", 1, formattedWork), formatOf(2, "work/go.work"),
			edited(3, "work/go.work", 2, whole("use (\n")), formatOf(4, "work/go.work"), stop),
		// Files of other kinds and files that cannot be read.
		viewed(fold, soon, `"capabilities":{}`, formatOf(1, "fold/none.go"), formatOf(2, "fold/dir.go"),
			formatOf(3, "fold/f.txt"), formatOf(4, "fold"), formatOf(5, "fold/x.s"), formatOf(6, "fold/go.sum"),
			formatOf(7, "fold/none.mod"), formatOf(8, "fold/go.work"), stop),
		viewed(fold, soon+`,"templateExtensions":["foo",""]`, `"capabilities":{}`, formatOf(1, "fold/a.foo"), stop),
		// What the editor calls an open file counts before its name.
		viewed(fold, soon, `"capabilities":{}`,
			opened(1, "fold/f.txt", "go", 1, formattedMessy), formatOf(2, "fold/f.txt"),
			opened(3, "fold/g.go", "plaintext", 1, formattedMessy), formatOf(4, "fold/g.go"),
			opened(5, "fold/h.go", "go.mod", 1, formattedMod), formatOf(6, "fold/h.go"), stop),
		// gofumpt on a broken file, which gopls formats with gofmt.
		viewed(fold, soon+`,"gofumpt":true`, `"capabilities":{}`,
			opened(1, "fold/b.go", "go", 1, formattedBroken), formatOf(2, "fold/b.go"), stop),
	}
}

// formattedTexts are the Go texts a random session starts from.
var formattedTexts = []string{foldedOnDisk, foldedClauses, foldedReturns, symbolledShapes, formattedMessy,
	formattedWide, formattedCRLF, formattedDecls, formattedBroken, "package fold\n", ""}

// formattedPieces are what a random edit of a text puts in.
var formattedPieces = []string{" ", "  ", "\t", "\n", "\n\n", "\r\n", ";", "{", "}", "(", ")", "x", "é", "\U0001F600",
	"// c\n", "/* c */", "import \"fmt\"\n", "var z = 1\n", "func g() {}\n", "\"", ",", "require x v1.0.0\n", "go 1.21\n"}

// formattedMutated is text with up to most random edits: pieces put
// in, bytes taken out, and runs of white space doubled or dropped.
func formattedMutated(rng *rand.Rand, text string, most int) string {
	for n := rng.Intn(most + 1); n > 0; n-- {
		at := 0
		if len(text) > 0 {
			at = rng.Intn(len(text) + 1)
		}
		switch rng.Intn(3) {
		case 0:
			text = text[:at] + pick(rng, formattedPieces) + text[at:]
		case 1:
			if at < len(text) {
				text = text[:at] + text[at+1:]
			}
		default:
			text = text[:at] + strings.Repeat(" ", 1+rng.Intn(3)) + text[at:]
		}
	}
	return strings.ToValidUTF8(text, "�")
}

// formattedSession is a session built at random in which an editor
// opens and changes Go, go.mod and go.work files and asks for the
// edits that format them, in a folder whose packages load or do not.
func formattedSession(rng *rand.Rand) []step {
	world := foldedWorlds[rng.Intn(len(foldedWorlds))]
	s := loading(noList, noList)
	if rng.Intn(2) == 0 {
		s = loading(goodSizes, reply{out: farPackage + builtinPackage})
	}
	options := `"diagnosticsDelay":"` + pick(rng, fileDelays) + `"`
	steps := viewed([]string{world.folder}, options, `"capabilities":{}`)
	steps[0] = tool(s)
	// Only a workspace view takes a go.work that opens; elsewhere it
	// would bring a view of its own, which rgopls does not make yet.
	// Likewise a go.mod that opens where the disk has none.
	names := world.files
	switch world.folder {
	case "work":
		names = append(names, "work/go.work")
	case "fold", "mod":
		names = append(names, world.folder+"/go.mod")
	}
	disk := []string{"fold/f.go", "fold/bad.go", "fold/testdata/go.mod", "fold/go.mod", "fold/go.work", "work/go.mod", "sub/go.mod", "fold/none.go", "mod/go.mod", "work/go.work", "fold/f.txt"}
	version := map[string]int{}
	text := func(name string) string {
		switch {
		case strings.HasSuffix(name, ".mod"):
			return formattedMutated(rng, pick(rng, []string{formattedMod, "module example.com/fold\n", ""}), 6)
		case strings.HasSuffix(name, ".work"):
			return formattedMutated(rng, pick(rng, []string{formattedWork, "go 1.27\n"}), 6)
		}
		return formattedMutated(rng, pick(rng, formattedTexts), 1+rng.Intn(12))
	}
	lang := func(name string) string {
		switch {
		case strings.HasSuffix(name, ".mod"):
			return "go.mod"
		case strings.HasSuffix(name, ".work"):
			return "go.work"
		}
		return "go"
	}
	id := 10
	for n := 2 + rng.Intn(7); n > 0; n-- {
		id++
		name := pick(rng, names)
		switch roll := rng.Intn(10); {
		case roll < 3:
			version[name] = 1
			steps = append(steps, opened(id, name, lang(name), 1, text(name)))
		case roll < 5:
			version[name]++
			steps = append(steps, edited(id, name, version[name], whole(text(name))))
		case roll < 6:
			steps = append(steps, shut(id, name))
		case roll < 9:
			steps = append(steps, formatOf(id, name))
		default:
			steps = append(steps, formatOf(id, pick(rng, disk)))
		}
	}
	if rng.Intn(3) > 0 {
		steps = append(steps, call("s", "shutdown"))
	}
	return steps
}
