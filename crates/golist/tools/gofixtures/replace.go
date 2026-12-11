package main

import (
	"fmt"
	"os"
	"os/exec"
	"path/filepath"
	"regexp"
	"runtime"
	"slices"
	"strings"
)

// A replaceLine is a replace line of a go.mod file: what it replaces,
// at one version or at all, and what it puts there, a directory where
// that has no version. It is read from a file that the go command
// took or that rgopls left to it for another reason, so the reading
// need not know what is wrong with a line.
type replaceLine struct {
	old, oldVersion, new, newVersion string
}

// replaceLines reads the replace lines of the go.mod file in root.
func replaceLines(root string) []replaceLine {
	return replaceLinesOf(filepath.Join(root, "go.mod"))
}

// replaceLinesOf reads the replace lines of the go.mod or go.work file
// name.
func replaceLinesOf(name string) []replaceLine {
	data, err := os.ReadFile(name)
	if err != nil {
		return nil
	}
	var lines []replaceLine
	for _, written := range arguments(string(data), "replace") {
		written, _, _ = strings.Cut(written, "//")
		left, right, isLine := strings.Cut(written, "=>")
		from, to := strings.Fields(left), strings.Fields(right)
		if !isLine || len(from) == 0 || len(to) == 0 {
			continue
		}
		word := func(words []string, i int) string {
			if i >= len(words) {
				return ""
			}
			return strings.Trim(words[i], "\"`")
		}
		lines = append(lines, replaceLine{word(from, 0), word(from, 1), word(to, 0), word(to, 1)})
	}
	return lines
}

// isAsked reports whether rgopls leaves the line to the go command
// for a version on either side that the version fixer would ask a
// server about, which it takes for one that is not written in full,
// or for a module that stands for Go on its right side.
func (l replaceLine) isAsked() bool {
	if l.oldVersion != "" && !fullVersion.MatchString(l.oldVersion) {
		return true
	}
	if l.newVersion == "" {
		return false
	}
	if strings.HasPrefix(l.new, "gopkg.in/") && strings.Contains(l.newVersion, "-gopkgin-") {
		return true
	}
	return !fullVersion.MatchString(l.newVersion) || l.new == "go" || l.new == "toolchain"
}

// fullVersion matches a version written in full, as far as the edits
// of the recorder write versions: a seed with any other version says
// declined=.
var fullVersion = regexp.MustCompile(`^v(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(-[0-9A-Za-z.-]+)?(\+incompatible)?$`)

// dir is the directory of a line of the go.mod file in root that names
// one.
func (l replaceLine) dir(root string) string {
	if filepath.IsAbs(l.new) {
		return l.new
	}
	return filepath.Join(root, l.new)
}

// replaceDeclines returns why rgopls leaves a module in root to the go
// command over its replace lines although the command may answer: a
// line that puts a version of a module in the place of another, a
// directory written as an absolute path that is not clean, which the
// go command has two names for, what is no directory, and a directory
// that has no go.mod file or one that the go command does not take
// for the file of a replacement. The go command reads the go.mod file
// of a replacement for a module of the graph alone, so the last
// counts only with hasGraph, which says that a main module requires
// a module, and rgopls names the first such directory.
func replaceDeclines(root string, hasGraph bool) []string {
	return linesDeclines(replaceLines(root), root, hasGraph, "the directive replace in go.mod")
}

// linesDeclines is replaceDeclines for the lines of a go.mod or go.work
// file in root, where asked is the reason for a line that rgopls does
// not read.
func linesDeclines(lines []replaceLine, root string, hasGraph bool, asked string) []string {
	var reasons []string
	seen := map[[2]string]bool{}
	// rgopls reads every line before it looks at a directory.
	for _, line := range lines {
		if line.isAsked() || line.newVersion == "" && filepath.IsAbs(line.new) && filepath.Clean(line.new) != line.new {
			return []string{asked}
		}
	}
	for _, line := range lines {
		// rgopls takes the first of two lines for one module, which stop
		// the go command when they differ.
		key := [2]string{line.old, line.oldVersion}
		// A module version needs no directory when the line is read.
		if line.newVersion != "" || seen[key] {
			continue
		}
		seen[key] = true
		dir := line.dir(root)
		if info, err := os.Stat(dir); err != nil || !info.IsDir() {
			return append(reasons, "the replacement directory "+dir)
		}
		name := filepath.Join(dir, "go.mod")
		if info, err := os.Stat(name); err != nil || !info.Mode().IsRegular() || !parses(name) {
			if hasGraph {
				reasons = append(reasons, "the replacement directory "+dir)
			}
			hasGraph = false
		}
	}
	return reasons
}

// requiresModules reports whether the go.mod file of one of the
// modules in roots has a require line.
func requiresModules(roots []string) bool {
	return slices.ContainsFunc(roots, func(root string) bool {
		data, err := os.ReadFile(filepath.Join(root, "go.mod"))
		return err == nil && len(arguments(string(data), "require")) > 0
	})
}

// unplaced returns why rgopls leaves the modules at roots to the go
// command over a requirement: each module they require whose path no
// server could have (placeable), and that no replace line of theirs
// puts a directory in the place of. The go
// command asks for such a module and says what it has not found.
func unplaced(roots []string, work []replaceLine) []string {
	lines := slices.Clone(work)
	for _, root := range roots {
		lines = append(lines, replaceLines(root)...)
	}
	var reasons []string
	for _, root := range roots {
		data, _ := os.ReadFile(filepath.Join(root, "go.mod"))
		for _, written := range arguments(string(data), "require") {
			words := strings.Fields(written)
			if len(words) < 2 {
				continue
			}
			module, version := strings.Trim(words[0], "\"`"), strings.Trim(words[1], "\"`")
			isReplaced := slices.ContainsFunc(lines, func(line replaceLine) bool {
				return line.old == module && (line.oldVersion == "" || line.oldVersion == version)
			})
			why := "the requirement of " + module + " in go.mod"
			if !placeable(module) && !isReplaced && !slices.Contains(reasons, why) {
				reasons = append(reasons, why)
			}
		}
	}
	return reasons
}

// placeable reports whether a server could have a module at path, so
// that the module cache has a place for it: Go's module.CheckPath, in
// the parts that an edit reaches. The first element has a dot, no
// element starts or ends with one, and every character is a letter, a
// digit or one of four marks, so that a directory named a@b of a
// module is no module.
func placeable(path string) bool {
	host, _, _ := strings.Cut(path, "/")
	if !strings.Contains(host, ".") {
		return false
	}
	for _, element := range strings.Split(path, "/") {
		if element == "" || strings.HasPrefix(element, ".") || strings.HasSuffix(element, ".") {
			return false
		}
		for _, r := range element {
			isWord := 'a' <= r && r <= 'z' || 'A' <= r && r <= 'Z' || '0' <= r && r <= '9'
			if !isWord && !strings.ContainsRune("-._~", r) {
				return false
			}
		}
	}
	return true
}

// laxCheck is the go.mod file of a module that requires a module in
// the directory dep beside it, which is how the go command is made to
// read one go.mod file as that of a module that is no main module.
const laxCheck = "module example.com/laxcheck\n\ngo 1.27\n\n" +
	"require example.com/laxcheck/dep v0.0.0\n\nreplace example.com/laxcheck/dep => ./dep\n"

// parses reports whether the go command takes the go.mod file name as
// that of a module that is no main module. It reads such a file with a
// parser that passes over what only a main module may say, and so does
// rgopls. A file that go mod edit takes is fine for both parsers. For
// any other, a module of its own requires a copy of the file, and the
// go command says whether it parses when it lists that module.
func parses(name string) bool {
	run := func(dir string, args ...string) string {
		command := exec.Command(filepath.Join(runtime.GOROOT(), "bin", "go"), args...)
		command.Env = append(os.Environ(), "GOFLAGS=", "GOWORK=off", "GOTOOLCHAIN=local", "GOPROXY=off")
		command.Dir = dir
		out, err := command.CombinedOutput()
		if err == nil {
			return ""
		}
		return "failed: " + string(out)
	}
	if run("/", "mod", "edit", "-json", name) == "" {
		return true
	}
	data, err := os.ReadFile(name)
	check(err)
	dir, err := os.MkdirTemp("", "laxcheck")
	check(err)
	defer os.RemoveAll(dir)
	check(os.Mkdir(filepath.Join(dir, "dep"), 0o777))
	check(os.WriteFile(filepath.Join(dir, "dep", "go.mod"), data, 0o666))
	check(os.WriteFile(filepath.Join(dir, "go.mod"), []byte(laxCheck), 0o666))
	return !strings.Contains(run(dir, "list", "-m", "all"), ": parsing dep/go.mod: ")
}

// replaceClash reports whether the go command would complain of the
// replace lines of the modules in roots, the modules of a workspace in
// its order, if it looked a module up: a module has a line for a
// version, and a module before it has a line for that version or for
// all that is spelled another way. The go command asks each module for
// a line of the version, then for one of all versions, and takes the
// last. It looks up the modules it loads, so it answers some listings
// of such a workspace. rgopls leaves them all to it.
func replaceClash(roots []string, work []replaceLine) bool {
	var members [][]replaceLine
	for _, root := range roots {
		var lines []replaceLine
		for _, line := range replaceLines(root) {
			isFirst := !slices.ContainsFunc(lines, func(l replaceLine) bool {
				return l.old == line.old && l.oldVersion == line.oldVersion
			})
			if isFirst {
				lines = append(lines, line)
			}
		}
		members = append(members, lines)
	}
	find := func(lines []replaceLine, old, version string) (replaceLine, bool) {
		i := slices.IndexFunc(lines, func(l replaceLine) bool { return l.old == old && l.oldVersion == version })
		if i < 0 {
			return replaceLine{}, false
		}
		return lines[i], true
	}
	for _, lines := range members {
		for _, key := range lines {
			// The go command takes a line of go.work first and then
			// asks no module.
			byWork := slices.ContainsFunc(work, func(l replaceLine) bool {
				return l.old == key.old && (l.oldVersion == "" || l.oldVersion == key.oldVersion)
			})
			if key.oldVersion == "" || byWork {
				continue
			}
			found, has := "", false
			for _, member := range members {
				line, isExact := find(member, key.old, key.oldVersion)
				if !isExact {
					var isThere bool
					if line, isThere = find(member, key.old, ""); !isThere {
						continue
					}
				}
				if isExact && has && found != line.new+" "+line.newVersion {
					return true
				}
				found, has = line.new+" "+line.newVersion, true
			}
		}
	}
	return false
}

// replaceShares reports whether the replace lines of the modules in
// roots put one directory in the place of two modules. The go command
// stops over that when it has loaded the packages and both modules are
// among those it chose, so it answers some listings of such modules.
// rgopls leaves them all to it.
func replaceShares(roots []string, work []replaceLine, workDir string) bool {
	first := map[string]string{}
	for _, line := range work {
		if line.newVersion != "" {
			continue
		}
		dir := line.dir(workDir)
		if old, isKnown := first[dir]; isKnown && old != line.old {
			return true
		}
		first[dir] = line.old
	}
	for _, root := range roots {
		for _, line := range replaceLines(root) {
			if line.newVersion != "" {
				continue
			}
			dir := line.dir(root)
			if old, isKnown := first[dir]; isKnown && old != line.old {
				return true
			}
			first[dir] = line.old
		}
	}
	return false
}

// moduleRoot is the nearest directory at dir or above it with a go.mod
// file.
func moduleRoot(dir string) string {
	for {
		if info, err := os.Stat(filepath.Join(dir, "go.mod")); err == nil && !info.IsDir() {
			return dir
		}
		if filepath.Dir(dir) == dir {
			return ""
		}
		dir = filepath.Dir(dir)
	}
}

// replaced is the answer for an input with one main module, for which
// the recorder has answer so far and the go command ran in dir. Where
// rgopls leaves the module to the go command over its replace lines,
// it does so when it reads go.mod, whatever the go command then
// answers. The go command may stop over something else in the file
// first, so an edited input has every reason, and a seed has one.
func replaced(answer, dir string, isSeed bool) string {
	root := moduleRoot(dir)
	// rgopls reads the replace lines of a go.mod file that parses.
	if root == "" || answer == dropped || strings.HasPrefix(answer, "needs go: go.mod does not parse: ") {
		return answer
	}
	reasons := replaceDeclines(root, requiresModules([]string{root}))
	if replaceShares([]string{root}, nil, "") {
		reasons = append(reasons, stops)
	}
	reasons = append(reasons, unplaced([]string{root}, nil)...)
	if len(reasons) == 0 {
		return answer
	}
	var all []string
	for _, one := range strings.Split(answer, "\nor\n") {
		if strings.HasPrefix(one, "needs go: ") {
			all = append(all, one)
		}
	}
	for _, why := range reasons {
		if !slices.Contains(all, "needs go: "+why) {
			all = append(all, "needs go: "+why)
		}
	}
	if len(all) > 1 && isSeed {
		check(fmt.Errorf("a seed with replace lines and two reasons: %s", strings.Join(all, ", ")))
	}
	return strings.Join(all, "\nor\n")
}
