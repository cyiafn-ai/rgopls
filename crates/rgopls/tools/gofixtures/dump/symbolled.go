package main

import "math/rand"

// symbolsOf asks for the document symbols of the file name.
func symbolsOf(id any, name string) step {
	return call(id, "textDocument/documentSymbol", `{"textDocument":{"uri":"`+uriOf(name)+`"}}`)
}

// Capabilities with which gopls answers a tree of symbols, and without
// which it answers a flat list of the top ones.
const (
	symbolledTree = `"capabilities":{"textDocument":{"documentSymbol":{"hierarchicalDocumentSymbolSupport":true}}}`
	symbolledFlat = `"capabilities":{"textDocument":{"documentSymbol":{"hierarchicalDocumentSymbolSupport":false}}}`
)

// symbolledShapes is a Go file with every kind of symbol gopls names.
var symbolledShapes = "package fold\n\nimport \"io\"\n\nconst (\n\tA, _ = 1, 2\n\tB int = 3\n)\n\nvar v, w []map[string]int\n\n" +
	"type (\n\tS struct {\n\t\tio.Reader\n\t\t*T\n\t\tx, y int\n\t\tz struct{ q int }\n\t}\n\tT[P any] interface {\n\t\tio.Writer\n\t\tM(int) error\n\t}\n\tU = func()\n\tE struct{}\n\tI interface{}\n)\n\n" +
	"func (s *S) Get() int { return s.x }\n\nfunc (T[P]) N() {}\n\nfunc _() {}\n\nfunc F[K comparable](k K) (r K) { return k }\n"

// symbolledSeeds are sessions in which an editor asks for document
// symbols: in every state of the session, of files on disk and open,
// of files that cannot be read or are no Go files by their kind, of
// files with syntax errors, as a tree and as a flat list.
func symbolledSeeds() [][]step {
	stop := call("s", "shutdown")
	soon := `"diagnosticsDelay":"20ms"`
	fold := []string{"fold"}
	const f = "fold/f.go"
	return [][]step{
		// Without a view there is nothing to ask, in every state.
		{symbolsOf("a", f), initialize, symbolsOf("b", f), initialized, symbolsOf("c", f),
			opened(3, f, "go", 1, foldedOnDisk), symbolsOf("d", f), shutdown, symbolsOf("e", f)},
		// A file on disk and open, as a tree, as a flat list, and with
		// the capability left out.
		viewed(fold, soon, symbolledTree, symbolsOf(1, f), opened(2, "fold/s.go", "go", 1, symbolledShapes),
			symbolsOf(3, "fold/s.go"), stop, symbolsOf(4, f)),
		viewed(fold, soon, symbolledFlat, symbolsOf(1, f), opened(2, "fold/s.go", "go", 1, symbolledShapes),
			symbolsOf(3, "fold/s.go"), opened(4, "fold/e.go", "go", 1, "package fold\n"), symbolsOf(5, "fold/e.go"),
			symbolsOf(6, "fold/%66.go"), symbolsOf(7, "fold/s%2Ego"), stop),
		viewed(fold, soon, `"capabilities":{}`, opened(1, "fold/s.go", "go", 1, symbolledShapes), symbolsOf(2, "fold/s.go"), stop),
		// Files that are no Go files, files that cannot be read, and a
		// template by the setting.
		viewed(fold, soon, symbolledTree, symbolsOf(1, "fold/none.go"), symbolsOf(2, "fold/dir.go"),
			symbolsOf(3, "fold/f.txt"), symbolsOf(4, "fold/go.mod"), symbolsOf(5, "fold"),
			symbolsOf(6, "fold/none"), symbolsOf(7, "b.txt"), symbolsOf(8, "fold/x.s"),
			symbolsOf(9, "fold/go.sum"), symbolsOf(10, "fold/go.work"), stop),
		viewed(fold, soon+`,"templateExtensions":["foo",""]`, symbolledTree, symbolsOf(1, "fold/a.foo"),
			symbolsOf(2, "fold/f.txt"), stop),
		// Files with syntax errors, which gopls mends first.
		viewed(fold, soon, symbolledTree,
			opened(3, "fold/b.go", "go", 1, "package fold\n\nfunc f() {\n\tif x\n\tdefer y.\n\tz.\n}\n\ntype T struct {\n\ta int\n"),
			symbolsOf(4, "fold/b.go"),
			edited(5, "fold/b.go", 2, whole("package fold\n\nvar x = []int\n\nfunc (a.b) M(\n\ntype I interface { M(; N() }\n")),
			symbolsOf(6, "fold/b.go"), stop),
		// What the editor calls an open file counts before its name.
		viewed(fold, soon, symbolledTree,
			opened(1, "fold/f.txt", "go", 1, foldedClauses), symbolsOf(2, "fold/f.txt"),
			opened(3, f, "gotmpl", 1, foldedOnDisk), symbolsOf(4, f),
			opened(5, "fold/g.go", "plaintext", 1, foldedClauses), symbolsOf(6, "fold/g.go"),
			opened(7, "fold/h", "go", 1, foldedClauses), symbolsOf(8, "fold/h"), stop),
		// The text the editor has after each change, in UTF-16, and the
		// disk once the file is closed.
		viewed(fold, soon, symbolledTree,
			opened(1, f, "go", 1, foldedClauses), symbolsOf(2, f),
			edited(3, f, 2, whole("package fold\n\nvar \U0001F600é, ö = 1, 2\n\ntype ü struct{ ß int }\n")), symbolsOf(4, f),
			shut(5, f), symbolsOf(6, f), stop),
	}
}

// symbolledTexts are what a session about document symbols opens and
// writes: texts with and without syntax errors.
var symbolledTexts = []string{foldedOnDisk, foldedClauses, foldedReturns, symbolledShapes, "package fold\n",
	"package fold\n\nvar \U0001F600é = 1\n", "package fold\n\nfunc f() {\n\tif x\n\tdefer y.\n\tz.\n}\n\ntype T struct {\n\ta int\n"}

// symbolledSession is a session built at random in which an editor
// opens, changes and closes files and asks for their document symbols
// between, in a folder whose packages load or do not.
func symbolledSession(rng *rand.Rand) []step {
	world := foldedWorlds[rng.Intn(len(foldedWorlds))]
	s := loading(noList, noList)
	if rng.Intn(2) == 0 {
		s = loading(goodSizes, reply{out: farPackage + builtinPackage})
	}
	options := `"diagnosticsDelay":"` + pick(rng, fileDelays) + `"`
	steps := viewed([]string{world.folder}, options, pick(rng, []string{symbolledTree, symbolledFlat, `"capabilities":{}`}))
	steps[0] = tool(s)
	version := map[string]int{}
	others := []string{}
	for _, name := range foldedOthers {
		if name != "fold/bad.go" {
			others = append(others, name)
		}
	}
	id := 10
	for n := 2 + rng.Intn(7); n > 0; n-- {
		id++
		name := pick(rng, world.files)
		switch roll := rng.Intn(10); {
		case roll < 2:
			version[name] = 1
			lang := "go"
			if rng.Intn(8) == 0 {
				lang = pick(rng, []string{"plaintext", "gotmpl", "go.mod"})
			}
			steps = append(steps, opened(id, name, lang, 1, pick(rng, symbolledTexts)))
		case roll < 4:
			version[name]++
			steps = append(steps, edited(id, name, version[name], whole(pick(rng, symbolledTexts))))
		case roll < 5:
			steps = append(steps, shut(id, name))
		case roll < 8:
			steps = append(steps, symbolsOf(id, name))
		default:
			steps = append(steps, symbolsOf(id, pick(rng, others)))
		}
	}
	if rng.Intn(3) > 0 {
		steps = append(steps, call("s", "shutdown"))
	}
	return steps
}
