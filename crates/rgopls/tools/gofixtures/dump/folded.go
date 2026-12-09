package main

import (
	"math/rand"
	"strings"
)

// What the files of the module fold hold on disk: one with a comment
// and brackets on several lines, and one with a syntax error.
const (
	foldedOnDisk  = "package fold\n\n// F folds.\n// It does.\nfunc F() {\n\tprintln(\n\t\t1,\n\t)\n}\n"
	foldedBroken  = "package fold\n\nfunc H() {\n"
	foldedClauses = "package fold\n\nimport (\n\t\"fmt\"\n)\n\nfunc F(x int) {\n\tswitch x {\n\tcase 1:\n\t\tfmt.Println(\n\t\t\tx)\n\t}\n}\n"
	foldedReturns = "package fold\r\n\r\n/* a\r\n b */\r\nvar s = `x\r\ny`\r\n"
)

// uriOf is the URI of the file name: one in the directory of the
// session, or the file itself for a name that starts with a slash.
func uriOf(name string) string {
	if strings.HasPrefix(name, "/") {
		return "file://" + name
	}
	return in(name)
}

// foldOf asks for the folding ranges of the file name.
func foldOf(id any, name string) step {
	return call(id, "textDocument/foldingRange", `{"textDocument":{"uri":"`+uriOf(name)+`"}}`)
}

// foldedSeeds are sessions in which an editor asks for the folding
// ranges of files: with and without a view, of files that are open
// and of files on disk, of files that are no Go files and files that
// cannot be read, and of files that only a later view has.
func foldedSeeds() [][]step {
	stop := call("s", "shutdown")
	plain := `"capabilities":{}`
	lines := `"capabilities":{"textDocument":{"foldingRange":{"lineFoldingOnly":true}}}`
	watching := `"clientInfo":{"name":"Visual Studio Code"},"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}`
	// An editor that takes patterns below a directory of its own
	// still folds any text.
	relative := `"clientInfo":{"name":"Visual Studio Code"},"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true,"relativePatternSupport":true}}}`
	soon := `"diagnosticsDelay":"20ms"`
	later := `"diagnosticsDelay":"1h"`
	null := answering(`"result":null`)
	fold := []string{"fold"}
	lists := func(packages string) standIn { return loading(goodSizes, reply{out: packages}) }
	with := func(s standIn, names []string, options, caps string, steps ...step) []step {
		session := viewed(names, options, caps, steps...)
		session[0] = tool(s)
		return session
	}
	far := lists(farPackage + builtinPackage)
	const madeUp = `{"ImportPath":"command-line-arguments","Dir":"/far/q","Name":"q","GoFiles":["q.go"],"CompiledGoFiles":["q.go"]}` + "\n"
	const f = "fold/f.go"
	return [][]step{
		// Without a view there is nothing to ask, in every state.
		{foldOf("a", f), initialize, foldOf("b", f), initialized, foldOf("c", f),
			opened(3, f, "go", 1, foldedOnDisk), foldOf("d", f), shutdown, foldOf("e", f)},
		// A file on disk, for an editor that folds any text and for
		// one that folds whole lines, and no view after the shutdown.
		viewed(fold, soon, plain, foldOf(1, f), foldOf(2, f), stop, foldOf(3, f)),
		viewed(fold, soon, lines, foldOf(1, f), stop),
		viewed(fold, soon, `"capabilities":{"textDocument":{"foldingRange":{"lineFoldingOnly":false,"rangeLimit":1}}}`, foldOf(1, f), stop),
		// A file with a syntax error, files that cannot be read, and
		// files that are no Go files by their names.
		viewed(fold, soon, plain, foldOf(1, "fold/bad.go"), foldOf(2, "fold/none.go"), foldOf(3, "fold/dir.go"),
			foldOf(4, "fold/f.txt"), foldOf(5, "fold/go.mod"), foldOf(6, "fold"), foldOf(7, "fold/none"), foldOf(8, "b.txt"), stop),
		// What the editor calls an open file counts before its name.
		viewed(fold, soon, lines,
			opened(1, "fold/f.txt", "go", 1, foldedOnDisk), foldOf(2, "fold/f.txt"),
			opened(3, f, "gotmpl", 1, foldedOnDisk), foldOf(4, f),
			opened(5, "fold/g.go", "plaintext", 1, foldedClauses), foldOf(6, "fold/g.go"),
			opened(7, "fold/h", "go", 1, foldedClauses), foldOf(8, "fold/h"), stop),
		// The text the editor has, after each change, and the disk
		// again once the file is closed.
		viewed(fold, soon, plain,
			opened(1, f, "go", 1, foldedClauses), foldOf(2, f),
			edited(3, f, 2, whole(foldedBroken)), foldOf(4, f),
			edited(5, f, 3, whole(foldedReturns)), foldOf(6, f),
			edited(7, f, 4, span(0, 0, 0, 0, "// a\n// b\n")), foldOf(8, f),
			shut(9, f), foldOf(10, f), stop),
		viewed(fold, later, lines,
			opened(1, f, "go", 1, foldedClauses), foldOf(2, f),
			edited(3, f, 2, whole(foldedReturns)), foldOf(4, f), stop),
		// A file under another name, and one under a name that is no
		// path of it.
		viewed(fold, soon, plain, opened(1, f, "go", 1, foldedClauses), foldOf(2, "fold/../fold/f.go"), foldOf(3, "fold/./f.go"), stop),
		// A file outside the folder is asked of the first view, which
		// comes to know its directory, as an editor that watches
		// directories one by one is told at the next change.
		viewed(fold, soon, watching, result(1, "null"),
			foldOf(5, "src/g/g.go"), opened(6, f, "go", 1, foldedOnDisk), null, null,
			foldOf(7, "fold/p/none.go"), shut(8, f), null, null, stop),
		viewed([]string{"mod", "fold"}, soon, relative, result(1, "null"),
			foldOf(5, f), foldOf(6, "mod/a.go"), foldOf(7, "src/g/g.go"), opened(8, f, "go", 1, foldedOnDisk), null, null, stop),
		// A view that loaded a package of the file is the view of a
		// file outside all folders, and the views after it are not
		// asked to load: the sums of a module that an editor opens
		// as they are on disk make its view load anew.
		with(far, []string{"mod", "two/in"}, later, plain,
			opened(1, "two/in/go.sum", "go.sum", 1, sumsOnDisk),
			foldOf(3, "/far/q/../p/p.go"), foldOf(4, "/goroot/src/builtin/builtin.go"), foldOf(5, "src/g/g.go"), stop),
		with(far, []string{"two/in", "mod"}, later, plain,
			opened(1, "two/in/go.sum", "go.sum", 1, sumsOnDisk),
			foldOf(3, "/far/p/p.go"), stop),
		with(far, fold, soon, lines, foldOf(1, f), opened(2, f, "go", 1, foldedClauses), foldOf(3, f), foldOf(4, "/far/p/p.go"), stop),
		// A view of one directory.
		viewed([]string{"sub"}, soon, plain, foldOf(1, f), opened(2, "sub/x.go", "go", 1, foldedOnDisk), foldOf(3, "sub/x.go"), stop),
		// A name that is no clean path is asked of the view of the
		// file it names, which comes to know the directory.
		viewed([]string{"fold", "mod"}, soon, watching, result(1, "null"),
			foldOf(5, "fold/../mod/x/x.go"), opened(6, f, "go", 1, foldedOnDisk), null, null, stop),
		// A file below a folder whose view is of one directory is
		// asked of the first view, which has no directory of the
		// file to watch.
		viewed([]string{"fold", "sub"}, soon, watching, result(1, "null"),
			foldOf(5, "sub/deep/none.go"), opened(6, f, "go", 1, foldedOnDisk), stop),
		// A file that was asked about is not new to the view when it
		// is opened under the same name: the package that lacks an
		// import is not asked for again.
		with(lists(lackingList), fold, soon, plain, foldOf(1, "fold/../fold/f.go"), opened(2, "fold/../fold/f.go", "go", 1, foldedOnDisk), stop),
		with(lists(lackingList), fold, soon, plain, foldOf(1, f), opened(2, "fold/../fold/f.go", "go", 1, foldedOnDisk), stop),
		// A package that the go command makes up for a file is no
		// reason to stop at a view: the views after it load.
		with(lists(madeUp+builtinPackage), []string{"mod", "two/in"}, later, plain,
			opened(1, "two/in/go.sum", "go.sum", 1, sumsOnDisk), foldOf(3, "/far/q/q.go"), stop),
	}
}

// What a session about folding ranges draws from: the folder with
// the files an editor may open there, what it may ask about besides,
// and what a file may say.
var (
	foldedWorlds = []landedWorld{
		{"fold", []string{"fold/f.go", "fold/g.go", "fold/f.txt", "src/g/g.go", "fold/../fold/f.go"}},
		{"mod", []string{"mod/a.go", "mod/x/x.go", "fold/f.go"}},
		{"sub", []string{"sub/x.go", "fold/f.go"}},
		{"work", []string{"work/m/m.go", "fold/f.go"}},
	}
	foldedOthers = []string{"fold/f.go", "fold/bad.go", "fold/none.go", "fold/dir.go", "b.txt", "fold/go.mod", "fold", "fold/../fold/f.go",
		"/far/p/p.go", "/goroot/src/builtin/builtin.go", "mod/a.go", "sub/none.go"}
	foldedTexts = []string{foldedOnDisk, foldedOnDisk, foldedClauses, foldedClauses, foldedReturns, foldedBroken, "package fold\n", ""}
)

// foldedSession is a session built at random in which an editor
// opens, changes and closes files and asks for their folding ranges
// between, in a folder whose packages load or do not.
func foldedSession(rng *rand.Rand) []step {
	world := foldedWorlds[rng.Intn(len(foldedWorlds))]
	s := loading(noList, noList)
	if rng.Intn(2) == 0 {
		s = loading(goodSizes, reply{out: farPackage + builtinPackage})
	}
	options := `"diagnosticsDelay":"` + pick(rng, fileDelays) + `"`
	caps := `"capabilities":{}`
	if rng.Intn(2) == 0 {
		caps = `"capabilities":{"textDocument":{"foldingRange":{"lineFoldingOnly":true}}}`
	}
	steps := viewed([]string{world.folder}, options, caps)
	steps[0] = tool(s)
	version := map[string]int{}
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
			steps = append(steps, opened(id, name, lang, 1, pick(rng, foldedTexts)))
		case roll < 4:
			version[name]++
			steps = append(steps, edited(id, name, version[name], whole(pick(rng, foldedTexts))))
		case roll < 5:
			steps = append(steps, shut(id, name))
		case roll < 8:
			steps = append(steps, foldOf(id, name))
		default:
			steps = append(steps, foldOf(id, pick(rng, foldedOthers)))
		}
	}
	if rng.Intn(3) > 0 {
		steps = append(steps, call("s", "shutdown"))
		if rng.Intn(3) == 0 {
			steps = append(steps, foldOf("z", pick(rng, world.files)))
		}
	}
	return steps
}
