package main

import "strings"

// takenSeeds are sessions in which the editor takes away folders that
// have views, and in which views are made while files are open. The
// go command tells the Go environment of a folder and fails at every
// list.
func takenSeeds() [][]step {
	stop := call("s", "shutdown")
	plain := `"capabilities":{}`
	soon := `"diagnosticsDelay":"20ms"`
	later := `"diagnosticsDelay":"1h"`
	reports := `"capabilities":{"window":{"workDoneProgress":true}}`
	watching := `"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true,"relativePatternSupport":true}}}`
	null := answering(`"result":null`)
	const a = "package mod\n"
	const x = "package x\n"
	mod, both := []string{"mod"}, []string{"mod", "sub"}
	list := func(names []string) string {
		folders := make([]string, len(names))
		for i, name := range names {
			folders[i] = folder(in(name), strings.Trim(name, "/"))
		}
		return strings.Join(folders, ",")
	}
	went := func(id any, names ...string) step { return moved(id, "", list(names)) }
	came := func(id any, names ...string) step { return moved(id, list(names), "") }
	// A session without a folder. Its go command tells nothing in the
	// directory sub, so a file that is opened there gets no view.
	bare := func(options, caps string, steps ...step) []step {
		nowhere := loading(noList, noList)
		nowhere.where, nowhere.envThere = "/sub", reply{err: "go: no go here\n", code: 3}
		first := []step{tool(nowhere), call("i", "initialize", `{"initializationOptions":{`+options+`},`+caps+`}`), initialized}
		return append(first, steps...)
	}
	return [][]step{
		// A folder that goes takes its view along and nothing is said
		// until the next diagnosis, which no longer has what the view
		// said. The files of the folder are then files of no folder.
		viewed(both, soon, plain,
			went(1, "mod"), opened(2, "mod/a.go", "go", 1, a), opened(3, "sub/x.go", "go", 1, x), stop),
		// A folder goes once. One that is not there is an error, and
		// what comes after it in the notification is not looked at.
		// Without a view, the next file that is opened brings one.
		viewed(both, soon, plain,
			opened(1, "mod/a.go", "go", 1, a), went(2, "mod"), edited(3, "mod/a.go", 2, whole(a+"\nvar X int\n")),
			went(4, "mod"), moved(5, list([]string{"work"}), list([]string{"sub", "mod"})),
			opened(6, "sub/x.go", "go", 1, x), stop),
		// A view that is made while a file is open is loaded and
		// diagnosed like any other, and tells the user of its error
		// if no view has done so.
		viewed(mod, soon, plain,
			opened(1, "mod/a.go", "go", 1, a), went(2, "mod"), edited(3, "mod/a.go", 2, whole(a+"\nvar X int\n")),
			came(4, "mod"), edited(5, "mod/a.go", 3, whole(a)), shut(6, "mod/a.go"), stop),
		viewed(mod, soon, plain,
			went(1, "mod"), opened(2, "mod/a.go", "go", 1, a), opened(3, "sub/x.go", "go", 1, x), shut(4, "mod/a.go"), stop),
		bare(soon, plain,
			opened(1, "sub/x.go", "go", 1, x), came(2, "mod"), edited(3, "sub/x.go", 2, whole("package y\n")), stop),
		// A module file that is open is there for the go.work file
		// that uses its directory, whatever is on disk.
		bare(soon, plain,
			opened(1, "wmiss/gone/go.mod", "go.mod", 1, "module example.com/gone\n"), came(2, "wmiss"), stop),
		// With an editor that shows progress, the first error is a
		// work of its own and the error of a later view is its news.
		bare(soon, reports,
			opened(1, "sub/x.go", "go", 1, x), null, null, came(2, "mod"), null, null, null,
			came(3, "work"), null, null, null, went(4, "mod"), went(5, "work"), shut(6, "sub/x.go"), null, stop),
		viewed(mod, soon, reports, null, null,
			opened(1, "mod/a.go", "go", 1, a), null, null, went(2, "mod"), came(3, "mod"), null, null, null, stop),
		// A folder goes by the URI it came with, as gopls reads it,
		// and a folder that is no file is passed over.
		viewed([]string{"mod/"}, soon, plain,
			went(1, "sub/../mod"), went(2, "mod"), moved(3, "", folder("http://x/mod", "web")),
			moved(4, "", folder("file://%", "bad")), went(5, "mod/"), went(6, "mod/"), stop),
		// A session that was shut down has no views to look through.
		viewed(mod, soon, plain, stop, went(1, "mod"), came(2, "mod")),
		// The editor is asked to watch what the views that are left
		// work on, and a view knows the directories of the files that
		// were open when it was made.
		bare(soon+`,"subdirWatchPatterns":"on"`, watching, null,
			came(1, "work"), null, null, null, opened(2, "mod/p/c.go", "go", 1, "package p\n"), null, null,
			came(3, "mod"), null, null, null, went(4, "mod"), null, null, moved(5, "", ""), null,
			came(6, "mod"), null, null, null, stop),
		// A view knows the open files from the start, also one that
		// nothing is ever said of, and has its directory watched.
		viewed(mod, soon+`,"subdirWatchPatterns":"on"`, watching, null,
			opened(1, "mod/q/b.txt", "text", 1, "x\n"), null, null, went(2, "mod"), null, null,
			came(3, "mod"), null, null, null, stop),
		// A diagnosis that waits for an hour outlives its folder, and
		// the next change is diagnosed by the views that are left.
		viewed(both, later, plain,
			opened(1, "mod/a.go", "go", 1, a), went(2, "mod"), edited(3, "mod/a.go", 2, whole(a+"\nvar X int\n")),
			came(4, "mod"), stop),
		viewed(both, later, plain,
			opened(1, "mod/a.go", "go", 1, a), went(2, "sub"), went(3, "mod"), came(4, "sub"), stop),
	}
}
