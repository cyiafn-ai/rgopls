package main

import (
	"math/rand"
	"path"
	"regexp"
	"slices"
	"strings"
)

// The pools for the edits of a vendor directory.
var (
	vendorPackages = []string{
		"example.com/x", "example.com/x/sub", "example.com/y", "example.com/z", "example.com/m/v",
		"fmt", "golang.org/x/net/idna", "example.com/x/internal/i",
	}
	vendorNotes = []string{
		"## explicit\n", "## explicit; go 1.20\n", "## go 1.21\n", "## explicit; go 1.99\n",
		"## explicit; go 1.27\n", "##explicit\n", "## workspace\n", "## explicit ; go 1.18 ; other\n",
	}
	vendorModuleLines = []string{
		"# example.com/x v1.0.0\n", "# example.com/x v1.1.0\n", "# example.com/y v1.0.0\n",
		"# example.com/z v1.0.0\n", "# example.com/x => ../x\n", "# example.com/x v1.0.0 => ../x\n",
		"# example.com/x v1.0.0 => example.com/y v1.0.0\n", "# example.com/x\n", "# example.com/x junk\n",
		"# example.com/m => ../m2\n",
	}
)

// requireLine finds a module and its version on a line of a go.mod
// file, in a block or alone.
var requireLine = regexp.MustCompile(`(?m)^\s*(?:require\s+)?([a-z][^\s()]*\.[^\s()]+)\s+(v[^\s/]+)\s*(?://.*)?$`)

// vendorDir is where the vendor directory of the input is: beside
// go.work in a workspace, else in the main module.
func vendorDir(in input) string {
	if isWorkspace(in) {
		return "vendor/"
	}
	return "m/vendor/"
}

// hasVendor reports whether the input has a vendor directory.
func hasVendor(in input) bool {
	dir := vendorDir(in)
	return slices.ContainsFunc(in.files, func(f file) bool { return strings.HasPrefix(f.path, dir) })
}

// vendoredPackages are the import paths of the directories of the
// vendor directory that hold a Go file.
func vendoredPackages(in input) []string {
	var found []string
	for _, f := range in.files {
		if rest, ok := strings.CutPrefix(f.path, vendorDir(in)); ok && strings.HasSuffix(rest, ".go") {
			if dir := path.Dir(rest); !slices.Contains(found, dir) {
				found = append(found, dir)
			}
		}
	}
	return found
}

// consistentModulesTxt is the modules.txt that go mod vendor would
// write for the requirements of goMod and the vendored packages, as
// far as the recorder knows: every requirement explicit, with the
// packages under its path.
func consistentModulesTxt(random *rand.Rand, goMod string, packages []string) string {
	var text strings.Builder
	for _, m := range requireLine.FindAllStringSubmatch(goMod, -1) {
		text.WriteString("# " + m[1] + " " + m[2] + "\n")
		text.WriteString(pick(random, []string{"## explicit\n", "## explicit; go 1.20\n", "## explicit; go 1.16\n"}))
		for _, p := range packages {
			if p == m[1] || strings.HasPrefix(p, m[1]+"/") {
				text.WriteString(p + "\n")
			}
		}
	}
	return text.String()
}

// editVendor edits the vendor directory of the main module: a line of
// modules.txt, a package of it, or the whole file.
func editVendor(random *rand.Rand, in *input, n names) {
	list := vendorDir(*in) + "modules.txt"
	at := slices.IndexFunc(in.files, func(f file) bool { return f.path == list })
	if at < 0 {
		in.files = append(in.files, file{list, ""})
		at = len(in.files) - 1
	}
	text := in.files[at].content
	lines := strings.SplitAfter(text, "\n")
	spot := random.Intn(len(lines))
	insert := func(line string) string {
		return strings.Join(lines[:spot], "") + line + strings.Join(lines[spot:], "")
	}
	switch random.Intn(9) {
	case 0:
		text = strings.Join(lines[:spot], "") + strings.Join(lines[spot+1:], "")
	case 1:
		text = insert(pick(random, vendorNotes))
	case 2:
		text = insert(pick(random, vendorModuleLines))
	case 3:
		text = insert(pick(random, vendorPackages) + "\n")
	case 4:
		name := path.Join(vendorDir(*in), pick(random, vendorPackages), pick(random, []string{"a.go", "b.go", "a_test.go"}))
		in.files = append(in.files, file{name, goSource(random, n)})
	case 5:
		text = strings.ReplaceAll(text, pick(random, versions[:3]), pick(random, versions[:3]))
	case 6:
		in.files = slices.Delete(in.files, at, at+1)
		return
	default:
		goMods, head := "", ""
		for _, f := range in.files {
			if path.Base(f.path) == "go.mod" && (f.path == "m/go.mod" || isWorkspace(*in)) && !strings.Contains(f.path, "@") {
				goMods += f.content + "\n"
			}
		}
		if isWorkspace(*in) {
			head = "## workspace\n"
		}
		text = head + consistentModulesTxt(random, goMods, vendoredPackages(*in))
	}
	in.files[at].content = text
}
