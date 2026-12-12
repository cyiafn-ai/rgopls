package main

import (
	"bytes"
	"encoding/json"
	"fmt"
	"go/build"
	"go/parser"
	"go/token"
	"os"
	"path"
	"path/filepath"
	"regexp"
	"slices"
	"strconv"
	"strings"
	"unicode"
	"unicode/utf8"
)

// inGopath is why rgopls does not answer without modules for a
// directory in GOROOT or GOPATH whose package keeps the name of the
// directory: one that an import names by its directory, a src
// directory itself, a directory below testdata in GOROOT, and one that
// a directory of the same import path in GOROOT or in an earlier entry
// of GOPATH comes before.
const inGopath = "a directory in GOPATH or GOROOT that keeps the name of a directory"

// hasModule reports whether a go.mod file is in dir or above it.
func hasModule(dir string) bool {
	for {
		if info, err := os.Stat(filepath.Join(dir, "go.mod")); err == nil && !info.IsDir() {
			return true
		}
		if filepath.Dir(dir) == dir {
			return false
		}
		dir = filepath.Dir(dir)
	}
}

// withoutModules reports whether the go command that runs in dir works
// without modules: GO111MODULE is off, or auto with no go.mod file in
// dir or above it.
func withoutModules(mode, dir string) bool {
	return mode == "off" || mode == "auto" && !hasModule(dir)
}

// cleanPattern is the go command's search.CleanPatterns for one pattern
// without a version.
func cleanPattern(p string) string {
	switch {
	case filepath.IsAbs(p):
		return filepath.Clean(p)
	case strings.HasPrefix(p, "./"):
		if p = "./" + path.Clean(p); p == "./." {
			return "."
		}
		return p
	}
	return path.Clean(p)
}

// under reports whether the directory dir is root or below it.
func under(dir, root string) bool {
	return dir == root || strings.HasPrefix(dir, root+"/")
}

// gopaths are the entries of GOPATH of the worker whose files are
// under root. Most inputs have no file in either.
func gopaths(root string) []string {
	return []string{filepath.Join(root, "gopath"), filepath.Join(root, "gopath2")}
}

// sources are GOROOT/src and the src directories of GOPATH of the
// worker whose files are under root.
func sources(root, goroot string) []string {
	all := []string{filepath.Join(goroot, "src")}
	for _, entry := range gopaths(root) {
		all = append(all, filepath.Join(entry, "src"))
	}
	return all
}

// listsGopath reports whether the go command, which printed stdout
// without modules, listed a package that is named by a directory in
// GOROOT or GOPATH. rgopls leaves such a directory to it.
func listsGopath(stdout []byte, root, goroot string) bool {
	decoder := json.NewDecoder(bytes.NewReader(stdout))
	for decoder.More() {
		var p listed
		check(decoder.Decode(&p))
		for _, source := range sources(root, goroot) {
			// A package that is named by its directory has the
			// directory for its import path, after an underscore.
			named, _, _ := strings.Cut(p.ImportPath, " ")
			if under(strings.TrimSuffix(named, ".test"), "_"+source) || under(strings.TrimSuffix(named, "_test"), "_"+source) {
				return true
			}
		}
	}
	return false
}

// layoutStop is what the go command prints when it stops over the
// imports of a package that is named by a directory in GOROOT or
// GOPATH.
const layoutStop = "unexpected directory layout:"

// vendorTwice is why rgopls leaves an input without modules to the go
// command where an import path starts with vendor and both GOROOT and
// GOPATH have a directory for it. The go command takes the one of
// GOPATH for an importer outside GOROOT, and keeps one answer for all
// importers, the one for the importer it reads first.
const vendorTwice = "a path under vendor that GOROOT and GOPATH both have"

// isDir reports whether a directory is at path.
func isDir(path string) bool {
	info, err := os.Stat(path)
	return err == nil && info.IsDir()
}

// listsVendorTwice reports whether the go command, which printed
// stdout without modules, listed a package whose path starts with
// vendor and that both GOROOT and GOPATH have a directory for.
func listsVendorTwice(stdout []byte, root, goroot string) bool {
	decoder := json.NewDecoder(bytes.NewReader(stdout))
	for decoder.More() {
		var p listed
		check(decoder.Decode(&p))
		named, _, _ := strings.Cut(p.ImportPath, " ")
		if !strings.HasPrefix(named, "vendor/") || !isDir(filepath.Join(goroot, "src", named)) {
			continue
		}
		for _, entry := range gopaths(root) {
			if isDir(filepath.Join(entry, "src", named)) {
				return true
			}
		}
	}
	return false
}

// splitComment is why rgopls leaves an input to the go command where a
// directory has an import comment that one of the paths it is imported
// by meets and another does not.
const splitComment = "an import comment that one of two paths to its package meets"

// splitsComment reports whether the go command, which printed stdout
// for in without modules, loaded a directory that is read without an
// error by two paths, of which its import comment refuses one alone.
// The go command keeps one answer for a directory, the one for the path
// that reads it first, and it reads ahead of its listing in goroutines,
// so its answer is one of two. rgopls leaves such an input to it.
func splitsComment(in input, stdout []byte, root string) bool {
	// written has the paths that each package is loaded by, and dirs
	// the directory of each package and the package of each directory.
	written := map[string]map[string]bool{}
	dirs, packages := map[string]string{}, map[string]string{}
	// roots has the directories of the packages of the command line
	// that are named by their directories.
	var roots []string
	add := func(path, by string) {
		path, _, _ = strings.Cut(path, " ")
		if written[path] == nil {
			written[path] = map[string]bool{}
		}
		written[path][by] = true
	}
	decoder := json.NewDecoder(bytes.NewReader(stdout))
	for decoder.More() {
		var p listed
		check(decoder.Decode(&p))
		if p.ForTest == "" && !strings.HasSuffix(p.ImportPath, ".test") {
			dirs[p.ImportPath] = p.Dir
			if strings.HasPrefix(p.ImportPath, "_/") {
				// A package that is named by its directory.
				packages[p.Dir] = p.ImportPath
				if !p.DepOnly {
					roots = append(roots, p.Dir)
				}
			} else if !p.DepOnly {
				// Any other package of the command line is asked
				// for by its import path, whatever the pattern.
				add(p.ImportPath, p.ImportPath)
			}
		}
		// The import map has the paths that are not the names of the
		// packages they import.
		mapped := map[string][]string{}
		for by, path := range p.ImportMap {
			mapped[path] = append(mapped[path], by)
		}
		if strings.HasSuffix(p.ImportPath, ".test") {
			// A test program imports the packages it tests by their
			// names, and the go command reads no directory for that.
			continue
		}
		for _, path := range p.Imports {
			if len(mapped[path]) == 0 {
				add(path, path)
			}
			for _, by := range mapped[path] {
				add(path, by)
			}
		}
		// A file may also write the name of a package that another
		// of its imports is mapped to, which the lists do not show.
		for by := range writes(p) {
			if _, isMapped := p.ImportMap[by]; !isMapped && slices.Contains(p.Imports, by) {
				add(by, by)
			}
		}
	}
	patterns := in.patterns
	if len(patterns) == 0 {
		patterns = []string{"."}
	}
	for _, pattern := range patterns {
		pattern = strings.ReplaceAll(pattern, filepath.Join(*work, "k0"), root)
		by := cleanPattern(pattern)
		isLocal := by == "." || by == ".." || strings.HasPrefix(by, "./") || strings.HasPrefix(by, "../")
		switch {
		case isLocal && strings.Contains(by, "..."):
			// The walk over directories names each one by the
			// pattern's own beginning.
			for _, dir := range roots {
				if name, isWalked := walkedAs(pattern, filepath.Join(root, in.cwd), dir); isWalked {
					add(packages[dir], name)
				}
			}
		case isLocal:
			if path, isListed := packages[filepath.Join(root, in.cwd, by)]; isListed {
				add(path, by)
			}
		default:
			add(by, by)
		}
	}
	context := build.Default
	context.GOOS, context.GOARCH, context.CgoEnabled = in.goos, in.goarch, in.cgo
	context.ToolTags = strings.Split(toolTags(in.goos, in.goarch), ",")
	if in.tags != "" {
		context.BuildTags = strings.Split(in.tags, ",")
	}
	for path, by := range written {
		if dirs[path] == "" || len(by) < 2 {
			continue
		}
		read, err := context.ImportDir(dirs[path], build.ImportComment)
		if err != nil || read.ImportComment == "" {
			continue
		}
		refused := map[bool]bool{}
		for by := range by {
			isVendored := strings.Contains(by, "/vendor/") || strings.HasPrefix(by, "vendor/")
			refused[read.ImportComment != by && !isVendored] = true
		}
		if len(refused) == 2 {
			return true
		}
	}
	return false
}

// walkedAs is the name that the go command's walk for the pattern of
// directories pattern, from the working directory cwd, gives the
// directory dir, and whether the walk gives it one: MatchDirs of
// cmd/go/internal/search.
func walkedAs(pattern, cwd, dir string) (string, bool) {
	cleaned := filepath.Clean(pattern)
	prefix := ""
	if cleaned != "." && strings.HasPrefix(pattern, "./") {
		prefix = "./"
		cleaned = prefix + cleaned
	}
	wild := strings.Index(cleaned, "...")
	top, _ := path.Split(cleaned[:wild])
	top = path.Clean(top)
	from := top
	if !filepath.IsAbs(from) {
		from = filepath.Join(cwd, top)
	}
	if !under(dir, from) {
		return "", false
	}
	name := prefix + filepath.Join(top, strings.TrimPrefix(dir, from))
	return name, matchPattern(cleaned)(name)
}

// vendorMark stands for a vendor element of a path that is not its last.
const vendorMark = "\x00"

// replaceVendor is x with vendorMark for each vendor element that is
// not its last.
func replaceVendor(x string) string {
	elements := strings.Split(x, "/")
	for i := range len(elements) - 1 {
		if elements[i] == "vendor" {
			elements[i] = vendorMark
		}
	}
	return strings.Join(elements, "/")
}

// matchPattern is MatchPattern of cmd/internal/pkgpattern: whether a
// name matches pattern, in which ... is any text without a vendor
// element.
func matchPattern(pattern string) func(name string) bool {
	re := replaceVendor(regexp.QuoteMeta(pattern))
	switch {
	case strings.HasSuffix(re, `/`+vendorMark+`/\.\.\.`):
		re = strings.TrimSuffix(re, `/`+vendorMark+`/\.\.\.`) + `(/vendor|/` + vendorMark + `/\.\.\.)`
	case re == vendorMark+`/\.\.\.`:
		re = `(/vendor|/` + vendorMark + `/\.\.\.)`
	case strings.HasSuffix(re, `/\.\.\.`):
		re = strings.TrimSuffix(re, `/\.\.\.`) + `(/\.\.\.)?`
	}
	re = strings.ReplaceAll(re, `\.\.\.`, `[^`+vendorMark+`]*`)
	compiled := regexp.MustCompile(`^` + re + `$`)
	return func(name string) bool {
		return !strings.Contains(name, vendorMark) && compiled.MatchString(replaceVendor(name))
	}
}

// lost is why rgopls leaves an input without modules to the go command
// where a package is nowhere, and two importers of it have other vendor
// directories above them.
const lost = "a package that is nowhere for importers with other vendor directories above"

// vendorTried are the directories that go/build names in its error for
// the package path, which the importer in dir asked for and nothing
// has: where each vendor directory above the importer would have it.
// go/build looks there for an importer below a src directory and not
// below a testdata directory.
func vendorTried(dir, path, root, goroot string) []string {
	for _, source := range sources(root, goroot) {
		if dir == source || !under(dir, source) {
			continue
		}
		if strings.Contains(strings.TrimPrefix(dir, filepath.Dir(source)), "/testdata/") {
			return nil
		}
		var tried []string
		for at := dir; under(at, source); at = filepath.Dir(at) {
			if isDir(filepath.Join(at, "vendor")) {
				tried = append(tried, filepath.Join(at, "vendor", path))
			}
		}
		return tried
	}
	return nil
}

// losesImport reports whether the go command, which printed stdout
// without modules, listed a package that is nowhere and that two
// importers asked for with other vendor directories above them. Its
// error for such a package names the vendor directories above the
// importer that asked first, and the go command reads ahead of its
// listing, so the error is one of several. rgopls leaves every such
// input to it.
func losesImport(in input, stdout []byte, root, goroot string) bool {
	isNowhere := map[string]bool{}
	// tried has, for each path, what each importer of it would be told
	// about vendor directories.
	tried := map[string]map[string]bool{}
	ask := func(path, told string) {
		if tried[path] == nil {
			tried[path] = map[string]bool{}
		}
		tried[path][told] = true
	}
	decoder := json.NewDecoder(bytes.NewReader(stdout))
	for decoder.More() {
		var p listed
		check(decoder.Decode(&p))
		// A directory that is not there has an error of the same
		// start, and is known by its directory.
		if p.Dir == "" && p.Error != nil && strings.HasPrefix(p.Error.Err, "cannot find package ") {
			isNowhere[p.ImportPath] = true
			if !p.DepOnly {
				// The command line asks without a look at vendor
				// directories.
				ask(p.ImportPath, "")
			}
			continue
		}
		// So does a test program, for all that it imports. And a path
		// that the go command made of another is looked for as it is.
		isTestMain := strings.HasSuffix(p.ImportPath, ".test")
		isMade := map[string]bool{}
		for _, path := range p.ImportMap {
			isMade[path] = true
		}
		imports := p.Imports
		if p.Name == "main" && in.goarch == "arm" {
			// What the linker adds to a program is not among its
			// imports. The made-up GOROOT has all of it but the
			// package for arm.
			imports = append(imports[:len(imports):len(imports)], "math")
		}
		// A file that uses cgo imports C and the go command looks for
		// no such package, but for the C that a test file imports.
		asksForC := p.ForTest != "" && (slices.Contains(p.TestImports, "C") || strings.HasSuffix(p.Name, "_test"))
		for _, path := range imports {
			if path == "C" && !asksForC {
				continue
			}
			_, isMapped := p.ImportMap[path]
			isWritten := !isMade[path] || !isMapped && writes(p)[path]
			if isTestMain || isMade[path] {
				ask(path, "")
			}
			if !isTestMain && isWritten {
				// A file may write a path that the go command also
				// made of another.
				ask(path, strings.Join(vendorTried(p.Dir, path, root, goroot), "\n"))
			}
		}
	}
	for path := range isNowhere {
		if len(tried[path]) > 1 {
			return true
		}
	}
	return false
}

// readAhead is why rgopls leaves an input to the go command where an
// error ends the loading of a package before its imports.
const readAhead = "imports that the go command reads ahead or not, behind an error"

// readsAhead reports whether the go command, which printed stdout
// without modules, loaded a package with imports whose loading an error
// ended before them: load in cmd/go/internal/load returns there. The go
// command reads the imports of a package ahead in goroutines, of such a
// package too, or it does not, by a race. A reading may be the first of
// a directory, which decides the error of its import comment, so rgopls
// leaves every such input to the go command. The package may show
// another error that it had before, so the checks are made again here.
func readsAhead(in input, stdout []byte) bool {
	var loaded []listed
	// folds has the packages whose paths are equal without case.
	folds := map[string][]listed{}
	decoder := json.NewDecoder(bytes.NewReader(stdout))
	for decoder.More() {
		var p listed
		check(decoder.Decode(&p))
		if p.ForTest != "" || strings.HasSuffix(p.ImportPath, ".test") || p.ImportPath == "command-line-arguments" {
			// A copy of a package, a program the go command made, or
			// the package of Go files of the command line, which the
			// go command loads without reading ahead.
			continue
		}
		loaded = append(loaded, p)
		fold := toFold(p.ImportPath)
		folds[fold] = append(folds[fold], p)
	}
	for _, p := range loaded {
		// The listing shows the imports that the go command adds for
		// cgo and SWIG among those of the files.
		written := writes(p)
		added := []string{"simd/internal/bridge", "runtime/cgo", "syscall", "sync"}
		isRead := func(path string) bool {
			return path != "C" && path != "unsafe" && (written[path] || !slices.Contains(added, path))
		}
		if !slices.ContainsFunc(p.Imports, isRead) {
			continue
		}
		if collides(p, folds[toFold(p.ImportPath)]) || endsEarly(in, p) {
			return true
		}
	}
	return false
}

// collides reports whether load of the go command may have returned for
// p, one of the packages group whose paths are equal without case, over
// that. Each of them but the one that is loaded first ends so, and shows
// the error unless it had one before.
func collides(p listed, group []listed) bool {
	const collision = "case-insensitive import collision"
	shows := func(q listed) bool { return q.Error != nil && strings.Contains(q.Error.Err, collision) }
	shown := 0
	for _, q := range group {
		if shows(q) {
			shown++
		}
	}
	return shows(p) || p.Error != nil && shown < len(group)-1
}

// writes returns the import paths that the Go files of p write. The
// listing shows them as the go command resolved them, with the imports
// that it adds for cgo and SWIG.
func writes(p listed) map[string]bool {
	written := map[string]bool{}
	for _, name := range slices.Concat(p.GoFiles, p.CgoFiles) {
		file, _ := parser.ParseFile(token.NewFileSet(), filepath.Join(p.Dir, name), nil, parser.ImportsOnly)
		if file == nil {
			continue
		}
		for _, spec := range file.Imports {
			if by, err := strconv.Unquote(spec.Path.Value); err == nil {
				written[by] = true
			}
		}
	}
	return written
}

// endsEarly reports whether load of the go command returns for p, a
// package of the input in, before it follows the imports, for a reason
// that p and the system of the input give.
func endsEarly(in input, p listed) bool {
	// A program that moved long ago, or one that the linker of the go
	// command cannot link alone. The package shows that error unless
	// it had one before.
	moved := strings.HasPrefix(p.ImportPath, "code.google.com/p/go.tools/cmd/")
	unlinked := !in.cgo && (in.goos == "ios" || in.goos == "android" && in.goarch != "arm64")
	if p.Error != nil {
		showsMoved := strings.Contains(p.Error.Err, " command has moved; use ")
		showsUnlinked := strings.Contains(p.Error.Err, "requires external (cgo) linking, but cgo is not enabled")
		if showsMoved && !moved || showsUnlinked && !unlinked {
			check(fmt.Errorf("%s ends early for a reason the recorder does not know: %s", p.ImportPath, p.Error.Err))
		}
	}
	if p.Name == "main" && (moved || unlinked) {
		return true
	}
	if !safeArg(p.ImportPath) || !safeArg(path.Base(p.ImportPath)) || strings.ContainsAny(p.Dir, "\r\n") {
		return true
	}
	// Go's AllFiles, with the embedded files that are no input yet.
	inputs := slices.Concat(p.GoFiles, p.CgoFiles, p.IgnoredGoFiles, p.IgnoredOtherFiles,
		p.CFiles, p.CXXFiles, p.MFiles, p.HFiles, p.FFiles, p.SFiles, p.SwigFiles,
		p.SwigCXXFiles, p.SysoFiles, p.TestGoFiles, p.XTestGoFiles)
	listedInputs := len(inputs)
	for _, file := range p.EmbedFiles {
		if strings.Contains(file, "/") || !slices.Contains(inputs[:listedInputs], file) {
			inputs = append(inputs, file)
		}
	}
	folded := map[string]bool{}
	for _, file := range inputs {
		fold := toFold(file)
		if folded[fold] || !safeArg(file) || strings.HasPrefix(file, "_cgo_") {
			return true
		}
		folded[fold] = true
	}
	return false
}

// safeArg is the go command's load.SafeArg.
func safeArg(name string) bool {
	if name == "" {
		return false
	}
	c := name[0]
	return '0' <= c && c <= '9' || 'A' <= c && c <= 'Z' || 'a' <= c && c <= 'z' || c == '.' || c == '_' || c == '/' || c >= utf8.RuneSelf
}

// toFold is the go command's str.ToFold: s with every letter replaced
// by the least of the letters that are equal to it without case.
func toFold(s string) string {
	fold := func(r rune) rune {
		for {
			next := unicode.SimpleFold(r)
			if next <= r {
				r = next
				break
			}
			r = next
		}
		if 'A' <= r && r <= 'Z' {
			r += 'a' - 'A'
		}
		return r
	}
	return strings.Map(fold, s)
}

// endless is the answer for an input without modules that the go
// command runs out of stack for. It gives a package that is imported by
// a path that is not clean the error of that path, also where the
// package had the error of an import cycle, and its build follows the
// imports of every package but those with the error of a cycle. rgopls
// leaves such an input to it. The go command prints no listing then, so
// the recorder cannot know whether rgopls meets another reason first,
// and the answer for an edited input is any of them. A seed has one.
func endless(isSeed bool) string {
	reasons := []string{"an import cycle that the build of the go command never leaves"}
	if !isSeed {
		reasons = append(reasons, inGopath, splitComment, lost, vendorTwice, readAhead)
	}
	return "needs go: " + strings.Join(reasons, "\nor\nneeds go: ")
}

// stopsOverLayout is the answer for an input without modules that the
// go command stops over for the imports of a package that is named by
// a directory in GOROOT or GOPATH. It prints no listing then, so the
// answer for an edited input is any reason that rgopls may meet first.
// A seed has one.
func stopsOverLayout(isSeed bool) string {
	reasons := []string{inGopath}
	if !isSeed {
		reasons = append(reasons, splitComment, lost, vendorTwice, readAhead)
	}
	return "needs go: " + strings.Join(reasons, "\nor\nneeds go: ")
}
