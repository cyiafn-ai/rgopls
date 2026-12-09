package main

import (
	"fmt"
	"math/rand"
	"strings"
)

// What the go command of a session says when gopls loads packages: no
// such thing as a list.
var noList = reply{err: "go: the stand-in has no list\n", code: 2}

// gopathEnv is the answer of a go command whose GOPATH is the
// directory of the session.
var gopathEnv = reply{out: `{"GOOS":"linux","GOARCH":"amd64","GOPATH":"` + workspace + `"}`}

// loading is a go command that tells the Go environment of a folder,
// so that gopls makes a view of the folder and loads its packages, and
// then says sizes and packages when it is asked for those.
func loading(sizes, packages reply) standIn {
	return standIn{env: goodEnv, tags: goodTags, version: goodVersion, sizes: sizes, packages: packages}
}

// loadSeeds are sessions with a go command that tells the Go
// environment of a folder, so that gopls makes a view of the folder,
// and then fails to list its packages.
func loadSeeds() [][]step {
	stop := call("s", "shutdown")
	with := func(s standIn, members string, steps ...step) []step {
		first := []step{tool(s), call("i", "initialize", "{"+members+"}"), initialized}
		return append(first, steps...)
	}
	plainly := func(folders string) string { return `"workspaceFolders":[` + folders + `],"capabilities":{}` }
	start := func(folders string, steps ...step) []step {
		return with(loading(noList, noList), plainly(folders), steps...)
	}
	here := folder("file://"+place, "here")
	mod := folder(in("mod"), "mod")
	one := func(s standIn) []step { return with(s, plainly(mod), stop) }
	return [][]step{
		// A folder of each kind: alone, a module, a workspace, a
		// module of a workspace.
		start(here, stop),
		start(mod, stop),
		start(folder(in("work"), "work"), stop),
		start(folder(in("work/m"), "m"), stop),
		// Two folders, and one folder under two names.
		start(here+","+mod, stop),
		start(here+","+folder(in("sub/.."), "again"), stop),
		start(mod+","+folder(in("mod/"), "slash")+","+mod, stop),
		// What the two commands of a load may say.
		one(loading(goodSizes, noList)),
		one(loading(noList, reply{})),
		one(loading(reply{err: "sizes\n", code: 1}, reply{err: "packages\n", code: 1})),
		one(loading(goodSizes, reply{})),
		one(loading(reply{out: "amd64\n"}, reply{})),
		one(loading(reply{out: "amd64 xyz\n"}, reply{})),
		one(loading(reply{out: "wasm gc extra\n"}, reply{})),
		one(loading(goodSizes, reply{kill: 9})),
		one(loading(goodSizes, reply{err: "flag provided but not defined: -pgo\n", code: 2})),
		one(loading(goodSizes, reply{err: "go: no such tool \"compile\"\n", code: 1})),
		one(loading(reply{err: "go: cannot find main module, but found .git\n", code: 1}, reply{})),
		one(loading(reply{err: "go: go.mod file not found in current directory\n", code: 1}, noList)),
		// An editor that takes registrations and tokens.
		with(loading(noList, noList), `"workspaceFolders":[`+mod+`],"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}`, result(1, "null"), stop),
		with(loading(noList, noList), `"workspaceFolders":[`+here+","+mod+`],"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}`, result(1, "null"), stop),
		with(loading(noList, noList), `"workspaceFolders":[`+mod+`],"capabilities":{"window":{"workDoneProgress":true}}`, result(1, "null"), stop),
		with(loading(noList, noList), `"workspaceFolders":[`+mod+`],"initializationOptions":{"verboseWorkDoneProgress":true},"capabilities":{}`, stop),
		// Settings that reach the commands of a load.
		with(loading(noList, noList), `"workspaceFolders":[`+mod+`],"initializationOptions":{"buildFlags":["-tags=x","-mod=mod"],"env":{"GOFLAGS":"-x","EXTRA":"e","GO111MODULE":"on"}},"capabilities":{}`, stop),
		with(loading(noList, noList), `"workspaceFolders":[`+here+`],"initializationOptions":{"env":{"GOWORK":"off"},"verboseOutput":true},"capabilities":{}`, stop),
		// Module files that do not parse or lack something.
		start(folder(in("bad"), "bad"), stop),
		start(folder(in("nomod"), "nomod"), stop),
		start(folder(in("two"), "two"), stop),
		start(folder(in("two/in"), "in"), stop),
		start(folder(in("wbad"), "wbad"), stop),
		start(folder(in("wmiss"), "wmiss"), stop),
		start(folder(in("wout/in/a"), "a"), stop),
		// Folders named in other words.
		start(folder(in("mod/../mod/"), "unclean"), stop),
		start(folder(in("gone"), "gone"), stop),
		start(folder(in("b.txt"), "file"), stop),
		// Settings and an editor that change what is watched.
		with(loading(noList, noList), `"workspaceFolders":[`+folder(in("wout/in/a"), "a")+`],"initializationOptions":{"templateExtensions":["tmpl","gotmpl"],"workspaceFiles":["**/*.txt"]},"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}`, result(1, "null"), stop),
		with(loading(noList, noList), `"workspaceFolders":[`+folder(in("work"), "work")+`],"clientInfo":{"name":"Visual Studio Code"},"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}`, result(1, "null"), stop),
		with(loading(noList, noList), `"workspaceFolders":[`+here+`],"clientInfo":{"name":"Visual Studio Code"},"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}`, result(1, "null"), stop),
		with(loading(noList, noList), `"workspaceFolders":[`+folder(in("work/m"), "m")+`],"initializationOptions":{"env":{"GOWORK":"`+place+`/wout/go.work"}},"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}`, result(1, "null"), stop),
		// Another system and processor than those of gopls, and older
		// releases of Go.
		one(standIn{env: reply{out: `{"GOOS":"windows","GOARCH":"arm64","GOPATH":"/gp"}`}, tags: goodTags, version: goodVersion, sizes: noList, packages: noList}),
		one(standIn{env: goodEnv, tags: reply{out: "[go1.1 go1.20]\n"}, version: goodVersion, sizes: noList, packages: noList}),
		one(standIn{env: goodEnv, tags: reply{out: "[go1.18]\n"}, version: reply{out: "go version go1.18 linux/amd64\n"}, sizes: noList, packages: noList}),
		// More of what is watched: an editor that takes a pattern with
		// its directory apart, the setting that names each directory,
		// and a folder that comes later, after which gopls registers
		// anew and takes back what it registered before.
		with(loading(noList, noList), `"workspaceFolders":[`+mod+","+folder(in("wout/in/a"), "a")+`],"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true,"relativePatternSupport":true}}}`, result(1, "null"), stop),
		with(loading(noList, noList), `"workspaceFolders":[`+mod+`],"initializationOptions":{"subdirWatchPatterns":"on"},"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}`, result(1, "null"), stop),
		with(loading(noList, noList), `"workspaceFolders":[`+here+`],"clientInfo":{"name":"Visual Studio Code"},"initializationOptions":{"subdirWatchPatterns":"off"},"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}`, result(1, "null"), stop),
		with(loading(noList, noList), `"workspaceFolders":[`+mod+`],"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}`, result(1, "null"),
			moved(nil, folder(in("work"), "work"), ""), result(2, "null"), result(3, "null"), moved(nil, mod, ""), stop),
		// A folder without a path, a workspace of two modules, two
		// folders of one workspace, a workspace file that is not
		// there, and settings of a folder alone.
		start(folder("", "nowhere"), stop),
		start(folder(in("w2"), "w2"), stop),
		start(folder(in("work"), "work")+","+folder(in("work/m"), "m"), stop),
		start(mod+","+folder(in("nomod"), "nomod"), stop),
		with(loading(noList, noList), `"workspaceFolders":[`+mod+`],"initializationOptions":{"env":{"GOWORK":"`+place+`/nowhere/go.work"}},"capabilities":{}`, stop),
		with(loading(noList, noList), `"workspaceFolders":[`+folder(in("work/m"), "m")+`],"initializationOptions":{"env":{"GOWORK":"off"}},"capabilities":{}`, stop),
		with(loading(noList, noList), `"workspaceFolders":[`+mod+`],"capabilities":{"workspace":{"configuration":true}}`, result(1, `[{"buildFlags":["-tags=y"],"env":{"EXTRA":"folder"}}]`), stop),
		one(standIn{env: reply{out: `{"GOOS":"linux","GOARCH":"amd64","GO111MODULE":"off","GOPATH":"/gp"}`}, tags: goodTags, version: goodVersion, sizes: noList, packages: noList}),
		// A folder under the GOPATH of the command.
		with(standIn{env: gopathEnv, tags: goodTags, version: goodVersion, sizes: noList, packages: noList},
			`"workspaceFolders":[`+folder(in("src/g"), "g")+`],"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}`, result(1, "null"), stop),
		// A directory that is named as a module file is none.
		start(folder(in("dirmod"), "dirmod"), stop),
		// A folder that holds the module of another one and gets its
		// view after it, with every directory watched: gopls reads
		// the files it has said something of for the new view too. A
		// third folder comes last, because gopls registers what to
		// watch while it still diagnoses the last view.
		with(loading(noList, noList), `"workspaceFolders":[`+folder(in("two/in"), "in")+","+here+","+mod+`],"initializationOptions":{"subdirWatchPatterns":"on"},"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}`, result(1, "null"), stop),
		// A session that was shut down has no views any more.
		start(mod, stop, opened(1, "mod/a.go", "go", 1, "package mod\n")),
	}
}

// keptSeeds are more sessions in which folders get views: what the
// user is told about an old Go, lists of packages that hold nothing,
// workspace files with more than one thing wrong, folders gopls takes
// for added, and registrations that follow one another.
func keptSeeds() [][]step {
	stop := call("s", "shutdown")
	watching := `"capabilities":{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}`
	with := func(s standIn, members string, steps ...step) []step {
		first := []step{tool(s), call("i", "initialize", "{"+members+"}"), initialized}
		return append(first, steps...)
	}
	failing := loading(noList, noList)
	in1 := func(name, rest string, steps ...step) []step {
		return with(failing, `"workspaceFolders":[`+folder(in(name), "f")+`],`+rest, steps...)
	}
	plain := `"capabilities":{}`
	aged := func(tags string) []step {
		s := standIn{env: goodEnv, tags: reply{out: tags}, version: goodVersion, sizes: noList, packages: noList}
		return with(s, `"workspaceFolders":[`+folder(in("mod"), "mod")+`],`+plain, stop)
	}
	listing := func(packages reply) []step {
		return with(loading(goodSizes, packages), `"workspaceFolders":[`+folder(in("mod"), "mod")+`],`+plain, stop)
	}
	here := folder("file://"+place, "here")
	nowhere := folder("", "nowhere")
	mixed := failing
	mixed.where, mixed.tagsThere = "/work/m", reply{out: "[go1.19]\n"}
	mixed.envThere = reply{out: `{"GOOS":"windows","GOARCH":"arm64","GOPATH":"/gp"}`}
	return [][]step{
		// Each release of Go that gopls has words for, the first it
		// has none for, and the oldest there can be.
		aged("[go1.0]\n"), aged("[go1.12]\n"), aged("[go1.13]\n"), aged("[go1.16]\n"), aged("[go1.17]\n"),
		aged("[go1.19]\n"), aged("[go1.20]\n"), aged("[go1.21]\n"),
		// A list of white space, and a command that says the module
		// file does not parse.
		listing(reply{out: "\n \n"}),
		listing(reply{err: "go: errors parsing go.mod:\nbad\n", code: 1}),
		// Workspace files: two directories that are not there, a
		// module file that is a directory beside one that does not
		// parse, a directory that is a file, and a module the
		// workspace above it does not use. The first is turned off,
		// because gopls reads the module files of a workspace side by
		// side and logs whichever it misses first.
		in1("wtwo", `"initializationOptions":{"env":{"GOWORK":"off"}},`+plain, stop),
		in1("wdir", plain, stop),
		in1("wfile", plain, stop),
		in1("wout/other", plain, stop),
		// A workspace file under another name that is not there.
		with(failing, `"workspaceFolders":[`+folder(in("mod"), "mod")+`],"initializationOptions":{"env":{"GOWORK":"`+place+`/nowhere/my.work"}},`+watching, result(1, "null"), stop),
		// Three registrations, each but the first followed by the
		// end of the one before.
		in1("mod", watching, result(1, "null"),
			moved(nil, folder(in("work"), "work"), ""), result(2, "null"), result(3, "null"),
			moved(nil, folder(in("nomod"), "nomod"), ""), result(4, "null"), result(5, "null"), stop),
		// A folder without a path is the directory gopls runs in, so
		// it is added already when that one is, and the other way
		// round.
		with(failing, `"workspaceFolders":[`+here+`],`+plain, moved(nil, nowhere, ""), stop),
		with(failing, `"workspaceFolders":[`+nowhere+`],`+plain, moved(nil, here, ""), stop),
		// A workspace file that is turned off is read all the same,
		// and its directories are known.
		in1("wmiss", `"initializationOptions":{"env":{"GOWORK":"off"},"subdirWatchPatterns":"on"},`+watching, result(1, "null"), stop),
		// A module file that gopls says nothing of, because the
		// command says it does not parse, is one it has read.
		with(loading(goodSizes, reply{err: "go: errors parsing go.mod:\nbad\n", code: 1}), `"workspaceFolders":[`+folder(in("mod"), "mod")+`],"initializationOptions":{"subdirWatchPatterns":"on"},`+watching, result(1, "null"), stop),
		// A folder without a path cannot be searched for templates,
		// and its commands are logged with the directory of gopls.
		with(failing, `"workspaceFolders":[`+nowhere+`],"initializationOptions":{"templateExtensions":["tmpl"],"verboseOutput":true},`+plain, stop),
		// A pattern is joined to its directory as a path is.
		in1("mod", `"initializationOptions":{"templateExtensions":["a/../b"]},`+watching, result(1, "null"), stop),
		// A folder that gets no view after one that has one: gopls
		// counts the views it made for the folders of the request.
		in1("mod", plain, moved(nil, folder(in("gone"), "gone"), ""), stop),
		// Two folders of one workspace whose go commands differ: an
		// older Go for another system in the second. The user is
		// told of the oldest Go, and what both views say of a file
		// is said once, without the system if one of them is for
		// this machine. Then the same with the folders the other way
		// round.
		with(mixed, `"workspaceFolders":[`+folder(in("work"), "work")+","+folder(in("work/m"), "m")+`],`+plain, stop),
		with(mixed, `"workspaceFolders":[`+folder(in("work/m"), "m")+","+folder(in("work"), "work")+`],`+plain, stop),
		// A workspace file with nothing wrong is one gopls has said
		// something of, so the view of a folder above knows where it
		// is.
		with(failing, `"workspaceFolders":[`+folder(in("wempty"), "wempty")+","+here+","+folder(in("mod"), "mod")+`],"initializationOptions":{"subdirWatchPatterns":"on"},`+watching, result(1, "null"), stop),
	}
}

// What the go command of a session built at random says: the Go
// environment of a folder in a way gopls takes, so that the folder
// gets a view, and then anything about the sizes of types and the
// packages but a package.
var (
	loadEnvs = []string{goodEnv.out, goodEnv.out, goodEnv.out, gopathEnv.out, `{"GOOS":"windows","GOARCH":"arm64","GOPATH":"/gp"}`,
		`{"GOOS":"linux","GOARCH":"amd64","GO111MODULE":"off","GOPATH":"/gp"}`, `{"GOOS":"plan9","GOARCH":"amd64","GOFLAGS":"-mod=mod"}`, "{}"}
	loadTags = []string{goodTags.out, goodTags.out, goodTags.out, "[go1.1 go1.27]", "[go1.20]\n", "[go1.18]\n", "[go1.5rc1]\n",
		"[go1.-4 x]\n", "[go1.12]", "[go1.19]\n", "[go1.21]\n", "[go1.99]\n"}
	loadSizes = []reply{goodSizes, goodSizes, goodSizes, noList, {out: "amd64\n"}, {out: "amd64 xyz\n"}, {out: "wasm gc extra\n"},
		{out: "arm64 gccgo\n"}, {out: "386 gc\n", err: "noise\n"}, {err: "sizes\n", code: 1}, {kill: 15},
		{err: "go: cannot find main module, but found .git\n", code: 1}, {out: "amd64 gc\n", code: 3}}
	loadPackages = []reply{noList, noList, noList, {}, {out: "\n \n"}, {err: "packages\n", code: 1}, {kill: 9}, {err: "warned\n"},
		{err: "flag provided but not defined: -pgo\n", code: 2}, {err: "go: no such tool \"compile\"\n", code: 1},
		{err: "# example.com/x\ncc failed\n", code: 1}, {err: "go: errors parsing go.mod:\nbad\n", code: 1},
		{err: "go: unexpected directory layout:\n", code: 1}, {err: "a <b> & c\n\n", code: 1}}
	// loadApart are the folders of loadFolders none of whose views
	// holds a file that gopls says something of for the view of
	// another and that this view does not read for itself.
	loadApart = []string{"mod", "mod", "work", "work/m", "bad", "nomod", "two/in", "wbad", "wmiss", "wmiss/m", "wout/in/a",
		"wout/in", "wout", "w2", "w2/a", "w2/b", "sub", "gone", "b.txt", "mod/", "src/g", "src", "mod/../work"}
	loadFolders = []string{"", "mod", "mod", "work", "work/m", "bad", "nomod", "two", "two/in", "wbad", "wmiss", "wmiss/m", "wout/in/a",
		"wout/in", "wout", "w2", "w2/a", "w2/b", "sub", "gone", "b.txt", "mod/", "sub/..", "src/g", "src", "mod/../work"}
	loadWishes = []string{"", "", "", `"env":{"GOWORK":"off"}`, `"env":{"GOWORK":"` + place + `/wout/go.work"}`,
		`"env":{"GOWORK":"` + place + `/nowhere/go.work"}`, `"buildFlags":["-tags=x"],"env":{"EXTRA":"e"}`, `"verboseOutput":true`,
		`"templateExtensions":["tmpl"],"workspaceFiles":["**/*.txt","x/*"]`, `"subdirWatchPatterns":"off"`,
		`"verboseWorkDoneProgress":true`, `"env":{"GO111MODULE":"on"}`, `"subdirWatchPatterns":"on"`}
	loadEditors = []string{`{}`, `{}`, `{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true}}}`,
		`{"workspace":{"didChangeWatchedFiles":{"dynamicRegistration":true,"relativePatternSupport":true}}}`,
		`{"workspace":{"didChangeWatchedFiles":{"relativePatternSupport":true}}}`, `{"window":{"workDoneProgress":true}}`,
		`{"workspace":{"configuration":true,"didChangeWatchedFiles":{"dynamicRegistration":true}}}`,
		`{"workspace":{"configuration":true,"didChangeConfiguration":{"dynamicRegistration":true}}}`}
	// The last of them makes gopls watch each directory by itself,
	// and so does the wish before the last of loadWishes.
	loadAnswers = []string{"null", "null", "[null]", `[{"buildFlags":["-tags=y"],"env":{"EXTRA":"folder"}}]`, `[{"env":{"GOWORK":"off"}}]`,
		`[{"nosuch":1}]`, `[{"subdirWatchPatterns":"on"}]`}
)

// loadSession is a session built at random in which folders get views
// whose packages do not load: a go command that tells the Go
// environment, an editor, folders with the initialize and folders that
// come later, and nothing that gopls would look at files for. Every
// call gopls may make meanwhile is answered.
//
// gopls registers what to watch as soon as the last view of a step has
// tried to load, while it may still diagnose that view, and the
// diagnosis reads every file gopls has said something of. So whether
// the directories of those files are watched one by one differs from
// run to run if the view holds them. Half of the sessions therefore
// watch no directory by itself, and the other half has folders whose
// views lie apart.
func loadSession(rng *rand.Rand) []step {
	s := standIn{env: reply{out: pick(rng, loadEnvs)}, tags: reply{out: pick(rng, loadTags)}, version: reply{out: pick(rng, versions)},
		sizes: loadSizes[rng.Intn(len(loadSizes))], packages: loadPackages[rng.Intn(len(loadPackages))]}
	apart := rng.Intn(2) == 0
	some := func(most int) string {
		list := make([]string, rng.Intn(most+1))
		for i := range list {
			uri := in(pick(rng, loadApart))
			if !apart {
				uri = "file://" + place
				if name := pick(rng, loadFolders); name != "" {
					uri = in(name)
				}
				if rng.Intn(25) == 0 {
					uri = ""
				}
			}
			list[i] = folder(uri, fmt.Sprintf("f%d", rng.Intn(3)))
		}
		return strings.Join(list, ",")
	}
	// A session whose views do not lie apart has neither the wish nor
	// the answer that makes gopls watch each directory by itself.
	wishes, replies := loadWishes, loadAnswers
	if !apart {
		wishes, replies = wishes[:len(wishes)-1], replies[:len(replies)-1]
	}
	// gopls numbers its calls from 1, and makes at most five for the
	// folders of one step.
	asked := 1
	answers := func(steps []step) []step {
		asked += 5
		for id := 1; id <= asked; id++ {
			steps = append(steps, result(id, pick(rng, replies)))
		}
		return steps
	}
	members := `"workspaceFolders":[` + some(3) + `],`
	if wish := pick(rng, wishes); wish != "" {
		members += `"initializationOptions":{` + wish + `},`
	}
	// gopls does the same for this editor unless it is told not to.
	if apart && rng.Intn(3) == 0 {
		members += `"clientInfo":{"name":"Visual Studio Code"},`
	}
	steps := []step{tool(s), call("i", "initialize", "{"+members+`"capabilities":`+pick(rng, loadEditors)+"}"), initialized}
	steps = answers(steps)
	for n := rng.Intn(3); n > 0; n-- {
		switch rng.Intn(4) {
		case 0:
			steps = append(steps, call(n, "gopls/sessions"))
		case 1:
			steps = append(steps, call(n, pick(rng, unimplemented)))
		default:
			steps = answers(append(steps, moved(nil, some(2), "")))
		}
	}
	if rng.Intn(3) > 0 {
		steps = append(steps, call("s", "shutdown"))
		if rng.Intn(3) == 0 {
			steps = append(steps, opened(nil, pick(rng, []string{"mod/a.go", "sub/a.go", "work/m/m.go"}), "go", 1, "package a\n"))
		}
		if rng.Intn(3) == 0 {
			steps = append(steps, note("exit"))
		}
	}
	return steps
}
