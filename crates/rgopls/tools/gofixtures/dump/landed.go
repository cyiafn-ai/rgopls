package main

import "strings"

// What a go command lists in the sessions of landedSeeds. far is a
// package of a module that no folder of a session holds, so no view
// takes it for its own, and builtin is the package every load asks
// for besides.
const (
	farPackage     = `{"ImportPath":"far/p","Dir":"/far/p","Name":"p","GoFiles":["p.go"],"CompiledGoFiles":["p.go"],"Module":{"Path":"far","Dir":"/far","GoMod":"/far/go.mod"}}` + "\n"
	builtinPackage = `{"ImportPath":"builtin","Dir":"/goroot/src/builtin","Name":"builtin","GoFiles":["builtin.go"],"CompiledGoFiles":["builtin.go"]}` + "\n"
)

// landedSeeds are sessions with a go command that lists packages, so
// that the load of a view succeeds and the view keeps a graph of
// them. None of the packages is one a view works on, and no file
// that is opened is in one of them: gopls checks the types of such
// a package. No file that is opened makes gopls choose another view
// either.
func landedSeeds() [][]step {
	stop := call("s", "shutdown")
	plain := `"capabilities":{}`
	soon := `"diagnosticsDelay":"20ms"`
	loud := soon + `,"verboseOutput":true`
	lists := func(packages string) standIn { return loading(goodSizes, reply{out: packages}) }
	// A session with the folders named whose go command is s.
	with := func(s standIn, names []string, options, caps string, steps ...step) []step {
		session := viewed(names, options, caps, steps...)
		session[0] = tool(s)
		return session
	}
	mod := []string{"mod"}
	far := lists(farPackage + builtinPackage)
	const x = "package x\n"
	ignoring := func(files string) standIn {
		return lists(`{"ImportPath":"far/p","Dir":"/far/p","Name":"p","GoFiles":["p.go"],"CompiledGoFiles":["p.go"],"IgnoredGoFiles":[` + files + `],"Module":{"Path":"far","Dir":"/far","GoMod":"/far/go.mod"}}` + "\n")
	}
	inMod := func(more string) string {
		return `{"ImportPath":"example.com/mod","Dir":"` + workspace + `/mod","Name":"mod","GoFiles":["a.go"],"CompiledGoFiles":["a.go"],"Module":{"Path":"example.com/mod","Main":true,"Dir":"` + workspace + `/mod","GoMod":"` + workspace + `/mod/go.mod"}` + more + `}` + "\n"
	}
	// A package with a module, which the go command lists in a
	// directory far from it.
	of := func(module, more string) standIn {
		return lists(`{"ImportPath":"q","Dir":"/q","Name":"q","GoFiles":["q.go"],"CompiledGoFiles":["q.go"],"Module":{"Path":"` + module + `","Dir":"/q","GoMod":"` + workspace + `/mod/go.mod"}` + more + `}` + "\n")
	}
	old := far
	old.tags = reply{out: "[go1.1 go1.17]\n"}
	newish := far
	newish.tags = reply{out: "[go1.1 go1.18]\n"}
	unloaded := lists(`{"ImportPath":"` + here + `/...","Error":{"Err":"no module here"}}` + "\n" + farPackage)
	return [][]step{
		// A load that lists packages: what gopls logs of it, plainly
		// and with the setting verboseOutput, and that it says
		// nothing more when no package is the view's own.
		with(far, mod, soon, plain, stop),
		with(far, mod, loud, plain, stop),
		with(lists(builtinPackage), mod, loud, plain, stop),
		with(lists(farPackage), []string{"sub"}, loud, plain, stop),
		with(far, []string{"mod", "work"}, soon, plain, stop),
		// A file without a package in a view that loaded.
		with(far, mod, soon, plain, opened(1, "mod/x/x.go", "go", 1, x), stop),
		with(far, mod, soon, plain, opened(1, "mod/x/x.go", "go", 1, x), edited(2, "mod/x/x.go", 2, whole("package y\n")), shut(3, "mod/x/x.go"), stop),
		with(far, mod, soon, plain, opened(1, "mod/x/x.go", "go", 1, "package\n"), stop),
		// A file the go command says it leaves out: for a build
		// constraint, for its name, and for no reason gopls sees.
		with(ignoring(`"`+workspace+`/mod/ig.go","`+workspace+`/mod/ig_other.go","`+workspace+`/mod/plain.go"`), mod, soon, plain,
			opened(1, "mod/ig.go", "go", 1, "//go:build x\n\npackage mod\n"),
			opened(2, "mod/ig_other.go", "go", 1, "package mod\n"),
			opened(3, "mod/plain.go", "go", 1, "package mod\n"), stop),
		// A file of a module that the view does not work on: beside
		// a folder with a go.mod file, beside one with a go.work
		// file, and with a Go too old for workspaces.
		with(far, []string{"two/in"}, soon, plain, opened(1, "mod/a.go", "go", 1, "package mod\n"), stop),
		with(far, []string{"work"}, soon, plain, opened(1, "mod/a.go", "go", 1, "package mod\n"), stop),
		with(old, []string{"two/in"}, soon, plain, opened(1, "mod/a.go", "go", 1, "package mod\n"), stop),
		// The file of a module the load listed a package of is not
		// told how to get into the workspace.
		with(of("example.com/mod", ""), []string{"two/in"}, soon, plain, opened(1, "mod/a.go", "go", 1, "package mod\n"), stop),
		// Loads that end with an error after the go command listed:
		// a package builtin with two files, a module with a name
		// gopls does not take, and a module the command cannot load,
		// whose package gopls does not log.
		with(lists(`{"ImportPath":"builtin","Dir":"/goroot/src/builtin","Name":"builtin","GoFiles":["a.go","b.go"],"CompiledGoFiles":["a.go","b.go"]}`+"\n"), mod, soon, plain, opened(1, "mod/x/x.go", "go", 1, x), stop),
		with(of("x/command-line-arguments/y", ""), mod, soon, plain, opened(1, "mod/x/x.go", "go", 1, x), stop),
		with(unloaded, mod, loud, plain, stop),
		with(unloaded, mod, soon, plain, opened(1, "mod/x/x.go", "go", 1, x), stop),
		with(lists(`{"ImportPath":"`+here+`/...","Error":{"Err":"no module here"}}`+"\n"+`{"ImportPath":"`+here+`/...","Error":{"Pos":"go.mod:1:1","Err":"nor here"}}`+"\n"), mod, soon, plain, stop),
		// Packages that the directory filters leave out, and one
		// without files.
		with(lists(inMod("")+`{"ImportPath":"e/p","Dir":"/e/p","Name":"p"}`+"\n"), mod, loud+`,"directoryFilters":["-**"]`, plain, opened(1, "mod/a.go", "go", 1, "package mod\n"), stop),
		// A program of its own, for which the go command lists another
		// package, none, or only one made for a test.
		with(far, mod, soon, plain, opened(1, "mod/tool.go", "go", 1, "//go:build ignore\n\npackage main\n"), stop),
		with(lists(`{"ImportPath":"command-line-arguments.test","Dir":"/t","Name":"main","GoFiles":["t.go"],"CompiledGoFiles":["t.go"]}`+"\n"), mod, soon, plain,
			opened(1, "mod/tool.go", "go", 1, "//go:build ignore\n\npackage main\n"), stop),
		// The file of the package builtin is no file without a
		// package, and the go command is not asked about it.
		with(lists(farPackage+`{"ImportPath":"builtin","Dir":"`+workspace+`/mod","Name":"builtin","GoFiles":["a.go"],"CompiledGoFiles":["a.go"]}`+"\n"), mod, soon, plain,
			opened(1, "mod/a.go", "go", 1, "package mod\n"), edited(2, "mod/a.go", 2, whole("package builtin\n")), stop),
		// What gopls logs with the setting verboseOutput: the files
		// the compiler gets, which with cgo are not the Go files, the
		// count of packages a second load adds, a package builtin
		// that ends the load, and nothing of a module with a name
		// gopls does not take.
		with(lists(`{"ImportPath":"far/c","Dir":"/far/c","Name":"c","GoFiles":["p.go"],"CgoFiles":["c.go"],"CompiledGoFiles":["p.go","/cache/_cgo_gotypes.go","/cache/c.cgo1.go"],"Module":{"Path":"far","Dir":"/far","GoMod":"/far/go.mod"}}`+"\n"), mod, loud, plain, stop),
		with(far, mod, loud, plain, opened(1, "mod/x/x.go", "go", 1, x), stop),
		with(lists(farPackage+`{"ImportPath":"builtin","Dir":"/goroot/src/builtin","Name":"builtin","GoFiles":["a.go","b.go"],"CompiledGoFiles":["a.go","b.go"]}`+"\n"), mod, loud, plain, stop),
		with(of("x/command-line-arguments/y", ""), mod, loud, plain, stop),
		// The second of two listed packages is of the module of the
		// open file, and a Go that is just new enough for workspaces.
		with(lists(farPackage+`{"ImportPath":"q","Dir":"/q","Name":"q","GoFiles":["q.go"],"CompiledGoFiles":["q.go"],"Module":{"Path":"example.com/mod","Dir":"/q","GoMod":"`+workspace+`/mod/go.mod"}}`+"\n"), []string{"two/in"}, soon, plain,
			opened(1, "mod/a.go", "go", 1, "package mod\n"), stop),
		with(newish, []string{"two/in"}, soon, plain, opened(1, "mod/a.go", "go", 1, "package mod\n"), stop),
		// A module that does not load, with two errors of one
		// package: the first is in the error of the load, the last at
		// the module line.
		with(lists(`{"ImportPath":"`+here+`/...","Name":"m","CgoFiles":["c.go"],"Error":{"Err":"no module here"}}`+"\n"+farPackage), mod, soon, plain, stop),
		// A package with an error stays when a file that has no
		// package changes its text.
		with(lists(strings.Replace(farPackage, `"Name":"p"`, `"Name":"p","Error":{"Err":"bad"}`, 1)+builtinPackage), mod, soon, plain,
			opened(1, "mod/x/x.go", "go", 1, x), edited(2, "mod/x/x.go", 2, whole("package x\n\nvar X int\n")), stop),
	}
}
