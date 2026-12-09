package main

import (
	"math/rand"
	"strings"
)

// What a made-up package of a graph is put together from.
var (
	graphIDs = []string{
		"m/a", "m/b", "m/c", "m/d", "m/a [m/a.test]", "m/a_test [m/a.test]", "m/a.test", "m/b [m/a.test]", "fmt", "unsafe",
		"builtin", "command-line-arguments", "m/c.test", "$WS/...", "builtin [builtin.test]", "x/command-line-arguments",
	}
	graphDirs    = []string{"$WS/a", "$WS/a", "$WS/b", "$WS/c", "$WS", "/goroot/src/fmt", "$WS/mod/x", ""}
	graphFiles   = []string{"a.go", "b.go", "a_test.go", "/cache/ab-d", "$WS/mod/x/x.go", "$WS/a/a.go", "$WS/b/b.go", "c.go"}
	graphModules = []string{
		inM, `"Module":{"Path":"x/command-line-arguments","GoMod":"$WS/x/go.mod"}`, `"Module":{"Path":"far","Version":"v1.0.0","Dir":"$WS/mod/far@v1.0.0","GoMod":"$WS/mod/far@v1.0.0/go.mod"}`,
	}
	graphFilters = []string{"-a", "-b", "+a", "-**/x", "-mod", "+mod/x", "-**", "-c", "-node_modules"}
	graphCaches  = []string{"/gp/pkg/mod", "/gp/pkg/mod", "$WS/mod", "$WS", "$WS/a"}
	graphFolders = []string{"$WS", "$WS", "$WS", "$WS/a", "$WS/b"}
)

// fewFiles is a JSON list of none, one or two of pool. With more,
// go/packages has room left behind a list, and files that a second
// listing adds land on each other: see sourceFiles.
func fewFiles(rng *rand.Rand, pool []string) string {
	picked := make([]string, rng.Intn(3))
	for i := range picked {
		picked[i] = `"` + pick(rng, pool) + `"`
	}
	return "[" + strings.Join(picked, ",") + "]"
}

// graphPackage is a package as go list prints one, made up so that
// the packages of a stream import each other now and then.
func graphPackage(rng *rand.Rand) string {
	id := pick(rng, graphIDs[:10])
	if rng.Intn(5) == 0 {
		id = pick(rng, graphIDs)
	}
	name := pick(rng, []string{"a", "a", "b", "main", ""})
	members := []string{`"ImportPath":"` + id + `"`, `"Dir":"` + pick(rng, graphDirs) + `"`, `"Name":"` + name + `"`}
	maybe := func(one int, member func() string) {
		if rng.Intn(one) == 0 {
			members = append(members, member())
		}
	}
	files := fewFiles(rng, graphFiles)
	members = append(members, `"GoFiles":`+files)
	switch rng.Intn(4) {
	case 0:
		members = append(members, `"CompiledGoFiles":`+fewFiles(rng, graphFiles))
	case 1:
	default:
		members = append(members, `"CompiledGoFiles":`+files)
	}
	maybe(5, func() string { return `"SFiles":["a.s"],"CFiles":["a.c"]` })
	maybe(5, func() string { return `"IgnoredGoFiles":` + fewFiles(rng, graphFiles) })
	maybe(2, func() string {
		imports := make([]string, 1+rng.Intn(3))
		for i := range imports {
			imports[i] = `"` + pick(rng, graphIDs) + `"`
		}
		return `"Imports":[` + strings.Join(imports, ",") + `]`
	})
	maybe(6, func() string { return `"ImportMap":{"` + pick(rng, graphIDs) + `":"` + pick(rng, graphIDs) + `"}` })
	maybe(3, func() string { return pick(rng, graphModules) })
	maybe(6, func() string { return `"ForTest":"` + pick(rng, []string{"m/a", "m/a", "builtin", "m/b"}) + `"` })
	maybe(2, func() string { return `"DepOnly":` + pick(rng, []string{"true", "false"}) })
	maybe(6, func() string { return `"Error":` + listedError(rng) })
	maybe(8, func() string { return `"DepsErrors":[` + listedError(rng) + `]` })
	return "{" + strings.Join(members, ",") + "}\n"
}

// graphListing is a load that mostly lists packages: up to eight of
// them, for the words gopls asks a view with.
func graphListing(rng *rand.Rand) listing {
	var out strings.Builder
	for range 1 + rng.Intn(8) {
		out.WriteString(graphPackage(rng))
	}
	query := oneOf(rng, [][]string{{"./..."}, {"$WS/...", "builtin"}, {"$WS/a/a.go"}, {"m/a", "m/b"}})
	l := lists(out.String(), query...)
	l.files = []string{"a/a.go", "b/b.go"}
	return l
}

// randomGraphed is a graph made up at random: of loads as the
// recorder of loads makes them up, or of loads with more packages.
func randomGraphed(rng *rand.Rand) graphed {
	load := func() listing {
		if rng.Intn(3) == 0 {
			return randomListing(rng)
		}
		return graphListing(rng)
	}
	c := graphed{first: load(), folder: pick(rng, graphFolders), gomodcache: pick(rng, graphCaches)}
	c.standalone = rng.Intn(8) == 0
	for range rng.Intn(3) {
		c.filters = append(c.filters, pick(rng, graphFilters))
	}
	if rng.Intn(2) == 0 {
		c.modules = map[string]string{"$WS/...": "m"}
	}
	if rng.Intn(2) == 0 {
		every := rng.Intn(4)
		c.drop = [2]int{every, rng.Intn(max(every, 1))}
		c.second = load()
	}
	return c
}

// randomFiltered is filters and paths made up at random.
func randomFiltered(rng *rand.Rand) filtered {
	parts := []string{"a", "b", "c", "**", "node_modules", "a.b", "mod", "..", "ab", "x"}
	words := func(most int) string {
		picked := make([]string, rng.Intn(most+1))
		for i := range picked {
			picked[i] = pick(rng, parts)
		}
		sep := "/"
		if rng.Intn(20) == 0 {
			sep = "//"
		}
		return strings.Join(picked, sep)
	}
	c := filtered{folder: pick(rng, []string{"/ws", "/ws", "/ws/a", "/"}), gomodcache: pick(rng, []string{"/gp/pkg/mod", "/ws/mod", "/ws", "/ws/a/b", "/ws2", ""})}
	for range rng.Intn(4) {
		c.filters = append(c.filters, pick(rng, []string{"-", "-", "+"})+words(3))
	}
	for range 1 + rng.Intn(6) {
		path := strings.ReplaceAll(words(5), "**", "y")
		if rng.Intn(4) == 0 {
			path = pick(rng, []string{"/ws/", "/", "/out/", "/ws/a/", "/ws/mod/"}) + path
		}
		c.paths = append(c.paths, path)
	}
	return c
}
