package main

import (
	"bytes"
	"encoding/json"
	"go/build"
	"os"
	"path"
	"path/filepath"
	"strings"
)

// inGopath is why rgopls does not answer without modules for a package
// that GOPATH has, or for one of GOROOT or GOPATH that is named by its
// directory.
const inGopath = "a package of GOPATH, or a directory in GOPATH or GOROOT"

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

// sources are GOROOT/src and GOPATH/src of the worker whose files are
// under root.
func sources(root, goroot string) []string {
	return []string{filepath.Join(goroot, "src"), filepath.Join(root, "gopath", "src")}
}

// leftByPattern is why rgopls leaves an input without modules to the go
// command for one of its patterns, or nothing: a pattern that is no
// single package or directory, and a directory in GOROOT or GOPATH,
// which the go command names by the import path it has there.
func leftByPattern(in input, root, goroot string) string {
	patterns := in.patterns
	if len(patterns) == 0 {
		patterns = []string{"."}
	}
	for _, written := range patterns {
		p := cleanPattern(strings.ReplaceAll(written, filepath.Join(*work, "k0"), root))
		switch p {
		case "all", "std", "cmd", "tool", "work":
			return "the pattern " + p
		}
		if strings.Contains(p, "...") {
			return "the pattern " + p
		}
		isLocal := p == "." || p == ".." || strings.HasPrefix(p, "./") || strings.HasPrefix(p, "../")
		if !isLocal && !filepath.IsAbs(p) {
			continue
		}
		dir := p
		if !filepath.IsAbs(dir) {
			dir = filepath.Join(root, in.cwd, dir)
		}
		for _, source := range sources(root, goroot) {
			if under(dir, source) {
				return inGopath
			}
		}
	}
	return ""
}

// listsGopath reports whether the go command, which printed stdout
// without modules, listed a package of GOPATH, or one that an import
// names by a directory in GOROOT or GOPATH. rgopls leaves both to it.
func listsGopath(stdout []byte, root, goroot string) bool {
	decoder := json.NewDecoder(bytes.NewReader(stdout))
	for decoder.More() {
		var p listed
		check(decoder.Decode(&p))
		for i, source := range sources(root, goroot) {
			if i > 0 && under(p.Dir, source) {
				return true
			}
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
			dirs[p.ImportPath], packages[p.Dir] = p.Dir, p.ImportPath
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
	}
	patterns := in.patterns
	if len(patterns) == 0 {
		patterns = []string{"."}
	}
	for _, pattern := range patterns {
		by := cleanPattern(strings.ReplaceAll(pattern, filepath.Join(*work, "k0"), root))
		if by == "." || by == ".." || strings.HasPrefix(by, "./") || strings.HasPrefix(by, "../") {
			if path, isListed := packages[filepath.Join(root, in.cwd, by)]; isListed {
				add(path, by)
			}
			continue
		}
		add(by, by)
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

// lost is why rgopls leaves an input without modules to the go command
// where a package of GOROOT imports a package that is nowhere.
const lost = "a package of GOROOT that imports what is nowhere"

// losesImport reports whether the go command, which printed stdout
// without modules, listed a package of GOROOT with an import that
// neither GOROOT nor GOPATH has. Its error for such an import names the
// vendor directories above the package that asked first, and the go
// command reads ahead of its listing, so the error is one of several
// where two packages ask. rgopls leaves every such input to it.
func losesImport(in input, stdout []byte, goroot string) bool {
	isNowhere := map[string]bool{}
	var imports []string
	source := filepath.Join(goroot, "src")
	decoder := json.NewDecoder(bytes.NewReader(stdout))
	for decoder.More() {
		var p listed
		check(decoder.Decode(&p))
		// A directory that is not there has an error of the same
		// start, and is known by its directory.
		if p.Dir == "" && p.Error != nil && strings.HasPrefix(p.Error.Err, "cannot find package ") {
			isNowhere[p.ImportPath] = true
		}
		if !under(p.Dir, source) {
			continue
		}
		imports = append(imports, p.Imports...)
		isProgram := p.Name == "main" && p.ForTest == "" && !strings.HasSuffix(p.ImportPath, ".test")
		if isProgram && in.goarch == "arm" {
			// What the linker adds to a program is not among its
			// imports. The made-up GOROOT has all of it but the
			// package for arm.
			imports = append(imports, "math")
		}
	}
	for _, path := range imports {
		if isNowhere[path] {
			return true
		}
	}
	return false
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
		reasons = append(reasons, inGopath, splitComment, lost)
	}
	return "needs go: " + strings.Join(reasons, "\nor\nneeds go: ")
}
