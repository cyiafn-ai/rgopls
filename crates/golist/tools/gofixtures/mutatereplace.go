package main

import (
	"math/rand"
	"path"
	"path/filepath"
	"regexp"
	"strings"
)

// The pools for the edits of replace lines.
var (
	// replacedPaths are modules that a line may replace. A path that
	// no server can have is not among them: without its line the go
	// command refuses a requirement of it in words that the recorder
	// has no rule for.
	replacedPaths = []string{"example.com/x", "example.com/x", "example.com/y", "example.com/x/sub", "example.com/nosuch"}
	// replacementDirs are where an edit puts a new module that a line
	// can name, beside m or in it.
	replacementDirs = []string{"r", "r", "q", "m/r", "r/in"}
	// replacementGo are the go lines of such a module.
	replacementGo = []string{"", "go 1.16\n", "go 1.20\n", "go 1.21\n", "go 1.27\n", "go 1.27\n"}
)

// singleReplace finds a replace line of a go.mod file that stands
// alone, for a module that a server could have: the verb, the module,
// its version or nothing, and the rest.
var singleReplace = regexp.MustCompile(`^(replace\s+)([^\s()]+\.[^\s()/]*/[^\s()]+)(\s+v[^\s/]+)?(\s+=>.*\n)$`)

// rightSide spells the directory target, a path below the root of the
// input, for a replace line of the go.mod file in dir: relative most
// often, with its whole path now and then.
func rightSide(random *rand.Rand, dir, target string) string {
	if random.Intn(8) == 0 {
		return inK("$K/" + target)
	}
	relative, err := filepath.Rel(dir, target)
	check(err)
	if !strings.HasPrefix(relative, "..") {
		relative = "./" + relative
	}
	return relative
}

// replaceLineFor is a new replace line for the go.mod file in dir, and
// most often a line that requires the module it replaces. The line
// names one of the directories with a go.mod file, roots, or a version
// of a module of the cache, modules, or now and then a directory that
// is not there or a version that the cache does not have.
func replaceLineFor(random *rand.Rand, dir string, roots []string, modules []*cached, n names) string {
	old := pick(random, replacedPaths)
	if len(n.deps) > 0 && random.Intn(3) == 0 {
		// The module of a package of the module cache: its path up to
		// the directory of the package is a guess that is often right.
		old = pick(random, n.deps)
	}
	if majorSuffix.MatchString(old) {
		old = "example.com/x"
	}
	version := ""
	if random.Intn(3) == 0 {
		version = " " + pick(random, versions)
	}
	target := "../nowhere"
	switch at := random.Intn(12); {
	case at == 0:
		target = "example.com/y v1.0.0"
	case at == 1 && len(modules) > 0, at > 7 && len(modules) > 0:
		c := modules[random.Intn(len(modules))]
		target = c.path() + " " + unescape(c.version)
	case at > 1 && len(roots) > 0:
		target = rightSide(random, dir, pick(random, roots))
	}
	line := "replace " + old + version + " => " + target + "\n"
	if random.Intn(3) > 0 {
		required := strings.TrimSpace(version)
		if required == "" || random.Intn(4) == 0 {
			required = pick(random, versions)
		}
		line = "require " + old + " " + required + pick(random, []string{"", "", " // indirect"}) + "\n" + line
	}
	return line
}

// editReplace changes the replace lines of the go.mod file goMod: a
// line less, a line for another version or for all, a new line, or a
// new module in a directory of its own with a line that names it. The
// go.mod file of one such module in four has a line that only the
// file of a module that is no main module may have.
func editReplace(random *rand.Rand, in *input, goMod string, n names) {
	dir := path.Dir(goMod)
	roots, _ := moduleRoots(*in)
	switch random.Intn(8) {
	case 0:
		edit(in, goMod, func(text string) string {
			return editLines(random, text, singleReplace, func([]string) string { return "" })
		})
	case 1:
		edit(in, goMod, func(text string) string {
			return editLines(random, text, singleReplace, func(parts []string) string {
				version := ""
				if parts[3] == "" || random.Intn(2) == 0 {
					version = " " + pick(random, versions)
				}
				if majorSuffix.MatchString(parts[2]) {
					version = parts[3]
				}
				return parts[1] + parts[2] + version + parts[4]
			})
		})
	case 2, 3:
		made := pick(random, replacementDirs)
		module := pick(random, replacedPaths)
		written := "module " + module + "\n\n" + pick(random, replacementGo)
		if random.Intn(4) == 0 {
			written = withLaxLine(random, written)
		}
		in.files = append(in.files,
			file{path.Join(made, "go.mod"), written},
			file{path.Join(made, pick(random, dirNames), pick(random, fileNames)), goSource(random, n)})
		*in = dedup(*in)
		line := "replace " + module + " => " + rightSide(random, dir, made) + "\n"
		if random.Intn(3) > 0 {
			line = "require " + module + " " + pick(random, versions) + "\n" + line
		}
		edit(in, goMod, func(text string) string { return text + line })
	default:
		modules := cachedModules(in.files)
		edit(in, goMod, func(text string) string { return text + replaceLineFor(random, dir, roots, modules, n) })
	}
}

// replacedBy finds a replace line that names a directory: the module
// and the directory.
var replacedBy = regexp.MustCompile(`(?m)^(?:replace)?\s*([^\s()]+)(?:\s+v\S+)?\s+=>\s+([./]\S*)\s*$`)

// addReplaced notes in found the packages of the directories that the
// replace lines of the input put in the place of modules: the import
// path of each directory with a file, and the directory below the root
// of the input.
func addReplaced(in input, found *names) {
	seen := map[string]bool{}
	for _, f := range in.files {
		root := path.Dir(f.path)
		if path.Base(f.path) != "go.mod" || strings.HasPrefix(root+"/", "mc/") {
			continue
		}
		for _, line := range replacedBy.FindAllStringSubmatch(f.content, -1) {
			module, target := line[1], line[2]
			if rest, isWhole := strings.CutPrefix(target, *work+"/k0/"); isWhole {
				target = rest
			} else {
				target = path.Join(root, target)
			}
			for _, held := range in.files {
				dir := path.Dir(held.path)
				below, isBelow := strings.CutPrefix(dir+"/", target+"/")
				if !isBelow || seen[module+" "+dir] {
					continue
				}
				seen[module+" "+dir] = true
				found.local = append(found.local, path.Join(module, below))
				found.localDirs = append(found.localDirs, dir)
			}
		}
	}
}
