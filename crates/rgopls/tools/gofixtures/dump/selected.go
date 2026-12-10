package main

import (
	"fmt"
	"math/rand"
	"strings"
)

// selectAt asks for the selection ranges of the file name at the
// positions, each line:character, or with positions "" for none.
func selectAt(id any, name string, positions ...string) step {
	list := make([]string, len(positions))
	for i, at := range positions {
		line, character, _ := strings.Cut(at, ":")
		list[i] = `{"line":` + line + `,"character":` + character + `}`
	}
	return call(id, "textDocument/selectionRange", `{"textDocument":{"uri":"`+uriOf(name)+`"},"positions":[`+strings.Join(list, ",")+`]}`)
}

// selectedDeep is a Go file whose one expression is in so many
// parentheses that the answer for a place deep inside is too deep for
// Go's encoding of JSON.
var selectedDeep = "package fold\n\nvar x = " + strings.Repeat("(", 10010) + "1" + strings.Repeat(")", 10010) + "\n"

// selectedSeeds are sessions in which an editor asks for selection
// ranges: in every state of the session, of files on disk and open,
// of files that are no Go files by their kind, at positions outside
// the file, and so deep that gopls cannot answer.
func selectedSeeds() [][]step {
	stop := call("s", "shutdown")
	plain := `"capabilities":{}`
	soon := `"diagnosticsDelay":"20ms"`
	fold := []string{"fold"}
	const f = "fold/f.go"
	deep := make([]step, 0, 16)
	deep = append(deep, opened(1, "fold/deep.go", "go", 1, selectedDeep))
	// The answer for the 9,993rd parenthesis is 10,000 levels deep, and
	// the response around it one more; from the 9,994th on the answer
	// itself is too deep. gopls answers neither. An answer that is not
	// too deep is too long to keep here: crates/jsonrpc tests one.
	for _, k := range []int{9993, 9994, 10002} {
		deep = append(deep, selectAt(fmt.Sprintf("unanswered%d", k), "fold/deep.go", fmt.Sprintf("2:%d", 8+k)))
	}
	deep = append(deep, selectAt("shallow", "fold/deep.go", "0:0", "2:5"), stop)
	return [][]step{
		// Without a view there is nothing to ask, in every state.
		{selectAt("a", f, "0:0"), initialize, selectAt("b", f, "0:0"), initialized, selectAt("c", f, "0:0"),
			opened(3, f, "go", 1, foldedOnDisk), selectAt("d", f, "0:0"), shutdown, selectAt("e", f, "0:0")},
		// A file on disk at many places, at none, at places that are
		// not in it, and with no list of places at all.
		viewed(fold, soon, plain,
			selectAt(1, f, "0:0", "4:6", "6:3", "9:0", "2:4", "5:9"), selectAt(2, f), selectAt(3, f, "10:0"),
			selectAt(4, f, "9:1"), selectAt(5, f, "2:200"), selectAt(6, f, "1:0", "12:0"),
			call(7, "textDocument/selectionRange", `{"textDocument":{"uri":"`+uriOf(f)+`"}}`),
			call(8, "textDocument/selectionRange", `{"textDocument":{"uri":"`+uriOf(f)+`"},"positions":null}`),
			stop, selectAt(9, f, "0:0")),
		// Files that are no Go files, files that cannot be read, and a
		// template by the setting, with and without its dot. No file
		// of the folder is a template, which gopls would look into.
		viewed(fold, soon, plain, selectAt(1, "fold/none.go", "0:0"), selectAt(2, "fold/dir.go", "0:0"),
			selectAt(3, "fold/f.txt", "0:0"), selectAt(4, "fold/go.mod", "0:0"), selectAt(5, "fold", "0:0"),
			selectAt(6, "fold/none", "0:0"), selectAt(7, "b.txt", "0:0"), selectAt(8, "fold/x.s", "0:0"),
			selectAt(9, "fold/go.sum", "0:0"), selectAt(10, "fold/go.work", "0:0"), stop),
		viewed(fold, soon+`,"templateExtensions":["foo",""]`, plain, selectAt(1, "fold/a.foo", "0:0"),
			selectAt(2, "fold/none", "0:0"), selectAt(3, "fold/f.txt", "0:0"), stop),
		viewed(fold, soon+`,"templateExtensions":[".foo"]`, plain, selectAt(1, "fold/a.foo", "0:0"), stop),
		// Files with syntax errors, which gopls mends first: one whose
		// braces it adds, and one whose positions move with what it adds
		// to the text. An empty file is left out: gopls's error for it
		// names a position of its file set, which differs between runs.
		viewed(fold, soon, plain,
			opened(3, "fold/b.go", "go", 1, "package fold\n\nfunc f() {\n\tif x\n\tdefer y.\n\tz.\n}\n"),
			selectAt(4, "fold/b.go", "3:4", "3:5", "4:8", "4:9", "5:3", "6:0", "1:0"),
			edited(5, "fold/b.go", 2, whole("package fold\n\nfunc f() {\n\tfor i := 0; i < n\n\ta := []int\n\tswitch {\n\tdef\n}\n")),
			selectAt(6, "fold/b.go", "3:9", "3:18", "4:9", "4:11", "6:2", "7:0"), stop),
		// What the editor calls an open file counts before its name.
		viewed(fold, soon, plain,
			opened(1, "fold/f.txt", "go", 1, foldedClauses), selectAt(2, "fold/f.txt", "8:3", "11:2"),
			opened(3, f, "gotmpl", 1, foldedOnDisk), selectAt(4, f, "0:0"),
			opened(5, "fold/g.go", "plaintext", 1, foldedClauses), selectAt(6, "fold/g.go", "0:0"),
			opened(7, "fold/h", "go", 1, foldedClauses), selectAt(8, "fold/h", "9:5"), stop),
		// The text the editor has, after each change, in UTF-16 and
		// with carriage returns, and the disk once the file is closed.
		viewed(fold, soon, plain,
			opened(1, f, "go", 1, foldedClauses), selectAt(2, f, "9:4", "6:12"),
			edited(3, f, 2, whole(foldedReturns)), selectAt(4, f, "4:9", "2:1", "4:10", "3:0"),
			edited(5, f, 3, whole("package fold\n\nvar s = \"\U0001F600é\" + x\n")), selectAt(6, f, "2:9", "2:10", "2:11", "2:12", "2:14", "2:16"),
			shut(7, f), selectAt(8, f, "5:0"), stop),
		// Places so deep that the answer cannot be written.
		viewed(fold, soon, plain, deep...),
	}
}

// What a session about selection ranges draws from: texts with and without
// syntax errors, and places in them and outside.
var (
	selectedTexts = []string{foldedOnDisk, foldedClauses, foldedReturns, "package fold\n", "package fold\n\nvar s = \"\U0001F600é\" + x\n",
		"package fold\n\nfunc f() {\n\tif x\n\tdefer y.\n\tz.\n}\n"}
	selectedPositions = []string{"0:0", "0:3", "2:4", "4:6", "5:2", "6:3", "8:3", "9:5", "11:2", "2:200", "40:0", "3:1"}
)

// selectedSession is a session built at random in which an editor
// opens, changes and closes files and asks for their selection ranges
// between, in a folder whose packages load or do not.
func selectedSession(rng *rand.Rand) []step {
	world := foldedWorlds[rng.Intn(len(foldedWorlds))]
	s := loading(noList, noList)
	if rng.Intn(2) == 0 {
		s = loading(goodSizes, reply{out: farPackage + builtinPackage})
	}
	options := `"diagnosticsDelay":"` + pick(rng, fileDelays) + `"`
	steps := viewed([]string{world.folder}, options, `"capabilities":{}`)
	steps[0] = tool(s)
	version := map[string]int{}
	id := 10
	ask := func(name string) step {
		positions := make([]string, rng.Intn(4))
		for i := range positions {
			positions[i] = pick(rng, selectedPositions)
		}
		return selectAt(id, name, positions...)
	}
	others := []string{}
	for _, name := range foldedOthers {
		if name != "fold/bad.go" {
			others = append(others, name)
		}
	}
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
			steps = append(steps, opened(id, name, lang, 1, pick(rng, selectedTexts)))
		case roll < 4:
			version[name]++
			steps = append(steps, edited(id, name, version[name], whole(pick(rng, selectedTexts))))
		case roll < 5:
			steps = append(steps, shut(id, name))
		case roll < 8:
			steps = append(steps, ask(name))
		default:
			steps = append(steps, ask(pick(rng, others)))
		}
	}
	if rng.Intn(3) > 0 {
		steps = append(steps, call("s", "shutdown"))
	}
	return steps
}
