package main

import (
	"bufio"
	"fmt"
	"math/rand"
	"os"
	"path/filepath"
	"slices"
	"sort"
	"strconv"
	"strings"

	"golang.org/x/tools/go/packages"
	"golang.org/x/tools/gopls/internal/cache"
	"golang.org/x/tools/gopls/internal/cache/metadata"
	"golang.org/x/tools/gopls/internal/protocol"
)

// A graphed is the package graph of a snapshot as gopls builds it
// from one load or two: the packages of the first load go into an
// empty graph, some are taken out again, and those of the second load
// that the graph does not have are added, or all of them when the
// second load replaces: Snapshot.load never asks that of a graph, but
// Graph.Update takes a package in place of one it has.
type graphed struct {
	// The loads. A second one without a query is none.
	first, second listing
	// Whether the first load is one of a file that is a program of
	// its own. The second is none.
	standalone bool
	// The folder of the view, with $WS for the directory of the
	// loads, and the module cache of its Go environment.
	folder, gomodcache string
	// The setting directoryFilters of the folder.
	filters []string
	// The queries of the loads that ask for a whole module, with the
	// paths of the modules.
	modules map[string]string
	// After the first load, the packages at every place that leaves
	// drop[1] when divided by drop[0] are taken out, counted in the
	// order of their IDs. A drop[0] of 0 takes none.
	drop [2]int
	// Whether the packages of the second load go into the graph in
	// place of those it has.
	replace bool
}

// input is c as the input of a record: a line of what gopls's load
// reads from its view, then the first load as listing.input writes
// it, a line of a record separator, and the second load.
func (c graphed) input() string {
	standalone := ""
	if c.standalone {
		standalone = "1"
	}
	modules := make([]string, 0, len(c.modules))
	for query, module := range c.modules {
		modules = append(modules, query+"="+module)
	}
	sort.Strings(modules)
	replace := ""
	if c.replace {
		replace = "1"
	}
	head := []string{
		standalone, c.folder, c.gomodcache, strings.Join(c.filters, "\x1d"), strings.Join(modules, "\x1d"),
		strconv.Itoa(c.drop[0]), strconv.Itoa(c.drop[1]), replace,
	}
	return strings.Join(head, "\x1f") + "\n" + c.first.input() + "\n\x1e\n" + c.second.input()
}

// uriList is a list of URIs as text.
func uriList(list []protocol.DocumentURI) string {
	words := make([]string, len(list))
	for i, uri := range list {
		words[i] = string(uri)
	}
	return " [" + quotes(words) + "]"
}

// named is the IDs of pkgs as text.
func named(pkgs []*metadata.Package) string {
	ids := make([]string, len(pkgs))
	for i, mp := range pkgs {
		ids[i] = string(mp.ID)
	}
	return "[" + quotes(ids) + "]"
}

// sortedKeys is the keys of m in order.
func sortedKeys[K ~string, V any](m map[K]V) []K {
	list := make([]K, 0, len(m))
	for key := range m {
		list = append(list, key)
	}
	slices.Sort(list)
	return list
}

// packageText is a package of a graph on a line.
func packageText(mp *metadata.Package) string {
	var b strings.Builder
	fmt.Fprintf(&b, "P %s standalone=%v sizes=%v", quotes([]string{string(mp.ID), string(mp.PkgPath), string(mp.Name), string(mp.ForTest), mp.LoadDir}), mp.Standalone, mp.TypesSizes != nil)
	b.WriteString(uriList(mp.GoFiles) + uriList(mp.CompiledGoFiles) + uriList(mp.IgnoredFiles) + uriList(mp.OtherFiles) + uriList(mp.AsmFiles))
	b.WriteString(" errors[")
	for _, e := range mp.Errors {
		fmt.Fprintf(&b, "%d %s;", e.Kind, quotes([]string{e.Pos, e.Msg}))
	}
	b.WriteString("] deps[")
	for _, e := range mp.DepsErrors {
		fmt.Fprintf(&b, "%s [%s];", quotes([]string{e.Pos, e.Err}), quotes(e.ImportStack))
	}
	b.WriteString("] " + moduleText(mp.Module) + " imp[")
	for _, path := range sortedKeys(mp.DepsByImpPath) {
		fmt.Fprintf(&b, "%s;", quotes([]string{string(path), string(mp.DepsByImpPath[path])}))
	}
	b.WriteString("] pkg[")
	for _, path := range sortedKeys(mp.DepsByPkgPath) {
		fmt.Fprintf(&b, "%s;", quotes([]string{string(path), string(mp.DepsByPkgPath[path])}))
	}
	b.WriteString("]")
	return b.String()
}

// graphText is g as text: a line "P" for each package in the order
// of the IDs, a line "I" for each package that others import, with
// those in the order of their IDs, a line "W" for each package path
// and a line "F" for each file, with their packages in the order
// gopls keeps them in.
func graphText(g *metadata.Graph) string {
	lines := []string{"G"}
	for _, id := range sortedKeys(g.Packages) {
		mp := g.Packages[id]
		if mp.ID != id {
			panic("a package under another ID")
		}
		lines = append(lines, packageText(mp))
	}
	for _, id := range sortedKeys(g.ImportedBy) {
		by := slices.Clone(g.ImportedBy[id])
		slices.SortFunc(by, func(a, b *metadata.Package) int { return strings.Compare(string(a.ID), string(b.ID)) })
		lines = append(lines, "I "+strconv.Quote(string(id))+" "+named(by))
	}
	for _, path := range sortedKeys(g.ForPackagePath) {
		lines = append(lines, "W "+strconv.Quote(string(path))+" "+named(g.ForPackagePath[path]))
	}
	for _, uri := range sortedKeys(g.ForFile) {
		lines = append(lines, "F "+strconv.Quote(string(uri))+" "+named(g.ForFile[uri]))
	}
	return strings.Join(lines, "\n")
}

// step loads l as gopls's Snapshot.load does and adds what the graph
// g does not have. It returns the graph after it and what load says:
// "L" and the error of packages.Load, or "B" and the file of the
// package builtin, and then "E" and the error that ends the load,
// "M" and the error about modules with the errors of each module
// behind it, or "ok". With replace every package of the load goes
// into the graph.
func (c graphed) step(home string, l listing, standalone, replace bool, g *metadata.Graph) (*metadata.Graph, string) {
	pkgs, err, ws := l.load(home)
	if err != nil {
		return g, "L " + failure(err)
	}
	here := func(text string) string { return strings.ReplaceAll(text, workspace, ws) }
	modules := map[string]string{}
	for query, module := range c.modules {
		modules[here(query)] = module
	}
	filter := cache.RgoplsFilter(here(c.folder), here(c.gomodcache), c.filters)
	built := cache.RgoplsBuild(pkgs, ws, standalone, modules, filter)
	said := "B " + strconv.Quote(built.Builtin) + "\n"
	if built.Err != nil {
		return g, said + "E " + built.Err.Error()
	}
	updates := map[metadata.PackageID]*metadata.Package{}
	for id, mp := range built.Updates {
		if replace || g.Packages[id] == nil {
			updates[id] = mp
		}
	}
	g = g.Update(updates)
	if built.ModuleErr == nil {
		return g, said + "ok"
	}
	said += "M " + strconv.Quote(built.ModuleErr.Error())
	errs := cache.RgoplsModuleErrors(built.ModuleErr)
	for _, module := range sortedKeys(errs) {
		said += " " + strconv.Quote(module) + "["
		for _, e := range errs[module] {
			said += fmt.Sprintf("%d %s;", e.Kind, quotes([]string{e.Pos, e.Msg}))
		}
		said += "]"
	}
	return g, said
}

// answer is the graph of c after each of its steps, in the directory
// home, which the process is in: after the first load, after a line
// "D" with packages taken out, and after the second load.
func (c graphed) answer(home string) string {
	ws := filepath.Join(home, "ws")
	g, said := c.step(home, c.first, c.standalone, false, &metadata.Graph{})
	out := said + "\n" + graphText(g)
	if c.drop[0] > 0 {
		gone := map[metadata.PackageID]*metadata.Package{}
		for i, id := range sortedKeys(g.Packages) {
			if i%c.drop[0] == c.drop[1] {
				gone[id] = nil
			}
		}
		g = g.Update(gone)
		out += "\nD\n" + graphText(g)
	}
	if len(c.second.query) > 0 {
		g, said = c.step(home, c.second, false, c.replace, g)
		out += "\n" + said + "\n" + graphText(g)
	}
	// A file without a directory is one of the directory the server
	// runs in, which is home here.
	out = strings.ReplaceAll(out, ws, workspace)
	return strings.ReplaceAll(out, "file://"+home, "file://$CWD")
}

// torn says whether a package of l may get two imports of one
// package path that are different packages. gopls keeps the one it
// meets last in a walk over a Go map, so such a graph has several
// answers.
func torn(home string, l listing) bool {
	pkgs, err, _ := l.load(home)
	if err != nil {
		return false
	}
	seen := map[*packages.Package]bool{}
	var visit func(pkg *packages.Package) bool
	visit = func(pkg *packages.Package) bool {
		if seen[pkg] {
			return false
		}
		seen[pkg] = true
		ids := map[string]string{}
		for _, to := range pkg.Imports {
			if id, ok := ids[to.PkgPath]; ok && id != to.ID {
				return true
			}
			ids[to.PkgPath] = to.ID
		}
		for _, to := range pkg.Imports {
			if visit(to) {
				return true
			}
		}
		return false
	}
	return slices.ContainsFunc(pkgs, visit)
}

// recordGraphs writes the graphs gopls makes of the seeds and of n
// cases more. A graph that is not the same three times over, or that
// may differ, is built until no new answer has shown for a while:
// its record has every answer that was seen, in their order as
// texts, with a line "or" between two.
func recordGraphs(out *bufio.Writer, n int) {
	home, err := os.MkdirTemp("", "rgopls-graphs")
	must(err)
	defer os.RemoveAll(home)
	// The process looks for the go command in its own PATH.
	must(os.Setenv("PATH", filepath.Join(home, "bin")))
	must(os.Chdir(home))
	cases := graphSeeds()
	rng := rand.New(rand.NewSource(1))
	for i := 0; i < n; i++ {
		cases = append(cases, randomGraphed(rng))
	}
	unsteady := 0
	for _, c := range cases {
		answers := []string{c.answer(home)}
		tries := 2
		if c.first.sways || c.second.sways || torn(home, c.first) || (len(c.second.query) > 0 && torn(home, c.second)) {
			tries = 60
		}
		for ; tries > 0; tries-- {
			again := c.answer(home)
			if !slices.Contains(answers, again) {
				// An answer that changes: see what else it can be.
				answers = append(answers, again)
				tries = max(tries, 40)
			}
		}
		if len(answers) > 1 {
			unsteady++
		}
		slices.Sort(answers)
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(c.input()), strconv.Quote(strings.Join(answers, "\nor\n")))
	}
	fmt.Fprintf(os.Stderr, "%d graphs with an answer that changes\n", unsteady)
}

// recordFilters writes what gopls's directory filters say of the
// seeds and of n cases more. The input of a record is the folder,
// the module cache, the filters and the paths, with record
// separators between them and unit separators between the words,
// and the answer has two letters for
// each path: whether the filters alone include it as a path below
// the folder ("i" or "x"), and then whether the view leaves the file
// at that path below its folder out ("o") or keeps it ("k"). A path
// that starts with a slash is asked about as it is.
func recordFilters(out *bufio.Writer, n int) {
	cases := filterSeeds()
	rng := rand.New(rand.NewSource(1))
	for i := 0; i < n; i++ {
		cases = append(cases, randomFiltered(rng))
	}
	for _, c := range cases {
		join := func(words []string) string { return strings.Join(words, "\x1f") }
		input := c.folder + "\x1e" + c.gomodcache + "\x1e" + join(c.filters) + "\x1e" + join(c.paths)
		included := cache.PathIncludeFunc(c.filters)
		left := cache.RgoplsFilter(c.folder, c.gomodcache, c.filters)
		var answer strings.Builder
		for _, path := range c.paths {
			if included(path) {
				answer.WriteString("i")
			} else {
				answer.WriteString("x")
			}
			// The view is asked about a file: one below the folder,
			// unless the path starts at the root.
			file := path
			if !strings.HasPrefix(path, "/") {
				file = c.folder + "/" + path
			}
			if left(protocol.URIFromPath(file)) {
				answer.WriteString("o")
			} else {
				answer.WriteString("k")
			}
		}
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(input), strconv.Quote(answer.String()))
	}
}

// A filtered is a folder with its filters and paths to ask them
// about.
type filtered struct {
	folder, gomodcache string
	filters, paths     []string
}
