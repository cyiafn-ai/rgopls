package main

import (
	"fmt"
	"math/rand"
	"strings"
)

// fileSeeds are sessions in which an editor opens, changes, saves and
// closes files while folders have views whose packages do not load:
// the go command tells the Go environment of a folder and fails at
// every list. gopls diagnoses each change twice, at once for the files
// that changed and in full after the setting diagnosticsDelay, unless
// that is zero.
func fileSeeds() [][]step {
	stop := call("s", "shutdown")
	failing := loading(noList, noList)
	plain := `"capabilities":{}`
	// A session with the folders named, the settings options and the
	// capabilities caps.
	with := func(names []string, options, caps string, steps ...step) []step {
		folders := ""
		for i, name := range names {
			if i > 0 {
				folders += ","
			}
			folders += folder(in(name), name)
		}
		members := `"workspaceFolders":[` + folders + `],`
		if options != "" {
			members += `"initializationOptions":{` + options + `},`
		}
		first := []step{tool(failing), call("i", "initialize", "{"+members+caps+"}"), initialized}
		return append(first, steps...)
	}
	now := `"diagnosticsDelay":"0s"`
	soon := `"diagnosticsDelay":"20ms"`
	mod := []string{"mod"}
	life := []step{
		opened(1, "mod/a.go", "go", 1, "package mod\n"),
		edited(2, "mod/a.go", 2, whole("package mod\n\nvar X int\n")),
		saved(3, "mod/a.go"),
		shut(4, "mod/a.go"),
		stop,
	}
	const a = "package mod\n"
	reports := `"capabilities":{"window":{"workDoneProgress":true}}`
	made := func(id int) step { return result(id, "null") }
	cancel := func(id int, token string) step {
		return call(id, "window/workDoneProgress/cancel", `{"token":"`+token+`"}`)
	}
	gopath := standIn{env: gopathEnv, tags: goodTags, version: goodVersion, sizes: noList, packages: noList}
	return [][]step{
		// The life of one file of a module, with the delay gopls
		// has by itself, with none and with a short one.
		with(mod, "", plain, life...),
		with(mod, now, plain, life...),
		with(mod, soon, plain, life...),
		// A file that is not on disk, and one in a folder without a
		// module.
		with(mod, now, plain, opened(1, "mod/new.go", "go", 1, "package mod\n"), shut(2, "mod/new.go"), stop),
		with([]string{"sub"}, soon, plain, opened(1, "sub/x.go", "go", 1, "package x\n"), edited(2, "sub/x.go", 2, whole("package y\n")), shut(3, "sub/x.go"), stop),
		// A module file, a text file outside every folder, and a Go
		// file outside every folder.
		with(mod, soon, plain, opened(1, "mod/go.mod", "go.mod", 1, "module example.com/mod\n"), shut(2, "mod/go.mod"), stop),
		with(mod, soon, plain, opened(1, "b.txt", "plaintext", 1, "one\n"), shut(2, "b.txt"), stop),
		with(mod, soon, plain, opened(1, "src/g/g.go", "go", 1, "package g\n"), shut(2, "src/g/g.go"), stop),
		// Two files, closed one after the other.
		with(mod, soon, plain,
			opened(1, "mod/a.go", "go", 1, "package mod\n"), opened(2, "mod/b.go", "go", 1, "package mod\n"),
			shut(3, "mod/a.go"), shut(4, "mod/b.go"), stop),
		// Changes that may give a file another package: its name,
		// an import that comes and one that goes, a build constraint.
		with(mod, soon, plain,
			opened(1, "mod/a.go", "go", 1, "package mod\n"),
			edited(2, "mod/a.go", 2, whole("package other\n")),
			edited(3, "mod/a.go", 3, whole("package other\n\nimport \"fmt\"\n")),
			edited(4, "mod/a.go", 4, whole("package other\n\nimport \"fmt\"\n\nvar X = fmt.Sprint()\n")),
			edited(5, "mod/a.go", 5, whole("package other\n\nvar X = 1\n")),
			edited(6, "mod/a.go", 6, whole("//go:build linux\n\npackage other\n\nvar X = 1\n")),
			edited(7, "mod/a.go", 7, whole("//go:build linux\n\npackage other\n\nvar X = 2\n")),
			stop),
		// A file without a package clause, and one whose clause
		// does not parse.
		with(mod, soon, plain,
			opened(1, "mod/a.go", "go", 1, ""), edited(2, "mod/a.go", 2, whole("package\n")),
			edited(3, "mod/a.go", 3, whole("package mod\n")), edited(4, "mod/a.go", 4, whole("package mod\nimport (\n")), stop),
		// An editor that hears of all work, and one that shows
		// progress.
		with(mod, soon+`,"verboseWorkDoneProgress":true`, plain, life...),
		// The error of the load is work under a token of its own,
		// which nobody can cancel while it goes on and nobody knows
		// afterwards.
		with(mod, soon, reports, made(1),
			opened(7, "mod/a.go", "go", 1, a), made(2),
			cancel(8, "$2"), cancel(9, "$1"),
			edited(10, "mod/a.go", 2, whole("package mod\n\nvar X int\n")),
			shut(11, "mod/a.go"), cancel(12, "$2"), stop),
		with(mod, now, reports, made(1), opened(7, "mod/a.go", "go", 1, a), made(2), shut(8, "mod/a.go"), stop),
		// An editor that refuses the token is told nothing of the
		// error.
		with(mod, soon, reports, made(1),
			opened(7, "mod/a.go", "go", 1, a), refusal(2, 7, "no token"),
			edited(8, "mod/a.go", 2, whole("package mod\n\nvar X int\n")), shut(9, "mod/a.go"), stop),
		// One that shows progress and hears of all work makes a
		// token for each change too.
		with(mod, soon+`,"verboseWorkDoneProgress":true`, reports, made(1), made(2),
			opened(7, "mod/a.go", "go", 1, a), made(3), made(4),
			edited(8, "mod/a.go", 2, whole("package mod\n\nvar X int\n")), made(5),
			shut(9, "mod/a.go"), made(6), stop),
		// Two views, a file in each.
		with([]string{"mod", "two"}, soon, plain,
			opened(1, "mod/a.go", "go", 1, "package mod\n"), opened(2, "two/t.go", "go", 1, "package two\n"),
			shut(3, "mod/a.go"), shut(4, "two/t.go"), stop),
		// A file that says it is generated.
		with(mod, soon, plain,
			opened(1, "mod/a.go", "go", 1, "// Code generated by x. DO NOT EDIT.\n\npackage mod\n"),
			edited(2, "mod/a.go", 2, whole("// Code generated by x. DO NOT EDIT.\n\npackage mod\n\nvar X int\n")),
			edited(3, "mod/a.go", 3, whole("// Code generated by x. DO NOT EDIT.\n\npackage mod\n")), stop),
		// Diagnosis on save alone.
		with(mod, soon+`,"diagnosticsTrigger":"Save"`, plain, life...),
		// What gopls refuses of a file that is not open.
		with(mod, soon, plain, edited(1, "mod/a.go", 2, whole("package mod\n")), saved(2, "mod/a.go"), shut(3, "mod/a.go"), stop),
		// A Go file in another language, and a text file as Go.
		with(mod, soon, plain, opened(1, "mod/a.go", "plaintext", 1, "package mod\n"), opened(2, "mod/t.txt", "go", 1, "package mod\n"), stop),
		// A file that is on disk with the text it is opened with, and
		// then with another.
		with(mod, soon, plain, opened(1, "mod/a.go", "go", 1, "package mod\n"), shut(2, "mod/a.go"), opened(3, "mod/a.go", "go", 1, "package mod\n\nvar X int\n"), stop),
		// A module file that is open with another text than the disk
		// has: when it is closed, the packages are asked for anew.
		with(mod, soon, plain,
			opened(1, "mod/a.go", "go", 1, a), opened(2, "mod/go.mod", "go.mod", 1, "module example.com/other\n"),
			shut(3, "mod/go.mod"), shut(4, "mod/a.go"), stop),
		// One that does not parse, one that names no module, and one
		// that is fine again.
		with(mod, soon, plain,
			opened(1, "mod/go.mod", "go.mod", 1, "module example.com/mod\n\nrequire (\n"),
			edited(2, "mod/go.mod", 2, whole("go 1.27\n")),
			edited(3, "mod/go.mod", 3, whole("module example.com/mod\n")),
			shut(4, "mod/go.mod"), stop),
		with(mod, soon, plain, opened(1, "mod/a.go", "go", 1, a), opened(2, "mod/go.mod", "go.mod", 1, "go 1.27\n"), shut(3, "mod/go.mod"), stop),
		// A workspace, with a file of its module and its own file.
		with([]string{"work"}, soon, plain,
			opened(1, "work/m/m.go", "go", 1, "package m\n"), opened(2, "work/go.work", "go.work", 1, "go 1.27\n\nuse ./m\n"),
			shut(3, "work/go.work"), shut(4, "work/m/m.go"), stop),
		// Folders whose module file does not parse or names nothing.
		with([]string{"bad"}, soon, plain, opened(1, "bad/x.go", "go", 1, "package x\n"), shut(2, "bad/x.go"), stop),
		with([]string{"nomod"}, soon, plain, opened(1, "nomod/x.go", "go", 1, "package x\n"), shut(2, "nomod/x.go"), stop),
		// A file that is a program of its own is asked for by its
		// path, as long as it is one.
		with(mod, soon, plain,
			opened(1, "mod/tool.go", "go", 1, "//go:build ignore\n\npackage main\n"),
			edited(2, "mod/tool.go", 2, whole("//go:build ignore\n\npackage tool\n")),
			edited(3, "mod/tool.go", 3, whole("package main\n")), stop),
		with(mod, soon+`,"standaloneTags":["tool"]`, plain,
			opened(1, "mod/tool.go", "go", 1, "//go:build tool\n\npackage main\n"),
			opened(2, "mod/other.go", "go", 1, "//go:build ignore\n\npackage main\n"), stop),
		// Files the go command leaves out are not looked at when
		// they change, only with the files that have no package.
		with(mod, soon, plain,
			opened(1, "mod/testdata/t.go", "go", 1, "package t\n"), opened(2, "mod/_x.go", "go", 1, a),
			opened(3, "mod/.h/h.go", "go", 1, "package h\n"), stop),
		{tool(gopath), call("i", "initialize", `{"workspaceFolders":[`+folder(in("src/g"), "g")+`],"initializationOptions":{`+soon+`},"capabilities":{}}`), initialized,
			opened(1, "src/g/g.go", "go", 1, "package g\n"), opened(2, "src/g/testdata/t.go", "go", 1, "package t\n"),
			opened(3, "src/g/_h/h.go", "go", 1, "package h\n"), stop},
		// A file that was saved is on disk for the go command, so
		// its text is not handed over any more.
		with(mod, soon, plain,
			opened(1, "mod/a.go", "go", 1, a+"\nvar X int\n"), saved(2, "mod/a.go"), opened(3, "mod/b.go", "go", 1, a),
			shut(4, "mod/a.go"), opened(5, "mod/c.go", "go", 1, a), stop),
		// Files after the shutdown.
		with(mod, soon, plain,
			opened(1, "mod/a.go", "go", 1, a), stop,
			edited(2, "mod/a.go", 2, whole(a)), shut(3, "mod/a.go"), opened(4, "mod/b.go", "go", 1, a)),
		// Two views, with a change in one.
		with([]string{"mod", "sub"}, soon, plain,
			opened(1, "mod/a.go", "go", 1, a), edited(2, "mod/a.go", 2, whole("package mod\n\nvar X int\n")),
			opened(3, "sub/x.go", "go", 1, "package x\n"), shut(4, "mod/a.go"), shut(5, "sub/x.go"), stop),
	}
}

// What a session with files in views draws from. The go command of
// such a session tells the Go environment and then fails to tell the
// sizes of types, so every load fails whatever the list says.
var (
	fileDelays = []string{"0s", "10ms", "20ms", "20ms", "50ms"}
	fileSizes  = []reply{noList, noList, {out: "amd64\n"}, {out: "amd64 xyz\n"}, {err: "sized\n", code: 1}, {kill: 9}}
	fileTexts  = []string{"package mod\n", "package mod\n", "package other\n", "", "package\n", "package mod\n\nimport \"fmt\"\n",
		"package mod\n\nvar X int\n", "//go:build linux\n\npackage mod\n", "//go:build ignore\n\npackage main\n",
		"// Code generated by x. DO NOT EDIT.\n\npackage mod\n", "package mod\nimport (\n"}
	moduleTexts = []string{"module example.com/mod\n\ngo 1.27\n", "module example.com/mod\n\ngo 1.27\n", "module example.com/other\n",
		"go 1.27\n", "module example.com/mod\n\nrequire (\n"}
)

// A fileWorld is the folders of a session with the files it may name:
// files that the view of a folder has, and files that no folder has.
// None of them makes gopls want another view than those of the
// folders.
type fileWorld struct {
	folders []string
	files   []string
}

var (
	// One view: its files, files it leaves out, its module file and
	// files outside.
	oneView = []fileWorld{
		{[]string{"mod"}, []string{"mod/a.go", "mod/a.go", "mod/b.go", "mod/new.go", "mod/p/c.go", "mod/testdata/t.go", "mod/_x.go", "mod/go.mod", "b.txt", "src/g/g.go"}},
		{[]string{"mod"}, []string{"mod/a.go", "mod/b.go"}},
		{[]string{"sub"}, []string{"sub/x.go", "sub/y.go", "b.txt"}},
		{[]string{"work"}, []string{"work/m/m.go", "work/m/n.go", "b.txt"}},
		{[]string{"nomod"}, []string{"nomod/x.go", "nomod/go.mod"}},
		{[]string{"bad"}, []string{"bad/x.go", "bad/y.go"}},
	}
	// Two views: which of them says first that it does not load
	// differs from run to run unless one of them alone has a file that
	// changed and looks at it for the first time. So these sessions
	// have Go files of the views alone, open each once, and wait.
	twoViews = []fileWorld{
		{[]string{"mod", "sub"}, []string{"mod/a.go", "mod/b.go", "sub/x.go"}},
		{[]string{"mod", "nomod"}, []string{"mod/a.go", "nomod/x.go", "nomod/y.go"}},
		{[]string{"work", "mod"}, []string{"work/m/m.go", "mod/a.go", "mod/b.go"}},
	}
)

// fileSession is a session in which an editor opens, changes, saves
// and closes files of folders that have views.
func fileSession(rng *rand.Rand) []step {
	two := rng.Intn(4) == 0
	world := oneView[rng.Intn(len(oneView))]
	delays := fileDelays
	if two {
		world, delays = twoViews[rng.Intn(len(twoViews))], fileDelays[2:]
	}
	s := standIn{env: goodEnv, tags: reply{out: pick(rng, loadTags)}, version: goodVersion,
		sizes: fileSizes[rng.Intn(len(fileSizes))], packages: loadPackages[rng.Intn(len(loadPackages))]}
	if rng.Intn(5) == 0 {
		s.env = gopathEnv
	}
	options := `"diagnosticsDelay":"` + pick(rng, delays) + `"`
	verbose := rng.Intn(4) == 0
	if verbose {
		options += `,"verboseWorkDoneProgress":true`
	}
	if rng.Intn(6) == 0 {
		options += `,"diagnosticsTrigger":"Save"`
	}
	// An editor that shows progress is asked for tokens, and what is
	// sent while gopls waits for one is not recorded. So it answers
	// after every step, if there is something to answer.
	reports := !two && rng.Intn(3) == 0
	caps, token := "{}", []step{}
	if reports {
		caps = `{"window":{"workDoneProgress":true}}`
		member := pick(rng, []string{`"result":null`, `"result":null`, `"result":null`, `"error":{"code":7,"message":"no"}`})
		token = []step{answering(member), answering(`"result":null`)}
	}
	folders := ""
	for i, name := range world.folders {
		if i > 0 {
			folders += ","
		}
		folders += folder(in(name), name)
	}
	steps := []step{tool(s), call("i", "initialize", `{"workspaceFolders":[`+folders+`],"initializationOptions":{`+options+`},"capabilities":`+caps+`}`), initialized}
	steps = append(steps, token...)
	version := map[string]int{}
	met := map[string]bool{}
	text := func(name string) string {
		if name == "mod/go.mod" || name == "nomod/go.mod" {
			return pick(rng, moduleTexts)
		}
		text := pick(rng, fileTexts)
		// A file that no view builds gets a view of its own when its
		// module is one of a workspace: the view of the folder has no
		// module file of its own, and the one for the file has.
		for strings.HasPrefix(name, "work/") && strings.Contains(text, "ignore") {
			text = pick(rng, fileTexts)
		}
		return text
	}
	event := func(id any) (step, bool) {
		name := pick(rng, world.files)
		switch roll := rng.Intn(10); {
		case roll < 4:
			if two && met[name] {
				return step{}, false
			}
			met[name] = true
			version[name] = 1
			lang := "go"
			switch {
			case name == "b.txt" || rng.Intn(12) == 0:
				lang = "plaintext"
			case name == "mod/go.mod" || name == "nomod/go.mod":
				lang = "go.mod"
			}
			return opened(id, name, lang, 1, text(name)), true
		case roll < 7:
			version[name]++
			return edited(id, name, version[name], whole(text(name))), true
		case roll < 8:
			// gopls asks the user about the modules a saved module
			// file requires, which is its own subject.
			if name == "mod/go.mod" || name == "nomod/go.mod" {
				return step{}, false
			}
			return saved(id, name), true
		default:
			return shut(id, name), true
		}
	}
	id := 10
	for n := 2 + rng.Intn(6); n > 0; n-- {
		id++
		var named any = id
		if rng.Intn(4) == 0 {
			named = nil
		}
		st, ok := event(named)
		switch {
		case rng.Intn(12) == 0:
			st = call(id, "gopls/sessions")
		case reports && rng.Intn(8) == 0:
			st = call(id, "window/workDoneProgress/cancel", fmt.Sprintf(`{"token":"$%d"}`, 1+rng.Intn(4)))
		case !ok:
			continue
		}
		steps = append(append(steps, st), token...)
	}
	if rng.Intn(3) > 0 {
		steps = append(steps, call("s", "shutdown"))
		if st, ok := event(99); ok && rng.Intn(3) == 0 {
			steps = append(steps, st)
		}
		if rng.Intn(3) == 0 {
			steps = append(steps, note("exit"))
		}
	}
	return steps
}
