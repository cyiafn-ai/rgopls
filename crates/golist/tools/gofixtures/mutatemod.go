package main

import (
	"math/rand"
	"path"
	"regexp"
	"strings"
)

// The pools for the edits of required modules. Every version is one
// that the go command takes as it is written.
var (
	versions = []string{"v1.0.0", "v1.0.0", "v1.1.0", "v0.9.0", "v1.0.0-pre", "v2.0.0+incompatible"}
	depGo    = []string{"", "go 1.16\n", "go 1.20\n", "go 1.21\n", "go 1.22\n", "go 1.27\n", "go 1.99\n"}
	sumJunk  = []string{
		"junk\n", "a b c d\n", "\n", "example.com/x v1.0.0 h2:zzz\n", "  \t\n",
		"example.com/x v1.0.0/go.mod h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\n",
		"example.com/x v1.0.0 h1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=\n",
	}
	wrongHash = "h1:BBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBBB="
)

// majorSuffix finds a module path that ends in a major version. Such a
// module has no version of the pool, and a go.mod file that asks for
// one does not parse.
var majorSuffix = regexp.MustCompile(`/v[0-9]+\s*$`)

// requirement finds a line of a go.mod file that requires a module, in
// a block or alone, and its version.
var requirement = regexp.MustCompile(`^(\s*(?:require\s+)?[^\s()]+\s+)(v[^\s/]+)(.*\n)$`)

// wholeGoLine finds the go line of a go.mod file with its end. The
// start of a block is none: a new go line in its place would leave the
// rest of the block behind, which no reading of the file takes.
var wholeGoLine = regexp.MustCompile(`(?m)^go [^(\n]*\n`)

// names is what an edit may name: the path of the main module and the
// packages and directories of the module cache.
type names struct {
	module string
	// deps are the import paths of the directories of the module cache
	// that hold a file, and dirs those directories below mc.
	deps, dirs []string
	// others are the paths of the modules of a workspace.
	others []string
	// local are the import paths of the directories with a file that
	// replace lines put in the place of modules, and localDirs those
	// directories below the root of the input.
	local, localDirs []string
	// isGopath says that the input has packages in GOPATH.
	isGopath bool
}

// namesOf finds the names of an input.
func namesOf(in input) names {
	found := names{module: modulePath(in), isGopath: isGopath(in)}
	if isWorkspace(in) {
		_, found.others = moduleRoots(in)
	}
	seen := map[string]bool{}
	for _, c := range cachedModules(in.files) {
		for _, f := range c.files {
			dir := c.escaped + "@" + c.version + "/" + path.Dir(f.path)
			if !seen[dir] {
				seen[dir] = true
				found.dirs = append(found.dirs, path.Clean(dir))
				found.deps = append(found.deps, path.Join(c.path(), path.Dir(f.path)))
			}
		}
	}
	addReplaced(in, &found)
	return found
}

// imported is an import path for a file: one of the pool, or a package
// of the module cache.
func (n names) imported(random *rand.Rand) string {
	if n.isGopath && random.Intn(3) > 0 {
		return pick(random, gopathImports)
	}
	if len(n.local) > 0 && random.Intn(3) == 0 {
		return pick(random, n.local) + pick(random, []string{"", "", "", "", "/nosuch"})
	}
	if len(n.deps) > 0 && random.Intn(3) == 0 {
		return pick(random, n.deps) + pick(random, []string{"", "", "", "", "/nosuch"})
	}
	if len(n.others) > 0 && random.Intn(3) == 0 {
		return pick(random, n.others) + pick(random, workImports)
	}
	return strings.ReplaceAll(pick(random, importPaths), "$", n.module)
}

// pattern is a pattern for the command line: one of the pool, or a
// package or directory of the module cache.
func (n names) pattern(random *rand.Rand) string {
	if len(n.local) > 0 && random.Intn(4) == 0 {
		at := random.Intn(len(n.local))
		switch random.Intn(4) {
		case 0:
			return inK("$K/" + n.localDirs[at])
		case 1:
			return inK("$K/" + n.localDirs[at] + "/...")
		}
		return n.local[at]
	}
	if len(n.deps) > 0 && random.Intn(3) == 0 {
		at := random.Intn(len(n.deps))
		cache := *work + "/k0/mc/"
		switch random.Intn(4) {
		case 0:
			return cache + n.dirs[at]
		case 1:
			return cache + n.dirs[at] + "/..."
		}
		return n.deps[at]
	}
	pattern := strings.ReplaceAll(pick(random, patterns), "$M", *work+"/k0/m")
	pattern = strings.ReplaceAll(pattern, "$G", *work+"/goroot")
	return strings.ReplaceAll(pattern, "$", n.module)
}

// edit gives the file at path a new content, made from the old one, and
// reports whether the file is there.
func edit(in *input, path string, change func(string) string) bool {
	for i, f := range in.files {
		if f.path == path {
			in.files[i].content = change(f.content)
			return true
		}
	}
	return false
}

// editLines changes one of the lines of text that fit, when one does.
func editLines(random *rand.Rand, text string, fit *regexp.Regexp, change func([]string) string) string {
	all := strings.SplitAfter(text, "\n")
	var fitting []int
	for i, line := range all {
		if fit.MatchString(line) {
			fitting = append(fitting, i)
		}
	}
	if len(fitting) > 0 {
		at := fitting[random.Intn(len(fitting))]
		all[at] = change(fit.FindStringSubmatch(all[at]))
	}
	return strings.Join(all, "")
}

// editRequirement changes a line of a go.mod file that requires a
// module: it takes the line out, asks for another version, or says
// another thing about who needs it.
func editRequirement(random *rand.Rand, text string) string {
	return editLines(random, text, requirement, func(parts []string) string {
		switch random.Intn(4) {
		case 0:
			return ""
		case 1:
			if !majorSuffix.MatchString(parts[1]) {
				return parts[1] + pick(random, versions) + parts[3]
			}
		}
		if strings.Contains(parts[3], "// indirect") {
			return parts[1] + parts[2] + "\n"
		}
		return parts[1] + parts[2] + " // indirect\n"
	})
}

// requireLineFor is a line that requires a module of the cache, or one
// that is nowhere.
func requireLineFor(random *rand.Rand, modules []*cached) string {
	module, version := "example.com/nosuch", pick(random, versions)
	if len(modules) > 0 && random.Intn(5) > 0 {
		c := modules[random.Intn(len(modules))]
		module = c.path()
		if random.Intn(3) > 0 || majorSuffix.MatchString(module) {
			version = unescape(c.version)
		}
	}
	return "require " + module + " " + version + pick(random, []string{"", "", " // indirect"}) + "\n"
}

// godebugLines are godebug lines of a go.mod file, right and wrong. Each
// parses, so the go.mod file of a required module may have one.
var godebugLines = []string{
	"godebug panicnil=1\n", "godebug panicnil=1\n", "godebug http2client=0\n", "godebug nosuch=1\n",
	"godebug tlskyber=0\n", "godebug tlskyber=1\n", "godebug default=go1.21\n", "godebug default=go1.99\n",
	"godebug default=1.21\n", "godebug (\n\tpanicnil=1\n\tpanicnil=0\n)\n", "godebug (\n\tx509sha1=1\n)\n",
}

// otherLines are retract, tool and ignore lines of a go.mod file. Each
// parses, so the go.mod file of a required module may have one. $ is
// the path of the module of the file.
var otherLines = []string{
	"retract v1.0.0\n", "retract [v1.0.0, v1.1.0] // a reason\n", "retract (\n\tv0.1.0\n\tv0.2.0\n)\n",
	"tool $/sub\n", "tool $/cmd/c\n", "tool $/nosuch\n", "tool fmt\n", "tool example.org/other/cmd\n",
	"tool (\n\t$\n\t$/x\n)\n", "tool $/sub\ntool $/sub\n",
	"ignore ./sub\n", "ignore sub\n", "ignore ./x\n", "ignore deep\n", "ignore sub/deep\n", "ignore ./\n",
	"ignore .\n", "ignore ./cmd\n", "ignore internal\n", "ignore ./sub/deep/\n", "ignore y\n",
	"ignore (\n\t./data\n\tx\n)\n", "ignore \"\"\n", "ignore /sub\n", "ignore ./SUB\n", "ignore ../m\n",
	"ignore ./internal/x\n", "ignore su\n", "ignore ./su\n", "ignore vendor\n",
}

// wrongLines are such lines, and exclude lines, that the go command
// refuses in the go.mod file of a main module: those that do not
// parse, those that its version fixer refuses, and tool lines for
// what is no import path.
var wrongLines = []string{
	"retract v2.0.0\n", "retract [v1.0.0]\n", "retract\n", "tool ./sub\n", "tool $/..\n", "tool \"\"\n",
	"tool a b\n", "tool $/a!\n", "tool /abs\n", "ignore\n", "ignore a b\n",
	"exclude $ v2.0.0\n", "exclude $\n", "exclude $/v2 v1.0.0\n", "exclude $ v1.0.0 v1.1.0\n",
	"frobnicate x\n", "frobnicate (\n\tx\n)\n", "toolchain x\n", "retract v1.0.0 because\n", "require $/x\n",
	"require $/v1 v1.0.0\n", "require $/v1 bad\n", "require gopkg.in/x.v2 v2.0.0-gopkgin-v3.0.0\n",
	"replace $/r => $/v1 v1.0.0\n", "replace $/r => $/v2 v1.0.0\n", "replace $/r => ../d v2.0.0\n",
}

// laxLines are lines that the go command refuses in the go.mod file of
// a main module and passes over in that of any other module. A file
// with such lines still parses as the file of a dependency.
var laxLines = []string{
	"frob 1\n", "frob (\n\trequire example.com/nosuch v1.0.0\n)\n", "replace example.com/y\n",
	"replace $ v1 => ../y\n", "exclude $ v1\n", "exclude $/v2 v1.0.0\n", "toolchain x\n", "godebug nokey\n",
	"tool a b\n", "retract v1.0.0 because\n", "retract [v1.0.0\n", "retract v2.0.0\n", "use ./x\n",
}

// laxGoLines are go lines that only the reading of the go.mod file of a
// dependency takes: for a Go before and after modules are pruned, and
// for one newer than the toolchain.
var laxGoLines = []string{"go 1.21.0-x\n", "go v1.20x\n", "go 1.16-beta\n", "go 1.17rc1x\n", "go 1.99.0-x\n"}

// withLaxLine adds to the go.mod file text of a module that is no main
// module a line of laxLines, or one time in three gives it a go line
// of laxGoLines.
func withLaxLine(random *rand.Rand, text string) string {
	if random.Intn(3) == 0 {
		return withGoLine(text, pick(random, laxGoLines))
	}
	return withOtherLine(random, text, laxLines)
}

// toolchainLines are toolchain lines that the go command takes with
// GOTOOLCHAIN=local, or takes out of go.mod, for newer and older Go.
var toolchainLines = []string{"toolchain go1.28.0\n", "toolchain go1.27.4\n", "toolchain go1.27.0\n",
	"toolchain go1.21.0\n", "toolchain go1.20\n", "toolchain default\n", "toolchain go1.99.0-custom\n"}

// newerGoLines are go lines for a Go newer than the toolchain, in the
// form of the go line and in forms that only the reading of the go.mod
// file of a dependency takes. The go command reads a go.mod file with
// errors a second time that way, and where that reading is sound it
// says that the file is for a newer Go and not what the errors are.
var newerGoLines = []string{"go 1.28\n", "go 1.28\n", "go 1.99.0\n", "go 1.27.1\n", "go 1.28.0-x\n", "go v1.28x\n", "go v1.26x\n"}

// withGoLine is the go.mod file text with line as its go line.
func withGoLine(text, line string) string {
	if wholeGoLine.MatchString(text) {
		return wholeGoLine.ReplaceAllLiteralString(text, line)
	}
	return text + line
}

// writtenModule finds the path of the module of a go.mod file.
var writtenModule = regexp.MustCompile(`(?m)^module\s+(\S+)`)

// withOtherLine adds a line of pool to the go.mod file text.
func withOtherLine(random *rand.Rand, text string, pool []string) string {
	module := "example.com/m"
	if found := writtenModule.FindStringSubmatch(text); found != nil {
		module = strings.Trim(found[1], "\"`")
	}
	return text + strings.ReplaceAll(pick(random, pool), "$", module)
}

// excludeLineFor is a line that excludes a version of a module of the
// cache, most often the one the cache has, or of a module that is
// nowhere. It parses, so the go.mod file of a required module may have
// one, where it counts for nothing.
func excludeLineFor(random *rand.Rand, modules []*cached) string {
	module, version := "example.com/nosuch", pick(random, versions)
	if len(modules) > 0 && random.Intn(8) > 0 {
		c := modules[random.Intn(len(modules))]
		module = c.path()
		if random.Intn(4) > 0 || majorSuffix.MatchString(module) {
			version = unescape(c.version)
		}
	}
	return "exclude " + module + " " + version + "\n"
}

// editGoMod changes what a go.mod file requires or excludes, the Go it
// is written for, its godebug lines, or its retract, tool and ignore
// lines.
func editGoMod(random *rand.Rand, text string, modules []*cached, goLines []string) string {
	switch random.Intn(8) {
	case 0:
		return editRequirement(random, text)
	case 1:
		return withGoLine(text, pick(random, goLines))
	case 2:
		return text + pick(random, godebugLines)
	case 3:
		return withOtherLine(random, text, otherLines)
	case 4, 5:
		return text + excludeLineFor(random, modules)
	}
	return text + requireLineFor(random, modules)
}

// editSums changes the go.sum file: a line less, a line with another
// hash, or a line that is no line of go.sum.
func editSums(random *rand.Rand, text string) string {
	all := strings.SplitAfter(text, "\n")
	at := random.Intn(len(all))
	line := all[at]
	other := line
	if fields := strings.Fields(line); len(fields) == 3 {
		other = fields[0] + " " + fields[1] + " " + wrongHash + "\n"
	}
	switch random.Intn(5) {
	case 0:
		all[at] = ""
	case 1:
		all[at] = other
	case 2:
		all[at] = other + line
	case 3:
		all[at] = line + other
	default:
		all[at] = pick(random, sumJunk) + line
	}
	return strings.Join(all, "")
}

// settle makes the module cache and go.sum agree with the files of the
// module c, as they do after a download: the go.mod file beside the
// download and the hashes.
func settle(in *input, c *cached) {
	download := "mc/cache/download/" + c.escaped + "/@v/" + c.version
	keys, hashes := c.sums()
	edit(in, download+".mod", func(string) string { return c.goMod() })
	edit(in, download+".ziphash", func(string) string { return hashes[0] + "\n" })
	edit(in, "m/go.sum", func(text string) string {
		all := strings.SplitAfter(text, "\n")
		for i, line := range all {
			for k, key := range keys {
				if strings.HasPrefix(line, key+" ") {
					all[i] = key + " " + hashes[k] + "\n"
				}
			}
		}
		return strings.Join(all, "")
	})
}

// editDependency changes the go.mod file of a module of the cache.
// Most often the cache and go.sum follow, so that the go command takes
// the new file. Otherwise it meets a file that it did not download.
// One edit in four is a line that only such a file may have.
func editDependency(random *rand.Rand, in *input, modules []*cached) {
	c := modules[random.Intn(len(modules))]
	dir := "mc/" + c.escaped + "@" + c.version
	text := c.goMod()
	if random.Intn(4) == 0 {
		text = withLaxLine(random, text)
	} else {
		text = editGoMod(random, text, modules, depGo)
	}
	if !edit(in, dir+"/go.mod", func(string) string { return text }) {
		in.files = append(in.files, file{dir + "/go.mod", text})
	}
	if random.Intn(4) > 0 {
		for _, changed := range cachedModules(in.files) {
			if changed.escaped == c.escaped && changed.version == c.version {
				settle(in, changed)
			}
		}
	}
}

// copyVersion puts another version of a module of the cache beside it,
// with what a download leaves and its lines of go.sum.
func copyVersion(random *rand.Rand, in *input, modules []*cached) {
	c := modules[random.Intn(len(modules))]
	version := pick(random, versions)
	old, dir := "mc/"+c.escaped+"@"+c.version+"/", "mc/"+c.escaped+"@"+version+"/"
	if version == c.version {
		return
	}
	for _, f := range in.files {
		if rest, isIn := strings.CutPrefix(f.path, old); isIn {
			in.files = append(in.files, file{dir + rest, f.content})
		}
	}
	*in = dedup(*in)
	for _, added := range cachedModules(in.files) {
		if added.escaped != c.escaped || added.version != version {
			continue
		}
		download := "mc/cache/download/" + added.escaped + "/@v/" + version
		keys, hashes := added.sums()
		in.files = append(in.files,
			file{download + ".mod", added.goMod()},
			file{download + ".info", `{"Version":"` + version + `","Time":"2021-02-03T04:05:06Z"}` + "\n"},
			file{download + ".ziphash", hashes[0] + "\n"})
		edit(in, "m/go.sum", func(text string) string {
			return text + keys[0] + " " + hashes[0] + "\n" + keys[1] + " " + hashes[1] + "\n"
		})
	}
}

// sumFiles returns the files with hashes that an edit may change: the
// go.sum file of m, and in a workspace also go.work.sum and the go.sum
// file of every other module. One time in six a workspace gets a
// go.work.sum file with the lines of m's go.sum, which then keeps them
// or loses them.
func sumFiles(random *rand.Rand, in *input) []string {
	found := []string{"m/go.sum"}
	if !isWorkspace(*in) {
		return found
	}
	hasWorkSum := false
	for _, f := range in.files {
		isSum := path.Base(f.path) == "go.sum" || f.path == "go.work.sum"
		if isSum && f.path != "m/go.sum" && !strings.HasPrefix(f.path, "mc/") {
			found = append(found, f.path)
		}
		hasWorkSum = hasWorkSum || f.path == "go.work.sum"
	}
	if !hasWorkSum && random.Intn(6) == 0 {
		lines := ""
		edit(in, "m/go.sum", func(text string) string {
			lines = text
			return pick(random, []string{text, ""})
		})
		in.files = append(in.files, file{"go.work.sum", lines})
		found = append(found, "go.work.sum")
	}
	return found
}

// editModules changes what an input says about the modules that the
// main module requires: its go.mod file, go.sum, and the module cache.
// In a workspace the go.mod file is that of any module, and the file
// with hashes any of the workspace.
func editModules(random *rand.Rand, in *input, n names) {
	modules := cachedModules(in.files)
	goMod := "m/go.mod"
	if roots, _ := moduleRoots(*in); isWorkspace(*in) && len(roots) > 0 {
		goMod = path.Join(pick(random, roots), "go.mod")
	}
	if random.Intn(5) == 0 || len(n.local) > 0 && random.Intn(3) == 0 {
		editReplace(random, in, goMod, n)
		return
	}
	if random.Intn(12) == 0 {
		// What only the go.mod file of a main module can say: a line
		// that the go command refuses, or a tool of the module cache.
		edit(in, goMod, func(text string) string {
			if len(n.deps) > 0 && random.Intn(2) == 0 {
				return text + "tool " + pick(random, n.deps) + "\n"
			}
			if random.Intn(3) == 0 {
				text += pick(random, toolchainLines)
			} else {
				text = withOtherLine(random, text, wrongLines)
			}
			if random.Intn(3) == 0 {
				text = withGoLine(text, pick(random, newerGoLines))
			}
			return text
		})
		return
	}
	choice := random.Intn(8)
	switch {
	case choice < 3 || len(modules) == 0 && choice < 6:
		edit(in, goMod, func(text string) string { return editGoMod(random, text, modules, goLines) })
	case choice == 3 || len(modules) == 0:
		edit(in, pick(random, sumFiles(random, in)), func(text string) string { return editSums(random, text) })
	case choice == 4:
		editDependency(random, in, modules)
	case choice == 5:
		copyVersion(random, in, modules)
	default:
		name := path.Join("mc", pick(random, n.dirs), pick(random, dirNames), pick(random, fileNames))
		in.files = append(in.files, file{name, content(random, path.Base(name), n)})
	}
}
