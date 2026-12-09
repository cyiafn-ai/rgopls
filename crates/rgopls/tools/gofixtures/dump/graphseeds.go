package main

import "strings"

// The module that the packages of the seeds are in, as go list
// prints it with a package.
const inM = `"Module":{"Path":"m","Main":true,"Dir":"$WS","GoMod":"$WS/go.mod","GoVersion":"1.27"}`

// gpk is a package as go list prints it: the import path id, the
// directory dir, a name, the JSON list files as its Go files and as
// those the compiler gets, unless it is empty, the import paths of
// imports, and more members.
func gpk(id, dir, name, files string, imports []string, more ...string) string {
	members := []string{`"ImportPath":"` + id + `"`, `"Dir":"` + dir + `"`, `"Name":"` + name + `"`}
	if files != "" {
		members = append(members, `"GoFiles":`+files, `"CompiledGoFiles":`+files)
	}
	if len(imports) > 0 {
		members = append(members, `"Imports":["`+strings.Join(imports, `","`)+`"]`)
	}
	members = append(members, more...)
	return "{" + strings.Join(members, ",") + "}\n"
}

// Packages that many seeds list.
var (
	only        = `"DepOnly":true`
	stdFmt      = gpk("fmt", "/goroot/src/fmt", "fmt", `["print.go"]`, nil, only, `"Standard":true`)
	stdUnsafe   = gpk("unsafe", "/goroot/src/unsafe", "unsafe", "", nil, only, `"GoFiles":["unsafe.go"]`, `"Standard":true`)
	stdTesting  = gpk("testing", "/goroot/src/testing", "testing", `["testing.go"]`, nil, only, `"Standard":true`)
	builtinPk   = gpk("builtin", "/goroot/src/builtin", "builtin", "", nil, `"GoFiles":["builtin.go"]`, `"Standard":true`)
	pkA         = gpk("m/a", "$WS/a", "a", `["a.go"]`, []string{"m/b", "fmt", "unsafe"}, inM)
	pkB         = gpk("m/b", "$WS/b", "b", `["b.go"]`, nil, inM)
	pkATest     = gpk("m/a [m/a.test]", "$WS/a", "a", `["a.go","a_test.go"]`, []string{"m/b", "fmt", "testing"}, inM, `"ForTest":"m/a"`)
	pkAX        = gpk("m/a_test [m/a.test]", "$WS/a", "a_test", `["x_test.go"]`, []string{"m/a [m/a.test]"}, inM, `"ForTest":"m/a"`, `"ImportMap":{"m/a":"m/a [m/a.test]"}`)
	pkAMain     = gpk("m/a.test", "$WS/a", "main", `["/cache/ab-d/_testmain.go"]`, []string{"m/a [m/a.test]", "m/a_test [m/a.test]", "testing"}, inM, `"ImportMap":{"m/a":"m/a [m/a.test]","m/a_test":"m/a_test [m/a.test]"}`)
	wholeModule = pkA + pkB + pkATest + pkAX + pkAMain + stdFmt + stdUnsafe + stdTesting + builtinPk
)

// graphOf is the graph of the one load l in the folder of the load,
// with a module cache elsewhere.
func graphOf(l listing) graphed {
	return graphed{first: l, folder: "$WS", gomodcache: "/gp/pkg/mod", modFiles: []string{"$WS/go.mod"}}
}

// with is c after change.
func (c graphed) with(change func(*graphed)) graphed {
	change(&c)
	return c
}

// then is c with a second load after the packages at the places
// that leave rest when divided by every are taken out.
func (c graphed) then(every, rest int, second listing) graphed {
	c.drop, c.second = [2]int{every, rest}, second
	return c
}

// moduleLoad is how gopls asks for the packages of the module in the
// directory of the load: out is what the go command lists.
func moduleLoad(out string) graphed {
	c := graphOf(lists(out, "$WS/...", "builtin"))
	c.modules = map[string]string{"$WS/...": "m"}
	return c
}

// The one module of a go command that knows none in the directory
// of the load.
const farModule = `{"Path":"far","Main":true,"Dir":"/far","GoMod":"/far/go.mod","GoVersion":"1.27"}`

// unloadable is a load that asks for the modules of queries, by the
// queries with the paths of the modules, against a go command whose
// one module is elsewhere. go/packages names a package with an error
// after the module that holds its directory, so only then does the
// package of a query keep the query as its path and count as the
// error of the module.
func unloadable(out string, queries map[string]string) graphed {
	l := lists(out, sortedKeys(queries)...)
	l.all = reply{out: farModule}
	c := graphOf(l)
	c.modules = queries
	return c
}

// replacing is c with a second load whose packages all go into the
// graph, in place of those it has.
func (c graphed) replacing(second listing) graphed {
	c.second, c.replace = second, true
	return c
}

// alone is a load of the file a/a.go as a program of its own, for
// which the go command lists out.
func alone(out string) graphed {
	c := graphOf(lists(out, "$WS/a/a.go"))
	c.standalone = true
	return c
}

// The package the go command makes of a file named on its command
// line.
func cla(files string, imports []string, more ...string) string {
	return gpk("command-line-arguments", "$WS/a", "main", files, imports, more...)
}

// graphSeeds is the graphs every rule of gopls's load, buildMetadata
// and metadata graph shows in.
func graphSeeds() []graphed {
	filtered := func(c graphed, filters ...string) graphed {
		c.filters = filters
		return c
	}
	cache := func(c graphed, gomodcache string) graphed {
		c.gomodcache = gomodcache
		return c
	}
	ring := lists(
		gpk("m/a", "$WS/a", "a", `["a.go"]`, []string{"m/b"})+gpk("m/b", "$WS/b", "b", `["b.go"]`, []string{"m/c"})+
			gpk("m/c", "$WS/c", "c", `["c.go"]`, []string{"m/a", "m/d"})+gpk("m/d", "$WS/d", "d", `["d.go"]`, nil), everything...)
	ring.sways = true
	return []graphed{
		// A module with a test, the standard library and builtin.
		moduleLoad(wholeModule),
		graphOf(lists(wholeModule, everything...)),
		// Nothing listed, and nothing that was asked for.
		graphOf(lists("", everything...)),
		graphOf(lists(stdFmt, everything...)),
		// A load that fails leaves the graph alone.
		graphOf(lists("", everything...).with(func(l *listing) { l.other = failed("go: boom\n") })),
		// A package without Go files is left out, also when the
		// compiler gets some.
		graphOf(lists(gpk("m/a", "$WS/a", "a", "", nil)+pkB, everything...)),
		graphOf(lists(gpk("m/a", "$WS/a", "a", "", nil, `"CompiledGoFiles":["a.go"]`)+pkB, everything...)),
		graphOf(lists(gpk("m/a", "$WS/a", "a", "", nil, `"GoFiles":["a.go"]`)+pkB, everything...)),
		// A file that a package lists twice is its file once, also for
		// the package of a file named on a command line, and a package
		// without a directory has its files where gopls runs.
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go","b.go","a.go"]`, nil)+
			gpk("m/c", "$WS/c", "c", "", nil, `"GoFiles":["c.go"]`, `"CompiledGoFiles":["d.go","c.go","d.go"]`), everything...)),
		graphOf(lists(cla("", nil, `"GoFiles":["a.go"]`, `"CompiledGoFiles":["a.go","a.go"]`), "$WS/a/a.go")),
		graphOf(lists(gpk("m/a", "", "a", `["a.go"]`, nil)+pkB, everything...)),
		// A module whose name holds the name of the package of files.
		graphOf(lists(pkB+gpk("m/a", "$WS/a", "a", `["a.go"]`, nil, `"Module":{"Path":"x/command-line-arguments/y","GoMod":"$WS/go.mod"}`), everything...)),
		// The package the go command names after a query for a module
		// that fails, with an error and without.
		moduleLoad(pkB + `{"ImportPath":"$WS/...","Error":{"Err":"go: module m: no such thing"}}` + "\n"),
		moduleLoad(pkB + `{"ImportPath":"$WS/...","GoFiles":["z.go"],"Dir":"$WS"}` + "\n"),
		graphOf(lists(pkB+`{"ImportPath":"$WS/...","Error":{"Err":"go: module m: no such thing"}}`+"\n", "$WS/...")),
		graphed{first: lists(`{"ImportPath":"$WS/...","Error":{"Pos":"a.go:1:1","Err":"first"}}`+"\n"+`{"ImportPath":"$WS/a/...","Error":{"Err":"second"}}`+"\n", "$WS/...", "$WS/a/..."),
			folder: "$WS", gomodcache: "/gp", modules: map[string]string{"$WS/...": "m", "$WS/a/...": "a/m"}, modFiles: []string{"$WS/go.mod"}},
		// With a go command that has no module there, the package of
		// a query stands for its module: an error it has is the error
		// of the module, the last package of a module counts with all
		// its errors, the modules are named in their order with the
		// first error of each, and a query without a module is a
		// package like others.
		unloadable(pkB+`{"ImportPath":"$WS/...","Error":{"Err":"go: module m: no such thing"}}`+"\n", map[string]string{"$WS/...": "m"}),
		unloadable(pkB+`{"ImportPath":"$WS/...","GoFiles":["z.go"],"Dir":"$WS"}`+"\n", map[string]string{"$WS/...": "m"}),
		unloadable(`{"ImportPath":"$WS/...","Error":{"Pos":"a.go:1:1","Err":"first"}}`+"\n"+`{"ImportPath":"$WS/a/...","Error":{"Err":"second"}}`+"\n",
			map[string]string{"$WS/...": "m", "$WS/a/...": "a/m"}),
		unloadable(`{"ImportPath":"$WS/...","Error":{"Err":"first"}}`+"\n"+`{"ImportPath":"$WS/a/...","Error":{"Err":"second"}}`+"\n",
			map[string]string{"$WS/...": "m", "$WS/a/...": "m"}),
		unloadable(`{"ImportPath":"$WS/...","Error":{"Err":"first"}}`+"\n"+`{"ImportPath":"$WS/a/...","Dir":"$WS/a","GoFiles":["a.go"]}`+"\n",
			map[string]string{"$WS/...": "m", "$WS/a/...": "m"}),
		unloadable(`{"ImportPath":"$WS/...","CgoFiles":["c.go"],"Error":{"Pos":"c.go:1:1","Err":"first"}}`+"\n"+pkB, map[string]string{"$WS/...": "m"}),
		unloadable(pkB+`{"ImportPath":"$WS/...","Name":"z","GoFiles":["z.go"],"Dir":"$WS","Error":{"Err":"no module"}}`+"\n", map[string]string{"$WS/...": ""}),
		// The package builtin gives its one file and is no package of
		// the graph, nor is one built for its test.
		graphOf(lists(pkB+gpk("builtin", "/goroot/src/builtin", "builtin", "", nil, `"GoFiles":["builtin.go","more.go"]`)+pkA, everything...)),
		graphOf(lists(builtinPk+gpk("m/z", "$WS/z", "z", `["z.go"]`, nil, `"Module":{"Path":"command-line-arguments"}`), everything...)),
		graphOf(lists(pkB+gpk("builtin [builtin.test]", "/goroot/src/builtin", "builtin", `["builtin.go","b_test.go"]`, nil, `"ForTest":"builtin"`), everything...)),
		graphOf(lists(gpk("m/k", "$WS/k", "k", `["k.go"]`, []string{"builtin"})+gpk("builtin", "/goroot/src/builtin", "builtin", "", nil, only, `"GoFiles":["builtin.go"]`, `"CompiledGoFiles":["builtin.go"]`), "m/k")),
		graphOf(lists(pkB+gpk("builtin", "/goroot/src/builtin", "builtin", "", nil, `"CompiledGoFiles":["builtin.go"]`), everything...)),
		graphOf(lists(pkB+gpk("m/builtin", "$WS/builtin", "builtin", `["b.go"]`, nil), everything...)),
		graphOf(lists(pkB+gpk("builtin_test [builtin.test]", "/goroot/src/builtin", "builtin_test", `["x_test.go"]`, nil, `"ForTest":"builtin"`), everything...)),
		// The program of a test: its path ends in .test, its name is
		// main, and its files are not in its directory.
		graphOf(lists(gpk("m/a.test", "$WS/a", "main", `["a.go"]`, nil), everything...)),
		graphOf(lists(gpk("m/a.test", "$WS/a", "main", `["a.go","/cache/x.go"]`, nil), everything...)),
		graphOf(lists(gpk("m/a.test", "$WS/a", "a", `["/cache/x.go"]`, nil), everything...)),
		graphOf(lists(gpk("m/a.test", "", "main", `["/cache/x.go"]`, nil), everything...)),
		graphOf(lists(gpk("m/a.test", "$WS/a", "main", `["/cache/x.go"]`, nil), everything...)),
		graphOf(lists(gpk("m/a.tes", "$WS/a", "main", `["/cache/x.go"]`, nil), everything...)),
		graphOf(lists(gpk("m/a.test", "$WS/a", "main", `["$WS/ab/x.go"]`, nil), everything...)),
		graphOf(lists(pkB+gpk("m/c.test [m/a.test]", "$WS/c", "main", `["/cache/ab-d"]`, nil, `"ForTest":"m/a"`), everything...)),
		graphOf(lists(gpk("m/b", "$WS/b", "b", `["b.go"]`, []string{"m/a.test"})+gpk("m/a.test", "$WS/a", "main", `["/cache/x.go"]`, nil, only), everything...)),
		// The filters of the folder leave a package out whose Go
		// files they all leave out, unless another package imports it.
		filtered(graphOf(lists(pkB+gpk("m/a", "$WS/a", "a", `["a.go"]`, nil), everything...)), "-a"),
		filtered(graphOf(lists(pkA+pkB+stdFmt+stdUnsafe, everything...)), "-b"),
		filtered(graphOf(lists(pkB+gpk("m/a", "$WS/a", "a", `["a.go","$WS/b/k.go"]`, nil), everything...)), "-a"),
		filtered(graphOf(lists(pkB+gpk("m/a", "$WS/a", "a", `["a.go","/out/k.go"]`, nil), everything...)), "-a", "-b", "+b"),
		filtered(graphOf(lists(pkB+gpk("m/a", "$WS/a", "a", "", nil, `"GoFiles":["k.go"]`, `"CompiledGoFiles":["$WS/b/k.go"]`), everything...)), "-a"),
		filtered(graphOf(lists(pkA+pkB+stdFmt+stdUnsafe, everything...)).with(func(c *graphed) { c.folder = "$WS/a" }), "-b", "-**"),
		filtered(graphOf(lists(pkA+pkB+stdFmt+stdUnsafe, everything...)).with(func(c *graphed) { c.folder = "$WS/a" }), "-b"),
		cache(graphOf(lists(pkB+gpk("x.org/y", "$WS/mod/x.org/y@v1.0.0", "y", `["y.go"]`, nil), everything...)), "$WS/mod"),
		cache(graphOf(lists(pkB+gpk("x.org/y", "$WS/mod/x.org/y@v1.0.0", "y", `["y.go"]`, nil), everything...)), "$WS/mo"),
		cache(graphOf(lists(pkB+gpk("x.org/y", "$WS/mod/x.org/y@v1.0.0", "y", `["y.go"]`, nil), everything...)), "$WS"),
		filtered(graphOf(lists(pkB+gpk("m/a", "$WS/a", "a", `["$WS/x/../a/a.go"]`, nil)+gpk("m/c", "$WS/c", "c", `["$WS/a/../c/c.go"]`, nil), everything...)), "-a"),
		// A file that is a program of its own.
		alone(cla(`["a.go"]`, []string{"fmt"}) + stdFmt),
		alone(cla(`["a.go"]`, nil) + pkB),
		alone(cla(`["a.go"]`, nil) + gpk("m/a.test", "$WS/a", "main", `["/cache/x.go"]`, nil) + gpk("command-line-arguments [command-line-arguments.test]", "$WS/a", "main", `["a.go"]`, nil, `"ForTest":"command-line-arguments"`)),
		alone(gpk("command-line-arguments [command-line-arguments.test]", "$WS/a", "main", `["a.go"]`, nil, `"ForTest":"command-line-arguments"`)),
		alone(""),
		alone(cla("", nil, `"GoFiles":["a.go"]`)),
		alone(cla("", nil, `"IgnoredGoFiles":["a.go"]`)),
		alone(cla(`["a.go","b.go"]`, nil)),
		// With cgo that failed it has two Go files, and no package is
		// made of it.
		alone(cla("", nil, `"GoFiles":["a.go"]`, `"CgoFiles":["c.go"]`)),
		alone(cla(`["a.go"]`, []string{"fmt"}, `"Module":{"Path":"command-line-arguments"}`) + stdFmt),
		// The package of files gets the first of its files into its ID
		// and its path, or else the first file that is left out.
		graphOf(lists(cla(`["a.go"]`, []string{"fmt"})+stdFmt, "$WS/a/a.go")),
		graphOf(lists(cla(`["a.go","b.go"]`, nil)+pkB, "$WS/a/a.go")),
		graphOf(lists(cla(`["a.go","b.go"]`, nil, `"IgnoredGoFiles":["i.go"]`)+pkB, "$WS/a/a.go")),
		graphOf(lists(gpk("m/k", "$WS/k", "k", `["k.go"]`, []string{"command-line-arguments"})+cla("", nil, only, `"CompiledGoFiles":["a.go"]`, `"IgnoredGoFiles":["i.go","j.go"]`), everything...)),
		// With the file behind them, the package of files and the one
		// made of it for a test stand in another order; two such
		// packages can come to one ID, and then the first counts and
		// what the other imports is not looked at; one that imports
		// the package that has its new ID imports itself.
		graphOf(lists(cla(`["a.go"]`, nil)+gpk("command-line-arguments [command-line-arguments.test]", "$WS/a", "main", `["a.go"]`, nil, `"ForTest":"command-line-arguments"`), "$WS/a/a.go")),
		graphOf(lists(gpk("command-line-arguments", "", "main", `["zz/a.go"]`, nil)+gpk("command-line-argumentszz", "", "main", `["/a.go"]`, []string{"m/b"})+gpk("m/b", "$WS/b", "b", `["b.go"]`, nil, only), everything...)),
		graphOf(lists(gpk("command-line-arguments", "", "main", `["a.go"]`, []string{"command-line-argumentsa.go", "m/b"})+gpk("command-line-argumentsa.go", "$WS/s", "s", `["s.go"]`, nil, only)+gpk("m/b", "$WS/b", "b", `["b.go"]`, nil, only), everything...)),
		graphOf(lists(gpk("m/k", "$WS/k", "k", `["k.go"]`, []string{"command-line-arguments"})+cla("", nil, only, `"CompiledGoFiles":["a.go"]`), everything...)),
		graphOf(lists(gpk("m/k", "$WS/k", "k", `["k.go"]`, []string{"command-line-arguments"})+cla(`["a.go"]`, nil, only), everything...)),
		graphOf(lists(gpk("m/b", "$WS/b", "b", `["b.go"]`, []string{"x/command-line-arguments/y"})+gpk("x/command-line-arguments/y", "$WS/y", "y", `["a.go","b.go"]`, nil, only), everything...)),
		// What a package imports: a package without files for the
		// compiler is missing, but for unsafe, as is one without a
		// name; a package does not import itself; two paths can name
		// one package.
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, []string{"m/gone", "m/nameless", "m/a", "unsafe", "m/b"})+pkB+
			gpk("m/nameless", "$WS/n", "", `["n.go"]`, nil, only)+gpk("unsafe", "", "unsafe", "", nil, only), everything...)),
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, []string{"m/a"}, `"Error":{"Err":"import cycle not allowed"}`), everything...)),
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, []string{"vendor/x/y", "m/b"}, `"ImportMap":{"x/y":"vendor/x/y","m/bb":"m/b"}`)+pkB+
			gpk("vendor/x/y", "$WS/vendor/x/y", "y", `["y.go"]`, nil, only), everything...)),
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, []string{"unsafe"})+gpk("unsafe", "$WS/u", "", "", nil, only), everything...)),
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, []string{"m/q", "m/b"})+pkB+gpk("m/q", "$WS/q", "q", "", nil, only), everything...)),
		// Two packages of one module that the go command describes
		// in two ways.
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, nil, `"Module":{"Path":"m","Dir":"$WS","GoMod":"$WS/go.mod"}`)+
			gpk("m/b", "$WS/b", "b", `["b.go"]`, nil, `"Module":{"Path":"m","Dir":"$WS/b","GoMod":"$WS/b/go.mod","GoVersion":"1.20"}`), everything...)),
		// Files of assembly, files that are left out, errors.
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, nil, `"SFiles":["a.s","b.S"]`, `"CFiles":["a.c"]`, `"HFiles":["s.s"]`, `"IgnoredGoFiles":["i.go"]`, `"IgnoredOtherFiles":["i.s"]`,
			`"Error":{"Pos":"a.go:1:1","Err":"wrong"}`, `"DepsErrors":[{"ImportStack":["m/a","m/q"],"Pos":"a.go:2:1","Err":"no q"}]`), everything...)),
		// Packages in a ring: the edges between them go, and each gets
		// an error if it has none.
		graphOf(ring),
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, []string{"m/b"}, `"Error":{"Err":"mine"}`)+gpk("m/b", "$WS/b", "b", `["b.go"]`, []string{"m/a"}), everything...).with(func(l *listing) { l.sways = true })),
		// One file in several packages: the package of files counts
		// only where no other has the file; one path for several
		// packages: those for tests come last, those with fewer files
		// first.
		graphOf(lists(wholeModule+cla(`["a.go"]`, nil), everything...)).then(0, 0, lists(gpk("command-line-arguments", "$WS/b", "main", `["only.go"]`, nil), "$WS/b/only.go")),
		graphOf(lists(cla("", nil, `"GoFiles":["a.go"]`, `"CompiledGoFiles":["a.go","shared.go"]`), "$WS/a/a.go")).
			then(0, 0, lists(cla("", nil, `"GoFiles":["b.go"]`, `"CompiledGoFiles":["b.go","shared.go"]`), "$WS/a/b.go")),
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go","b.go"]`, nil)+gpk("m/a [m/x.test]", "$WS/a", "a", `["a.go"]`, nil, `"ForTest":"m/x"`)+
			gpk("m/a [m/a.test]", "$WS/a", "a", `["a.go","b.go","c.go"]`, nil, `"ForTest":"m/a"`)+gpk("m/a [m/b.test]", "$WS/a", "a", `["a.go"]`, nil, `"ForTest":"m/b"`), everything...)),
		// Packages that go and a second load: what the graph has
		// stays as it is, what it lacks comes.
		graphOf(lists(wholeModule, everything...)).then(2, 0, lists(wholeModule, everything...)),
		graphOf(lists(wholeModule, everything...)).then(3, 1, lists(gpk("m/a", "$WS/a", "other", `["other.go"]`, nil)+gpk("m/b", "$WS/b", "other", `["other.go"]`, nil)+gpk("m/n", "$WS/n", "n", `["n.go"]`, []string{"m/a", "m/b"}), everything...)),
		graphOf(lists(wholeModule, everything...)).then(1, 0, lists(pkB, everything...)),
		graphOf(lists(wholeModule, everything...)).then(0, 0, lists("", everything...)),
		graphOf(lists(wholeModule, everything...)).then(2, 1, lists("", everything...).with(func(l *listing) { l.other = failed("go: boom\n") })),
		// A second load whose packages take the places of those the
		// graph has.
		graphOf(lists(wholeModule, everything...)).replacing(lists(gpk("m/a", "$WS/a", "other", `["other.go"]`, nil)+gpk("m/b", "$WS/b", "b", `["b.go","c.go"]`, []string{"m/a"})+gpk("m/n", "$WS/n", "n", `["n.go"]`, nil), everything...)),
		// A ring through a package the graph had: only the packages
		// that come lose their edges.
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, []string{"m/b"})+gpk("m/b", "$WS/b", "b", `["b.go"]`, []string{"m/c"})+gpk("m/c", "$WS/c", "c", `["c.go"]`, nil), everything...)).
			then(3, 2, lists(gpk("m/c", "$WS/c", "c", `["c.go"]`, []string{"m/a", "m/d"})+gpk("m/a", "$WS/a", "a", `["a.go"]`, []string{"m/b"}, only)+gpk("m/b", "$WS/b", "b", `["b.go"]`, []string{"m/c"}, only)+gpk("m/d", "$WS/d", "d", `["d.go"]`, nil, only), "m/c")),
		// Packages that went come again and close two rings through
		// those that stayed: a package that has an error keeps it
		// alone, and an edge out of the ring stays.
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, []string{"m/b"})+gpk("m/b", "$WS/b", "b", `["b.go"]`, []string{"m/c"})+
			gpk("m/c", "$WS/c", "c", `["c.go"]`, []string{"m/d"})+gpk("m/d", "$WS/d", "d", `["d.go"]`, nil), everything...)).
			then(2, 1, lists(gpk("m/b", "$WS/b", "b", `["b.go"]`, []string{"m/c", "m/e"}, `"Error":{"Err":"mine"}`)+gpk("m/d", "$WS/d", "d", `["d.go"]`, []string{"m/a", "m/e"})+
				gpk("m/a", "$WS/a", "a", `["a.go"]`, nil, only)+gpk("m/c", "$WS/c", "c", `["c.go"]`, nil, only)+gpk("m/e", "$WS/e", "e", `["e.go"]`, nil, only), "m/b", "m/d")),
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, []string{"m/b"})+gpk("m/b", "$WS/b", "b", `["b.go"]`, nil)+
			gpk("m/c", "$WS/c", "c", `["c.go"]`, []string{"m/d"})+gpk("m/d", "$WS/d", "d", `["d.go"]`, nil), everything...)).
			then(2, 1, lists(gpk("m/b", "$WS/b", "b", `["b.go"]`, []string{"m/a", "m/c"})+gpk("m/d", "$WS/d", "d", `["d.go"]`, []string{"m/c", "m/b"})+
				gpk("m/a", "$WS/a", "a", `["a.go"]`, nil, only)+gpk("m/c", "$WS/c", "c", `["c.go"]`, nil, only), "m/b", "m/d")),
		// A ring of two, two rings that share nothing, and a package
		// that comes and imports one that came before it and is in no
		// ring.
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, nil)+gpk("m/b", "$WS/b", "b", `["b.go"]`, []string{"m/a"}), everything...)).
			then(2, 0, lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, []string{"m/b"})+gpk("m/b", "$WS/b", "b", `["b.go"]`, nil, only), "m/a")),
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, []string{"m/b"})+gpk("m/b", "$WS/b", "b", `["b.go"]`, nil)+
			gpk("m/c", "$WS/c", "c", `["c.go"]`, []string{"m/d"})+gpk("m/d", "$WS/d", "d", `["d.go"]`, nil), everything...)).
			then(2, 1, lists(gpk("m/b", "$WS/b", "b", `["b.go"]`, []string{"m/a"})+gpk("m/d", "$WS/d", "d", `["d.go"]`, []string{"m/c"})+
				gpk("m/a", "$WS/a", "a", `["a.go"]`, nil, only)+gpk("m/c", "$WS/c", "c", `["c.go"]`, nil, only), "m/b", "m/d")),
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, nil)+gpk("m/b", "$WS/b", "b", `["b.go"]`, []string{"m/c"})+gpk("m/c", "$WS/c", "c", `["c.go"]`, nil), everything...)).
			then(2, 0, lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, nil)+gpk("m/c", "$WS/c", "c", `["c.go"]`, []string{"m/a", "m/b"})+gpk("m/b", "$WS/b", "b", `["b.go"]`, nil, only), "m/a", "m/c")),
		// Two imports of one package path that are two packages.
		graphOf(lists(gpk("m/a", "$WS/a", "a", `["a.go"]`, []string{"m/b", "m/b [m/x.test]"})+pkB+gpk("m/b [m/x.test]", "$WS/b", "b", `["b.go"]`, nil, only, `"ForTest":"m/x"`), everything...)),
		// Which packages are the user's own. In a view of modules:
		// those of a module whose go.mod file is one of the view's.
		// For a package without a module the go.mod file nearest to
		// its first file counts, on disk or open.
		view(wholeModule, func(c *graphed) { c.modFiles = nil }),
		view(wholeModule, func(c *graphed) { c.modFiles = []string{"$WS/a/go.mod"} }),
		view(wholeModule, func(c *graphed) { c.viewType, c.modFiles = "GoWork", []string{"$WS/x/go.mod", "$WS/go.mod"} }),
		view(bare, func(c *graphed) {}),
		view(bare, func(c *graphed) { c.exists = []string{"$WS/go.mod"} }),
		view(bare, func(c *graphed) { c.modFiles = []string{"$WS/go.mod", ""} }),
		view(bare, func(c *graphed) { c.exists = []string{"$WS/go.mod", "$WS/a/go.mod"} }),
		view(bare, func(c *graphed) { c.exists, c.modFiles = []string{"$WS/a/go.mod"}, []string{"$WS/a/go.mod"} }),
		view(bare, func(c *graphed) { c.open, c.modFiles = []string{"$WS/a/go.mod"}, []string{"$WS/a/go.mod"} }),
		view(bare, func(c *graphed) {
			c.exists, c.modFiles = []string{"$WS/a/b/go.mod", "$WS/ago.mod", "$WS/a/go.mod/x"}, []string{"$WS/a/go.mod"}
		}),
		view(gpk("m/a", "$WS/a", "a", `["a.go"]`, nil, `"Module":{"Path":"m"}`)+gpk("m/b", "$WS/b", "b", "", nil, `"GoFiles":["b.go"]`, `"CompiledGoFiles":["$WS/a/k.go","b.go"]`),
			func(c *graphed) {
				c.exists, c.modFiles = []string{"$WS/a/go.mod", "$WS/b/go.mod"}, []string{"$WS/a/go.mod", ""}
			}),
		// A package needs a file that is not below a directory vendor
		// and that the filters keep. One that a kept package imports
		// is in the graph all the same.
		view(pkB+gpk("m/vendor/x", "$WS/vendor/x", "x", `["x.go"]`, nil, inM)+gpk("m/y", "$WS/y", "y", `["y.go","$WS/vendor/y.go"]`, nil, inM)+
			gpk("m/vendors/z", "$WS/vendors/z", "z", `["z.go"]`, nil, inM), func(c *graphed) {}),
		view(pkA+pkB+stdFmt+stdUnsafe, func(c *graphed) { c.filters = []string{"-b"} }),
		view(pkB+gpk("m/a", "$WS/a", "a", "", nil, inM, `"GoFiles":["$WS/b/k.go"]`, `"CompiledGoFiles":["a.go"]`), func(c *graphed) { c.filters = []string{"-a"} }),
		// A package made for a test counts for the package it tests,
		// unless it is another package made anew for that test.
		view(wholeModule+gpk("m/b [m/a.test]", "$WS/b", "b", `["b.go"]`, nil, inM, `"ForTest":"m/a"`)+
			gpk("m/b_test [m/a.test]", "$WS/b", "b_test", `["b_test.go"]`, nil, inM, `"ForTest":"m/a"`), func(c *graphed) {}),
		// Without modules, or with the setting expandWorkspaceToModule
		// off, a package needs a file in the folder.
		view(wholeModule, func(c *graphed) { c.viewType, c.folder = "GOPATH", "$WS/a" }),
		view(wholeModule, func(c *graphed) { c.viewType, c.folder = "AdHoc", "$WS/b" }),
		view(wholeModule, func(c *graphed) { c.viewType, c.folder, c.modFiles = "GoPackagesDriver", "$WS/b", nil }),
		view(wholeModule, func(c *graphed) { c.narrow, c.folder = true, "$WS/a" }),
		view(wholeModule, func(c *graphed) { c.narrow, c.folder, c.modFiles = true, "$WS/a", nil }),
		view(wholeModule, func(c *graphed) { c.viewType, c.folder = "GOPATH", "$WS/ab" }),
		view(pkB+gpk("m/a", "$WS/a", "a", "", nil, inM, `"GoFiles":["/out/k.go"]`, `"CompiledGoFiles":["a.go"]`), func(c *graphed) { c.narrow = true }),
		view(pkB+gpk("m/a", "$WS/a", "a", "", nil, inM, `"GoFiles":["$WS/b/k.go"]`, `"CompiledGoFiles":["a.go"]`), func(c *graphed) { c.viewType, c.folder = "AdHoc", "$WS/b" }),
		// A package with an open file is the user's own wherever it
		// is.
		view(wholeModule, func(c *graphed) { c.modFiles, c.open = nil, []string{"/goroot/src/fmt/print.go", "$WS/b/b.go"} }),
		view(pkB+gpk("m/vendor/x", "$WS/vendor/x", "x", `["x.go"]`, nil, inM), func(c *graphed) { c.viewType, c.folder, c.open = "AdHoc", "/out", []string{"$WS/vendor/x/x.go"} }),
		view(pkB+gpk("m/a", "$WS/a", "a", "", nil, `"GoFiles":["k.go"]`, `"CompiledGoFiles":["$WS/b/k.go"]`), func(c *graphed) { c.modFiles, c.open = nil, []string{"$WS/a/k.go"} }),
		view(pkB+gpk("m/a", "$WS/a", "a", "", nil, `"GoFiles":["k.go"]`, `"CompiledGoFiles":["$WS/b/k.go"]`), func(c *graphed) { c.modFiles, c.open = nil, []string{"$WS/b/k.go"} }),
		view(pkA+pkB+stdFmt+stdUnsafe, func(c *graphed) { c.modFiles, c.open = nil, []string{"$WS/a/a.s", "$WS/b"} }),
		// An open file gives every package it is in, and the open
		// files come in the order of their URIs, not of the packages.
		view(wholeModule, func(c *graphed) { c.modFiles, c.open = nil, []string{"$WS/a/a.go"} }),
		view(gpk("m/z", "$WS/a", "z", `["a.go"]`, nil, inM)+gpk("m/y", "$WS/b", "y", `["b.go"]`, nil, inM)+gpk("m/x", "$WS/c", "x", `["c.go"]`, nil, inM),
			func(c *graphed) { c.modFiles, c.open = nil, []string{"$WS/a/a.go", "$WS/b/b.go", "$WS/c/c.go"} }),
		// The package of files named on a command line is the user's
		// own only as a program of its own with an open file, and
		// while no other package has all its files.
		alone(cla(`["a.go"]`, nil)).with(func(c *graphed) { c.open = []string{"$WS/a/a.go"} }),
		alone(cla(`["a.go"]`, nil)),
		graphOf(lists(cla(`["a.go"]`, nil), "$WS/a/a.go")).with(func(c *graphed) { c.open = []string{"$WS/a/a.go"} }),
		alone(cla(`["a.go"]`, nil)).with(func(c *graphed) { c.open = []string{"$WS/a/a.go"} }).then(0, 0, lists(pkA+pkB+stdFmt+stdUnsafe, everything...)),
		alone(cla("", nil, `"GoFiles":["a.go"]`, `"CompiledGoFiles":["a.go","z.go"]`)).with(func(c *graphed) { c.open = []string{"$WS/a/a.go"} }).then(0, 0, lists(pkA+pkB+stdFmt+stdUnsafe, everything...)),
	}
}

// Two packages that the go command lists without a module.
var bare = gpk("m/a", "$WS/a", "a", `["a.go"]`, nil) + gpk("m/b", "$WS/b", "b", `["b.go"]`, nil)

// view is the graph of a load that lists out, as a view sees it
// that differs by change from the view of one module in the folder
// of the load.
func view(out string, change func(*graphed)) graphed {
	return graphOf(lists(out, everything...)).with(change)
}

// filterSeeds is the filters and paths every rule of gopls's
// directory filters shows in.
func filterSeeds() []filtered {
	paths := []string{
		"", "a", "a/b", "a/b/c", "ab", "b", "a/x/y/b", "a/x/y/b/c", "node_modules", "x/node_modules/y", "mod", "mod/x", "2/mod", "a.b", "axb",
		"a\nb/x\ny/c", "a\nb/xy/c", "a\nb/c", "a*b", "..", "/out", "/ws", "/ws2/mod/x", "/wsa", "//a", "a//b",
	}
	one := func(filters ...string) filtered {
		return filtered{folder: "/ws", gomodcache: "/gp/pkg/mod", filters: filters, paths: paths}
	}
	cached := func(gomodcache string, filters ...string) filtered {
		return filtered{folder: "/ws", gomodcache: gomodcache, filters: filters, paths: paths}
	}
	return []filtered{
		one(), one("-node_modules"), one("-**/node_modules"), one("-a"), one("+a"), one("-a", "+a/b"), one("-a", "+a/b", "-a/b/c"),
		one("+a/b", "-a"), one("-a/**/b"), one("-a/**/b/**"), one("-**/b"), one("-**"), one("+**"), one("-"), one("+"), one("-**/**"), one("-**/**/b"),
		one("-a.b"), one("-a/../b"), one("-a/./b"), one("-/a"), one("-a//b"), one("-.."), one("-a\nb/**/c"), one("-a*b"), one("-**a"), one("-a**"),
		one("-a", "+**"), one("-**/a/**/b/**/c"), one("-", "+a"), one("+", "-a"), one("-\n"), one("-**/\n/**"),
		cached("/ws/mod"), cached("/ws"), cached("/ws2/mod"), cached("/ws/"), cached(""), cached("/ws/a*b"), cached("/ws/a/b", "+a"), cached("/ws//mod"),
		cached("/ws/mod/", "-b"), cached("/w"), cached("/ws/a\nb"), cached("/ws/**/b"), cached("/ws/.."),
		{folder: "/", gomodcache: "/gp", filters: []string{"-ws"}, paths: paths},
		{folder: "/ws/", gomodcache: "/ws/mod", filters: []string{"-a"}, paths: paths},
		{folder: "/ws/a", gomodcache: "/ws/a/mod", filters: []string{"-b"}, paths: append([]string{"/ws/a/b", "/ws/b", "/ws/a/mod/k", "/ws/ab"}, paths...)},
	}
}
