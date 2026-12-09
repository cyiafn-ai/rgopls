package main

// askedSeeds are sessions about what the go command is asked for an
// open file and when it is asked for everything anew, in folders with
// views whose packages do not load.
func askedSeeds() [][]step {
	stop := call("s", "shutdown")
	plain := `"capabilities":{}`
	soon := `"diagnosticsDelay":"20ms"`
	onSave := soon + `,"diagnosticsTrigger":"Save"`
	watching := `"clientInfo":{"name":"Visual Studio Code"},"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}`
	mod := []string{"mod"}
	const a = "package mod\n"
	const other = "module example.com/other\n"
	const onDisk = "module example.com/mod\n\ngo 1.27\n"
	null := answering(`"result":null`)
	later := `"diagnosticsDelay":"1h"`
	reports := `"capabilities":{"window":{"workDoneProgress":true}}`
	cancel := func(id int, token string) step {
		return call(id, "window/workDoneProgress/cancel", `{"token":"`+token+`"}`)
	}
	life := []step{
		opened(1, "mod/a.go", "go", 1, a),
		edited(2, "mod/a.go", 2, whole(a+"\nvar X int\n")),
		saved(3, "mod/a.go"),
		shut(4, "mod/a.go"),
		stop,
	}
	// A file of the package main with the lines before its clause.
	program := func(id int, name, lines string) step {
		return opened(id, "mod/"+name+".go", "go", 1, lines+"\npackage main\n")
	}
	return [][]step{
		// A program of one file is a file whose build constraint
		// fails without the tag and may hold with it: the last
		// //go:build line, or else every +build line.
		viewed(mod, soon, plain,
			program(1, "both", "//go:build ignore && linux\n"),
			program(2, "either", "//go:build ignore || tools\n"),
			program(3, "old", "// +build ignore\n"),
			program(4, "olds", "// +build ignore\n// +build linux\n"),
			stop),
		viewed(mod, soon, plain,
			program(1, "not", "//go:build !ignore\n"),
			program(2, "new", "// +build ignore\n\n//go:build linux\n"),
			program(3, "last", "//go:build ignore\n//go:build linux\n"),
			program(4, "twice", "//go:build !(!ignore || !tool)\n"),
			stop),
		viewed(mod, soon+`,"standaloneTags":["ignore","tool"]`, plain,
			program(1, "twice", "//go:build !(!ignore || !tool)\n"),
			program(2, "any", "// +build ignore tool\n"),
			opened(3, "mod/after.go", "go", 1, "package main //go:build ignore\n"),
			stop),
		// The sums of a module of the view and of its workspace are
		// files the load depends on, those of another module are not.
		viewed(mod, soon, plain,
			opened(1, "mod/a.go", "go", 1, a), opened(2, "mod/go.sum", "go.sum", 1, "x\n"), shut(3, "mod/go.sum"),
			opened(4, "sub/go.sum", "go.sum", 1, "x\n"), shut(5, "sub/go.sum"),
			opened(6, "mod/go.sum", "go.sum", 1, "x\n"), saved(7, "mod/go.sum"), stop),
		viewed([]string{"work"}, soon, plain,
			opened(1, "work/m/m.go", "go", 1, "package m\n"), opened(2, "work/go.work.sum", "go.work.sum", 1, "x\n"),
			shut(3, "work/go.work.sum"), opened(4, "work/m/go.sum", "go.sum", 1, "x\n"), shut(5, "work/m/go.sum"),
			opened(6, "work/m/go.work.sum", "go.work.sum", 1, "x\n"), shut(7, "work/m/go.work.sum"), stop),
		// Any change to the list of the modules in a vendor
		// directory, wherever it is, asks every view anew. A view of
		// one directory then loads before it asks about a file.
		viewed(mod, soon, plain,
			opened(1, "mod/a.go", "go", 1, a), opened(2, "mod/vendor/modules.txt", "plaintext", 1, "# x\n"),
			edited(3, "mod/vendor/modules.txt", 2, whole("# y\n")), shut(4, "mod/vendor/modules.txt"), stop),
		viewed([]string{"sub"}, soon, plain,
			opened(1, "sub/x.go", "go", 1, "package x\n"), opened(2, "vendor/modules.txt", "plaintext", 1, "# x\n"),
			edited(3, "vendor/modules.txt", 2, whole("# y\n")), shut(4, "vendor/modules.txt"), stop),
		viewed([]string{"sub"}, onSave, plain,
			opened(1, "vendor/modules.txt", "plaintext", 1, "# x\n"), edited(2, "vendor/modules.txt", 2, whole("# y\n")),
			opened(3, "sub/y.go", "go", 1, "package x\n"), stop),
		viewed(mod, onSave, plain,
			opened(1, "mod/vendor/modules.txt", "plaintext", 1, "# x\n"), edited(2, "mod/vendor/modules.txt", 2, whole("# y\n")),
			opened(3, "mod/b.go", "go", 1, a), stop),
		// With diagnosis on save alone, a module file that gets the
		// text of the disk back leaves the view without packages
		// until the files without a package are looked at, or until
		// a file outside every view is saved.
		viewed(mod, onSave, plain,
			opened(1, "mod/a.go", "go", 1, a), opened(2, "mod/go.mod", "go.mod", 1, other),
			edited(3, "mod/go.mod", 2, whole(onDisk)), saved(4, "mod/a.go"), stop),
		viewed(mod, onSave, plain,
			opened(1, "src/g/g.go", "go", 1, "package g\n"), opened(2, "mod/go.mod", "go.mod", 1, other),
			edited(3, "mod/go.mod", 2, whole(onDisk)), saved(4, "src/g/g.go"), stop),
		// The texts that are not on disk go to the go command in the
		// order of their paths, not of their URIs.
		viewed(mod, soon, plain,
			opened(1, "mod/az.go", "go", 1, a), opened(2, "mod/a%7B.go", "go", 1, a), opened(3, "mod/b.go", "go", 1, a), stop),
		// An editor that watches directories one by one is told of
		// the directory of a file the view comes to know, until the
		// file is neither open nor on disk.
		viewed(mod, soon, watching, result(1, "null"),
			opened(7, "mod/p/c.go", "go", 1, "package p\n"), null, null,
			shut(8, "mod/p/c.go"), null, null,
			opened(9, "mod/a.go", "go", 1, a), null, null, stop),
		// A diagnosis that waits for an hour is given up by the next
		// change and by the shutdown. Its work goes on meanwhile, and
		// nobody can cancel it.
		viewed(mod, later, plain, life...),
		viewed(mod, later+`,"verboseWorkDoneProgress":true`, plain, life...),
		viewed(mod, later+`,"verboseWorkDoneProgress":true`, reports, null, null,
			opened(7, "mod/a.go", "go", 1, a), null, null, cancel(8, "$3"),
			edited(9, "mod/a.go", 2, whole(a+"\nvar X int\n")), null, null, cancel(10, "$3"), cancel(11, "$4"),
			stop, cancel(12, "$4")),
		// A view whose own files did not change waits as long before
		// it is asked anew, whatever the change. The next change is
		// not taken before the view is asked, and the view of a file
		// outside every folder is looked for among views that are.
		viewed(mod, later, plain,
			opened(1, "vendor/modules.txt", "plaintext", 1, "# x\n"), saved(2, "vendor/modules.txt"),
			edited(3, "vendor/modules.txt", 2, whole("# y\n")), opened(4, "mod/a.go", "go", 1, a), stop),
		// A view of one directory has the files of that directory
		// alone, so a list of vendored modules below it is no file
		// of the view, even as a Go file.
		viewed([]string{"sub"}, later, plain,
			opened(1, "vendor/modules.txt", "plaintext", 1, "# x\n"), opened(2, "sub/y.go", "go", 1, "package x\n"),
			opened(3, "sub/vendor/modules.txt", "go", 1, "package x\n"), stop),
		// The go command is not asked about a file that a list of the
		// view leaves out: a name that starts with a dot or an
		// underscore, a directory testdata.
		viewed(mod, later, plain,
			opened(1, "mod/_x/a.go", "go", 1, a), opened(2, "mod/.x/a.go", "go", 1, a),
			opened(3, "mod/testdata/a.go", "go", 1, a), opened(4, "mod/p/_a.go", "go", 1, a),
			opened(5, "mod/x_/a.go", "go", 1, a), opened(6, "mod/testdata.go", "go", 1, a), stop),
		// Files of a view that are no Go files: text, assembly, the
		// sums of the module.
		viewed(mod, soon, plain,
			opened(1, "mod/notes.txt", "plaintext", 1, "one\n"), opened(2, "mod/f.s", "go.s", 1, "TEXT f(SB),$0\n"),
			opened(3, "mod/g.s", "plaintext", 1, "// +build ignore\n"), edited(4, "mod/f.s", 2, whole("// +build ignore\n")),
			shut(5, "mod/f.s"), stop),
	}
}
