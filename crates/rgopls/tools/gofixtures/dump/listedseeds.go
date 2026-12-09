package main

// pk is a package as go list prints it: the import path id, a
// directory and a name, and more members.
func pk(id, more string) string {
	text := `{"ImportPath":"` + id + `","Dir":"$WS/p","Name":"p"`
	if more != "" {
		text += "," + more
	}
	return text + "}\n"
}

// dep is a package that is listed because another needs it.
func dep(id, more string) string {
	if more != "" {
		more = "," + more
	}
	return pk(id, `"DepOnly":true`+more)
}

// failed is a go list that printed text on its standard error and
// exited with 1.
func failed(text string) reply { return reply{err: text, code: 1} }

// with is l after change.
func (l listing) with(change func(*listing)) listing {
	change(&l)
	return l
}

// asking is l with out as what the command lists for words.
func (l listing) asking(words, out string) listing {
	l.asked = append(l.asked, said{words, reply{out: out}})
	return l
}

// absent is a directory that go list names in place of a package,
// with an error.
func absent(dir string) string {
	return `{"ImportPath":"` + dir + `","Error":{"Err":"no Go files"}}` + "\n"
}

// rooted is a listing of a directory without a package, against a
// command that says env of the Go environment and all of the modules.
func rooted(dir, env, all string) listing {
	l := lists(absent(dir), everything...)
	l.env, l.all = reply{out: env}, reply{out: all}
	return l
}

// ofFile is a listing of the file a/a.go, against a command that
// lists dir for its directory and file for the file itself.
func ofFile(dir, file reply) listing {
	l := lists("", "file=$WS/a/a.go")
	l.asked = []said{{"$WS/a", dir}, {"$WS/a/a.go", file}}
	l.other = failed("go: other words\n")
	return l
}

const (
	errNoFiles     = `"Error":{"Err":"no Go files in $WS/p"}`
	notImported    = `import \"m/cmd\" is a program, not an importable package`
	internalUse    = `use of internal package m/internal/x not allowed`
	cycle          = `"Error":{"ImportStack":["m/a","m/b (test)","m/a"],"Err":"import cycle not allowed"}`
	twoFiles       = `"GoFiles":["a.go","b.go"]`
	aModule        = `"Module":{"Path":"m","Main":true,"Dir":"$WS","GoMod":"$WS/go.mod","GoVersion":"1.27"}`
	replacedModule = `"Module":{"Path":"r","Version":"v1.2.3","Time":"2024-02-29T07:08:09Z","Replace":{"Path":"../r","Dir":"$WS/r","GoMod":"$WS/r/go.mod","GoVersion":"1.21","Replace":{"Path":"deep"}},"Dir":"$WS/r","GoMod":"$WS/r/go.mod","Indirect":true,"Error":{"Err":"bad"}}`
	cgoPackage     = `"GoFiles":["a.go"],"CgoFiles":["c.go","d.go"]`
	testOfA        = `"ForTest":"m/a","Imports":["m/a [m/a.test]","testing"],"ImportMap":{"m/a":"m/a [m/a.test]"}`
	modulesOfTwo   = `{"Path":"m","Main":true,"Dir":"$WS"}` + "\n" + `{"Path":"r","Dir":"$WS/r","Replace":{"Path":"../r"}}` + "\n" + `{"Path":"far","Version":"v1.0.0","Dir":"/cache/far@v1.0.0"}`
)

// listedSeeds are loads that each show one thing go/packages does
// with what the go command lists.
func listedSeeds() []listing {
	all := func(out string) listing { return lists(out, everything...) }
	oldGo := func(l *listing) { l.tags = reply{out: "[go1.1 go1.14]\n"} }
	seeds := []listing{
		// Nothing, and packages that nobody asked for.
		all(""),
		all(" \n\t "),
		all(dep("m/a", "")),
		lists(pk("m/a", "")),
		// A package with a dependency, and what is read of each.
		all(pk("m/a", twoFiles+`,"CompiledGoFiles":["a.go","b.go"],"Imports":["m/b","unsafe"],`+aModule) +
			dep("m/b", `"GoFiles":["b.go"],"Target":"/t","Export":"/e","EmbedPatterns":["*.txt"],"Deps":["x"]`) +
			dep("unsafe", `"GoFiles":["unsafe.go"],"CompiledGoFiles":["unsafe.go"]`)),
		all(pk("m/a", replacedModule)),
		all(pk("m/a", `"Module":{}`)),
		// The packages of a test.
		all(pk("m/a", twoFiles) + pk("m/a [m/a.test]", `"ForTest":"m/a","GoFiles":["a.go","a_test.go"]`) +
			pk("m/a_test [m/a.test]", testOfA) + pk("m/a.test", `"Imports":["m/a [m/a.test]","m/a_test [m/a.test]"]`) +
			dep("testing", "")),
		// Files: absolute ones, ones that climb, ones of other
		// languages, ones that are left out.
		all(pk("m/a", `"GoFiles":["a.go","/abs/b.go","x/../c.go","./d.go",""]`)),
		all(`{"ImportPath":"m/a","GoFiles":["a.go","/abs/b.go",""],"SFiles":["a.s"]}`),
		all(pk("m/a", `"CFiles":["a.c"],"CXXFiles":["a.cc"],"MFiles":["a.m"],"HFiles":["a.h"],"FFiles":["a.f"],"SFiles":["a.s"],"SwigFiles":["a.swig"],"SwigCXXFiles":["a.swigcxx"],"SysoFiles":["a.syso"],"IgnoredGoFiles":["i.go"],"IgnoredOtherFiles":["i.c"],"EmbedFiles":["e.txt","/abs/e"],"TestGoFiles":["t_test.go"],"XTestGoFiles":["x_test.go"]`)),
		// What the compiler gets.
		all(pk("m/a", twoFiles+`,"CompiledGoFiles":["a.go","a.s","b.c","/cache/ab-d","x.GO","dir.d/noext"]`)),
		all(pk("m/a", twoFiles+`,"CompiledGoFiles":["a.s"]`)),
		all(pk("m/a", twoFiles+`,"CompiledGoFiles":[]`)),
		all(pk("unsafe", twoFiles+`,"CompiledGoFiles":["unsafe.go"]`)),
		all(pk("unsafe [m/a.test]", twoFiles+`,"CompiledGoFiles":["unsafe.go"]`)),
		all(pk("unsafe2", twoFiles+`,"CompiledGoFiles":["unsafe.go"]`)),
		// cgo: its file of definitions comes after the Go files.
		all(pk("m/a", cgoPackage+`,"CompiledGoFiles":["a.go","/cache/cgo-types","c.cgo1.go","d.cgo1.go","a.s"]`)),
		all(pk("m/a", cgoPackage+`,"CompiledGoFiles":["a.go","types.c"]`)),
		all(pk("m/a", cgoPackage+`,"CompiledGoFiles":["a.go"]`)),
		all(pk("m/a", cgoPackage+`,"DepsErrors":[{"Err":"  first \n"},{"Pos":"x.go:1","Err":"second","ImportStack":["m/a"]}]`)),
		all(pk("m/a", cgoPackage+`,"Error":{"Pos":"c.go:1:1","Err":"cgo failed"}`)),
		all(pk("m/a", `"CgoFiles":[],"CompiledGoFiles":["a.s"]`)),
		all(pk("m/a", `"CgoFiles":["c.go"],"CompiledGoFiles":["types"]`)),
		// Imports: the map, the IDs, C.
		all(pk("m/a", `"Imports":["C","m/b","m/b","nowhere"]`) + dep("m/b", "") + dep("C", "")),
		all(pk("m/a", `"Imports":["a","b"],"ImportMap":{"a":"b","c":"C","d":"d"}`) + dep("a", "") + dep("b", "") + dep("C", "") + dep("d", "")),
		all(pk("m/a", `"Imports":["vendor/x"],"ImportMap":{"x":"vendor/x","y":"vendor/x"}`) + dep("vendor/x", "")),
		// The error of a package.
		all(pk("m/a", twoFiles+`,"Error":{"Pos":"a.go:1:2","Err":"\n\t expected 'package' \u00a0\n"}`)),
		all(pk("m/a", twoFiles+","+cycle)),
		all(pk("m/a", twoFiles+`,"Error":{"ImportStack":["m/a (test)","m/a (test) (test)"],"Err":" import cycle not allowed in test\n"}`)),
		all(pk("m/a", twoFiles+`,"Error":{"ImportStack":[],"Err":"import cycle not allowed"}`)),
		all(pk("m/a", twoFiles+`,"Error":{"ImportStack":["m/a"],"Err":"import cycle not allowed: more"}`)),
		// An error names a file of a package that has none.
		all(pk("m/a", `"Error":{"Pos":"a/a.go:1:1","Err":"expected ';'"}`)).with(func(l *listing) { l.files = []string{"a/a.go"} }),
		all(pk("m/a", `"Error":{"Pos":" $WS/a/a.go :1:1","Err":"expected ';'"}`)).with(func(l *listing) { l.files = []string{"a/a.go"} }),
		all(pk("m/a", `"Error":{"Pos":"a/../a//a.go","Err":"x"}`)).with(func(l *listing) { l.files = []string{"a/a.go"} }),
		all(pk("m/a", `"Error":{"Pos":"gone.go:1:1","Err":"a/a.go:3:4: expected ';'"}`)).with(func(l *listing) { l.files = []string{"a/a.go"} }),
		all(pk("m/a", `"Error":{"Pos":"","Err":"$WS/a/a.go: keyword"}`)).with(func(l *listing) { l.files = []string{"a/a.go"} }),
		all(pk("m/a", `"Error":{"Pos":":1:1","Err":" : x"}`)).with(func(l *listing) { l.files = []string{"a/a.go"} }),
		all(pk("m/a", `"Error":{"Pos":"a","Err":"x"}`)).with(func(l *listing) { l.files = []string{"a/a.go"} }),
		all(pk("m/a", `"Error":{"Pos":"gone.go:1:1","Err":"gone.go"}`)),
		all(pk("m/a", twoFiles+`,"Error":{"Pos":"a/a.go:1:1","Err":"x"}`)).with(func(l *listing) { l.files = []string{"a/a.go"} }),
		all(pk("m/a", `"CompiledGoFiles":["z.go"],"Error":{"Pos":"a/a.go:1:1","Err":"x"}`)).with(func(l *listing) { l.files = []string{"a/a.go"} }),
		all(pk("m/a", `"Error":{"ImportStack":["m/b","m/a"],"Pos":"a/a.go:1:1","Err":"x"}`)).with(func(l *listing) { l.files = []string{"a/a.go"} }),
		all(pk("m/a", `"Error":{"ImportStack":["m/a","m/b"],"Pos":"a/a.go:1:1","Err":"x"}`)).with(func(l *listing) { l.files = []string{"a/a.go"} }),
		all(pk("m/a", `"Error":{"ImportStack":["m/b","m/a"],"Pos":"a/a.go:1:1","Err":"x"}`)).with(func(l *listing) { l.files = []string{"a/a.go"}; oldGo(l) }),
		all(pk("m/a", `"Error":{"Pos":"a/a.go:1:1","Err":"x"}`)).with(func(l *listing) { l.files = []string{"a/a.go"}; oldGo(l) }),
		all(pk("unsafe", `"Error":{"Pos":"a/a.go:1:1","Err":"x"}`)).with(func(l *listing) { l.files = []string{"a/a.go"} }),
		// A package without an import path.
		all(pk("", `"Error":{"Pos":"a.go:1","Err":"broken"}`)),
		all(pk("", `"Error":{"Err":"broken"}`)),
		all(pk("m/a", "") + `{"Name":"x"}`),
		all(`{"Dir":"/d","Name":"n","GoFiles":["a.go","b c.go"],"CompiledGoFiles":[],"ImportMap":{"z":"y","a":"b"},"Imports":null,"Module":{"Path":"m"},"DepOnly":true,"DepsErrors":[{"Err":"e"},{"Err":"f"}],"ForTest":"t","Target":"/t","Export":"e","Deps":["d"],"EmbedPatterns":["p"]}`),
		all(`{}`),
		// A directory in place of a package: its import path follows
		// from the modules or from GOPATH.
		rooted("$WS/sub/x", inModule.out, modulesOfTwo),
		rooted("$WS", inModule.out, modulesOfTwo),
		rooted("$WS/r/in", inModule.out, modulesOfTwo),
		rooted("$WS/../ws/r/./in", inModule.out, modulesOfTwo),
		rooted("/cache/far@v1.0.0/x", inModule.out, modulesOfTwo),
		rooted("/elsewhere", inModule.out, modulesOfTwo),
		rooted("$WS/rr", inModule.out, modulesOfTwo),
		rooted("$WS/sub", inModule.out, `{"Path":"m","Main":true,"Dir":"$WS"}{"Path":"n","Main":true,"Dir":"$WS/sub"}{"Path":"o","Main":true,"Dir":"$WS/sub"}`),
		rooted("$WS/b/x", inModule.out, `{"Path":"one","Main":true,"Dir":"$WS/b/"}{"Path":"two","Main":true,"Dir":"$WS//b"}`),
		rooted("$WS/b/x", inModule.out, `{"Path":"two","Main":true,"Dir":"$WS//b"}{"Path":"one","Main":true,"Dir":"$WS/b/"}`),
		rooted("$WS/rel/x", inModule.out, `{"Path":"m/../n","Main":true,"Dir":"rel"}`),
		rooted("$WS/x", inModule.out, `{"Path":"","Main":true,"Dir":"$WS"}{"Path":"m","Main":true}{"Path":"m","Dir":"$WS"}{"Path":"m","Dir":"$WS","Replace":{"Path":""}}{"Path":"m","Dir":"$WS","Replace":null}`),
		rooted("$WS/x", inModule.out, `{"Path":"m","Main":true,"Dir":"$WS"} {"Path":7}`),
		rooted("$WS/x", inModule.out, `{"Path":"m","Main":true,"Dir":"$WS","Time":"yesterday"}`),
		rooted("$WS/x", inModule.out, `{"Path":"m","Main":true,"Dir":"$WS"} ]`),
		rooted("$WS/gp/src/g/h", noModule.out, ""),
		rooted("$WS/gp/src", noModule.out, ""),
		rooted("$WS/gp/other", noModule.out, ""),
		rooted("$WS/two/src/k", `{"GOMOD":"","GOPATH":"$WS/gp:$WS/two/:$WS/two"}`, ""),
		rooted("/src/k", `{"GOMOD":"","GOPATH":"/"}`, ""),
		rooted("$WS/x", `{"GOMOD":"","GOPATH":""}`, ""),
		rooted("$WS/x", `{"GOPATH":"$WS"}`, ""),
		rooted("$WS/src/x", `{"GOMOD":"","GOPATH":"$WS","GOMOD":"","GOPATH":"/nowhere","GOPATH":"$WS"}`, ""),
		rooted("$WS/x", `null`, ""),
		rooted("$WS/x", ``, ""),
		rooted("$WS/x", ` ]`, ""),
		rooted("$WS/x", `{"GOMOD":1}`, ""),
		rooted("$WS/x", `{"GOMOD":"/dev/null","GOPATH":"$WS"} junk`, oneModule.out),
		rooted("$WS/x", inModule.out, "").with(func(l *listing) { l.env = failed("go: no env\n") }),
		rooted("$WS/x", inModule.out, "").with(func(l *listing) { l.all = failed("go: no all\n") }),
		rooted("$WS/x", inModule.out, "").with(func(l *listing) { l.all, l.main = failed("go: no all\n"), failed("go: no main\n") }),
		rooted("$WS/x", inModule.out, "").with(func(l *listing) { l.all = failed("go: no such file or directory\n") }),
		// The build flags go to the commands that list, not to go env.
		rooted("$WS/sub/x", inModule.out, modulesOfTwo).with(func(l *listing) { l.flags = []string{"-tags=x", "-mod=mod"} }),
		// Two of them ask the command once, and one without an error
		// does not ask.
		all(absent("$WS/x") + absent("$WS/y") + absent("$WS/x")),
		all(`{"ImportPath":"$WS/x"}`),
		// One import path twice.
		all(pk("m/a", twoFiles) + pk("m/a", twoFiles)),
		all(pk("m/a", twoFiles) + pk("m/a", `"GoFiles":["a.go"]`)),
		all(pk("m/a", `"GoFiles":[]`) + pk("m/a", `"GoFiles":null`)),
		all(pk("m/a", `"ImportMap":{}`) + pk("m/a", "")),
		all(pk("m/a", `"ImportMap":{"a":"b","c":"d"}`) + pk("m/a", `"ImportMap":{"c":"d","a":"b"}`)),
		all(pk("m/a", `"ImportMap":{"a":"b","c":"d"}`) + pk("m/a", `"ImportMap":{"c":"d","a":"x"}`)),
		all(pk("m/a", `"ImportMap":{"a":"b"}`) + pk("m/a", `"ImportMap":{"a":"b","c":"d"}`)),
		all(pk("m/a", `"ImportMap":{"a":"b"}`) + pk("m/a", `"ImportMap":{"c":"b"}`)),
		all(pk("m/a", `"Module":{"Path":"m"}`) + pk("m/a", `"Module":{"Path":"m","Replace":null}`) + pk("m/a", `"Module":{"Path":"m","Replace":{}}`)),
		all(pk("m/a", `"Module":null`) + pk("m/a", `"Module":{}`)),
		all(pk("m/a", `"DepsErrors":[{"Err":"e"}]`) + pk("m/a", `"DepsErrors":[{"Err":"e","ImportStack":[]}]`)),
		all(pk("m/a", `"Module":{"Time":"2024-01-02T03:04:05Z"}`) + pk("m/a", `"Module":{"Time":"2024-01-02T3:04:05,000Z"}`)),
		all(pk("m/a", `"Module":{"Time":"2024-01-02T03:04:05.5+01:00"}`) + pk("m/a", `"Module":{"Time":"2024-01-02T03:04:05.500000000999+01:00"}`)),
		all(pk("m/a", `"Module":{"Time":"2024-01-02T03:04:05+00:00"}`) + pk("m/a", `"Module":{"Time":"2024-01-02T03:04:05-00:00"}`)),
		all(pk("m/a", `"Module":{"Time":"2024-01-02T03:04:05Z"}`) + pk("m/a", `"Module":{"Time":"2024-01-02T03:04:05+00:00"}`)),
		all(pk("m/a", `"Module":{"Time":"2024-01-02T03:04:05+01:00"}`) + pk("m/a", `"Module":{"Time":"2024-01-02T04:04:05+02:00"}`)),
		all(pk("m/a", `"Module":{"Time":"2024-01-02T03:04:05.1Z"}`) + pk("m/a", `"Module":{"Time":"2024-01-02T03:04:05.2Z"}`)),
		all(pk("m/a", `"Module":{"Time":"2024-01-02T03:04:05Z"}`) + pk("m/a", `"Module":{"Time":"2024-01-02T03:04:06Z"}`)),
		all(pk("m/a", `"Module":{"Time":"2024-01-02T03:04:05+01:00"}`) + pk("m/a", `"Module":{"Time":"2024-01-02T03:04:05-01:00"}`)),
		all(pk("m/a", `"Module":{"Time":"2024-01-02T03:04:05+01:30"}`) + pk("m/a", `"Module":{"Time":"2024-01-02T03:04:05+01:00"}`)),
		all(pk("m/a", `"DepOnly":true`) + pk("m/a", `"DepOnly":false`)),
		// The error of a package that must not be imported goes to
		// the package that imports it.
		all(pk("m/a", twoFiles) + pk("m/cmd", `"Error":{"ImportStack":["m/a"],"Pos":"a.go:3:8","Err":"`+notImported+`"}`) + pk("m/cmd", `"Name":"main"`)),
		all(pk("m/a", twoFiles) + pk("m/cmd", `"Error":{"ImportStack":["m/a","m/cmd"],"Err":"`+notImported+`"}`) + pk("m/cmd", `"Error":{"Err":"again"}`)),
		all(pk("m/cmd", `"Error":{"ImportStack":["m/a","m/b"],"Err":"`+internalUse+`"}`) + pk("m/cmd", "") + pk("m/a", `"Error":{"Err":"own"}`) + dep("m/b", "")),
		all(pk("m/cmd", `"Error":{"Err":"`+notImported+`"}`) + pk("m/cmd", "")),
		all(pk("m/cmd", `"Error":{"ImportStack":["m/cmd"],"Err":"`+internalUse+`"}`) + pk("m/cmd", "")),
		all(pk("m/cmd", `"Error":{"ImportStack":["nowhere"],"Err":"use of internal package"}`) + pk("m/cmd", `"Name":"second"`)),
		all(pk("m/cmd", `"Error":{"ImportStack":["nowhere"],"Err":"not allowed: use of internal package"}`) + pk("m/cmd", `"Name":"second"`)),
		all(pk("m/cmd", `"Error":{"ImportStack":["m/a"],"Err":"use of internal package m/internal/x"}`) + pk("m/cmd", `"Name":"second"`) + pk("m/a", "")),
		all(pk("m/cmd", `"Error":{"ImportStack":["m/a"],"Err":"that is not allowed"}`) + pk("m/cmd", `"Name":"second"`) + pk("m/a", "")),
		all(pk("m/cmd", `"Name":"first"`) + pk("m/cmd", `"Name":"second","Error":{"ImportStack":["m/a"],"Err":"`+notImported+`"}`) + pk("m/a", "")),
		all(dep("m/cmd", `"Error":{"Err":"plain"}`) + pk("m/cmd", `"Name":"second"`) + pk("m/cmd", `"Name":"third"`)),
		all(pk("m/cmd", `"Error":{"Err":"plain"}`) + dep("m/cmd", `"Name":"second"`)),
		all(absent("$WS/x") + pk("m/x", `"Name":"real"`)),
		all(pk("m/x", `"Name":"real"`) + absent("$WS/x")),
		// Text that is no package.
		all(pk("m/a", "") + `{"ImportPath":"m/b"`),
		all(pk("m/a", "") + `{"ImportPath":"m/b","GoFiles":"b.go"}`),
		all(pk("m/a", "") + `junk`),
		all(pk("m/a", "") + `] ` + pk("m/b", "")),
		all(pk("m/a", `"Module":{"Time":"2024-02-30T00:00:00Z"}`)),
		all(`[` + pk("m/a", "") + `]`),
		all(`null ` + pk("m/a", "")),
		// A command that fails, which go/packages often takes for an
		// answer.
		all("").with(func(l *listing) { l.other = failed("go: boom\n") }),
		all("").with(func(l *listing) { l.other = failed("stat $WS/zz: no such directory $WS/zz \n") }),
		all("").with(func(l *listing) { l.other = failed("named files must be .go files: x\n") }),
		all("").with(func(l *listing) { l.other = failed("open x: no such file or directory\n") }),
		all("").with(func(l *listing) { l.other = failed("go build m/empty: no Go files in $WS/empty\n") }),
		all("").with(func(l *listing) { l.other = reply{out: pk("m/a", twoFiles), err: "# m/a\ncc: error\n", code: 1} }),
		all("").with(func(l *listing) { l.other = reply{out: pk("m/a", twoFiles), err: "go: boom\n", code: 1} }),
		all("").with(func(l *listing) { l.other = reply{out: pk("m/a", twoFiles), err: "warning\n"} }),
		all("").with(func(l *listing) { l.other = reply{err: "flag provided but not defined: -pgo\n", code: 2} }),
		all("").with(func(l *listing) { l.other = reply{kill: 9} }),
		// The sizes of types and the release.
		all(pk("m/a", "")).with(func(l *listing) { l.sizes = reply{out: "amd64 xyz\n"} }),
		all(pk("m/a", "")).with(func(l *listing) { l.sizes = reply{out: "wasm gc\n"} }),
		all(`junk`).with(func(l *listing) { l.sizes = failed("go: no sizes\n") }),
		all(pk("m/a", "")).with(func(l *listing) { l.tags = failed("go: no tags\n") }),
		all(pk("m/a", "")).with(func(l *listing) { l.tags = reply{out: "[go1.1 go1.18]\n"} }),
		all(pk("m/a", "")).with(func(l *listing) { l.tags = reply{out: "[go1.1 go1.20]\n"} }),
		// The words of a query.
		lists(pk("m/a", ""), "m/a", "builtin"),
		lists(pk("m/a", ""), "pattern=a=b", "=x", "Foo=1", "a1=2", "x="),
		lists(pk("m/a", ""), "m/a", "foo=bar"),
		lists(pk("m/a", ""), "file=a.go", "pattern"),
		lists(pk("m/a", "")),
		lists(pk("m/a", ""), "./...").asking("./...", pk("m/b", "")),
		// The graph: a diamond, a package nobody reaches, a package
		// that is asked for and imported, imports that go in a ring.
		all(pk("m/a", `"Imports":["m/b","m/c"]`) + dep("m/b", `"Imports":["m/d"]`) + dep("m/c", `"Imports":["m/d"]`) + dep("m/d", "") + dep("m/lost", `"Imports":["m/d"]`)),
		all(pk("m/b", `"Imports":["m/a"]`) + pk("m/a", `"Imports":["m/c"]`) + dep("m/c", "")),
		all(pk("m/a", `"Imports":["m/b"]`) + dep("m/b", `"Imports":["m/a"]`)),
		all(pk("m/a", `"Imports":["m/a"]`)),
		all(pk("m/a", `"Imports":["m/b"]`) + dep("m/b", `"Imports":["m/c"]`) + dep("m/c", `"Imports":["m/a"]`)),
		all(pk("m/a", `"Imports":["m/b"]`) + pk("m/b", `"Imports":["m/a"]`)),
		all(pk("m/z", "") + pk("m/a", "") + pk("m/k", "")),
		// A ring with two ways in: Go walks the imports of a package
		// in the order of a map, so the import it leaves out changes.
		all(pk("m/r", `"Imports":["m/a","m/b"]`) + dep("m/a", `"Imports":["m/b"]`) + dep("m/b", `"Imports":["m/a"]`)).with(func(l *listing) { l.sways = true }),
	}
	return append(seeds, listedFileSeeds()...)
}

// listedFileSeeds are loads that ask for the package of a file.
func listedFileSeeds() []listing {
	in := pk("m/a", `"Dir":"$WS/a","GoFiles":["a.go","b.go"]`)
	out := reply{out: in}
	nothing := reply{}
	useless := reply{out: pk("m/a", errNoFiles)}
	args := `{"ImportPath":"command-line-arguments","Error":{"Err":"outside module"}}`
	unsupported := reply{err: "flag provided but not defined: -x\n", code: 2}
	second := func(l *listing) {
		l.query = append(l.query, "file=$WS/b/b.go")
		l.other = reply{out: pk("m/b", `"GoFiles":["b.go"]`)}
	}
	two := func(l listing, file, dir, list string) listing {
		l.query = append(l.query, "file="+file)
		return l.asking(dir, list).asking(file, list)
	}
	return []listing{
		// The directory lists the package of the file.
		ofFile(out, failing),
		ofFile(reply{out: in + pk("m/a [m/a.test]", `"GoFiles":["/x/a.go"]`) + pk("m/other", `"GoFiles":["z.go"]`) + dep("m/dep", `"GoFiles":["a.go"]`)}, failing),
		ofFile(reply{out: pk("m/a", `"GoFiles":["z.go"]`)}, failing),
		// Two packages hold it: they are asked for in the order of
		// their IDs, not in the order they are listed.
		ofFile(reply{out: pk("m/z", `"GoFiles":["a.go"]`) + pk("m/b", `"GoFiles":["a.go"]`)}, failing),
		ofFile(reply{out: pk("m/a", "") + pk("m/b", "")}, failing),
		ofFile(reply{out: pk("m/a", `"GoFiles":["a.go"],`+errNoFiles)}, failing),
		ofFile(reply{out: pk("m/a", `"CgoFiles":["a.go"]`)}, failing),
		// It does not, and the file is listed by itself.
		ofFile(nothing, out),
		ofFile(failing, out),
		ofFile(useless, out),
		ofFile(reply{out: pk("m/a", errNoFiles+`,"CgoFiles":["x.go"]`)}, out),
		ofFile(reply{out: dep("m/a", errNoFiles)}, reply{out: pk("m/z", `"GoFiles":["a.go"]`) + dep("m/y", "")}),
		// Nothing lists it: a package of its own.
		ofFile(nothing, nothing),
		ofFile(failing, nothing),
		ofFile(useless, nothing),
		// Neither can be listed: the first error, and none is none.
		ofFile(failing, failing),
		ofFile(nothing, failing),
		ofFile(useless, failing),
		ofFile(useless, failing).with(second),
		// The file cannot be listed: the error of the directory, and
		// without one nothing more is asked, of another file either.
		ofFile(failing, unsupported),
		ofFile(nothing, unsupported),
		ofFile(nothing, reply{out: "junk"}),
		ofFile(useless, unsupported).with(second),
		ofFile(nothing, nothing).with(func(l *listing) { l.flags = []string{"-tags=x"} }),
		ofFile(nothing, failing).with(func(l *listing) {
			l.query = []string{"./...", "file=$WS/a/a.go", "file=$WS/b/b.go"}
			l.asked = append(l.asked, said{"./...", reply{out: pk("m/first", "")}})
		}),
		// A file that only has an unsaved text.
		ofFile(nothing, reply{out: args}).with(func(l *listing) { l.unsaved = []string{"$WS/a/a.go"} }),
		ofFile(nothing, reply{out: args}).with(func(l *listing) { l.unsaved = []string{"$WS/a/other.go"} }),
		ofFile(nothing, reply{out: args}),
		ofFile(nothing, reply{out: `{"ImportPath":"$WS/a/a.go","Error":{"Err":"e"},"DepOnly":true}`}).with(func(l *listing) { l.unsaved = []string{"$WS/a/a.go"}; l.env = noModule }),
		ofFile(nothing, reply{out: `{"ImportPath":"$WS/a/a.go","Error":{"Err":"e"}}`}).with(func(l *listing) { l.unsaved = []string{"$WS/a/a.go"}; l.env = noModule }),
		ofFile(nothing, reply{out: `{"ImportPath":"$WS/a/a.go"}`}).with(func(l *listing) { l.unsaved = []string{"$WS/a/a.go"} }),
		ofFile(nothing, reply{out: `{"ImportPath":"command-line-arguments","GoFiles":["$WS/z.go"],"Error":{"Err":"e"}}`}).with(func(l *listing) { l.unsaved = []string{"$WS/a/a.go"} }),
		ofFile(nothing, reply{out: pk("m/q", errNoFiles)}).with(func(l *listing) { l.unsaved = []string{"$WS/a/a.go"} }),
		ofFile(nothing, reply{out: args + args}).with(func(l *listing) { l.unsaved = []string{"$WS/a/a.go"} }),
		ofFile(nothing, reply{out: args + pk("m/q", "")}).with(func(l *listing) { l.unsaved = []string{"$WS/a/a.go"} }),
		// A file that is no Go file, and paths that are not clean or
		// not absolute.
		lists("", "file=$WS/a/a.txt"),
		lists("", "file=$WS/a/a.txt").asking("$WS/a/a.txt", `{"ImportPath":"command-line-arguments","Error":{"Err":"e"}}`).with(func(l *listing) { l.unsaved = []string{"$WS/a/a.txt"} }),
		lists("", "file=$WS/a/a.GO"),
		lists("", "file=a/a.go").asking("$WS/a", in),
		lists("", "file=a.go").asking("$WS", pk("m", `"GoFiles":["a.go"]`)),
		lists("", "file=$WS/a/../a//a.go").asking("$WS/a", in),
		lists("", "file=$WS/a/../a//a.go"),
		lists("", "file=$WS/a/../a//a.go").asking("$WS/a/../a//a.go", args).with(func(l *listing) { l.unsaved = []string{"$WS/a/a.go"} }),
		lists("", "file=/a.go", "file="),
		// Two files: a package that is listed twice keeps what the
		// first said of it and gets the files of the second.
		two(two(lists(""), "$WS/a/a.go", "$WS/a", pk("m/a", `"Name":"first","GoFiles":["a.go","$WS/s.go"],"CompiledGoFiles":["a.go"],"SFiles":["a.s"],"IgnoredGoFiles":["i.go"],"EmbedFiles":["e"],"Imports":["m/b"],"Error":{"Err":"one"}`)+dep("m/b", "")),
			"$WS/b/a.go", "$WS/b", pk("m/a", `"Name":"second","GoFiles":["z.go","a.go","z.go","$WS/s.go"],"CompiledGoFiles":["z.go"],"SFiles":["a.s","b.s"],"IgnoredGoFiles":["i.go","j.go"],"EmbedFiles":["f","f"],"Imports":["m/c"]`)+dep("m/c", "")),
		two(two(lists(""), "$WS/a/a.go", "$WS/a", dep("m/a", `"GoFiles":["a.go"]`)), "$WS/b/a.go", "$WS/b", pk("m/a", `"GoFiles":["a.go"]`)),
		two(lists(pk("m/a", `"GoFiles":["x.go"]`), "./..."), "$WS/a/a.go", "$WS/a", pk("m/a", `"GoFiles":["a.go"]`)+pk("m/n", `"GoFiles":["a.go"]`)),
	}
}
