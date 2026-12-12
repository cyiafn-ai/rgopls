package main

import (
	"math/rand"
	"path"
	"slices"
	"strings"
)

// The pools for the edits of an input with packages in GOPATH.
var (
	gopathDirs = []string{
		"gopath/src/x", "gopath/src/x", "gopath/src/x/a", "gopath/src/x/a", "gopath/src/x/b",
		"gopath/src/x/vendor/q", "gopath/src/x/vendor/r", "gopath/src/x/a/vendor/r",
		"gopath/src/x/a/vendor/q", "gopath/src/vendor/v", "gopath/src/x/internal/i",
		"gopath/src/x/testdata/t", "gopath/src/x/_u", "gopath/src/y", "gopath/src/y/z",
		"gopath/src/y/v2/z", "gopath/src/z", "gopath/src/fmt", "gopath/src", "gopath/src/cmd/c",
		"gopath2/src/x", "gopath2/src/x/a", "gopath2/src/z", "gopath2/src/y",
		"gopath/src/vendor/golang.org/x/net/idna", "gopath/src/x/b/sub",
	}
	gopathImports = []string{
		"x", "x/a", "x/a", "x/b", "q", "q", "r", "v", "y", "y/z", "y/v2/z", "y/v2", "z", "x/vendor/q",
		"vendor/v", "x/internal/i", "x/testdata/t", "nosuch/p", "nosuch/p", "./sub", "x/a/",
		"golang.org/x/net/idna", "vendor/golang.org/x/net/idna", "x/b/sub", "cmd/c", "fmt",
	}
	gopathPatterns = []string{
		".", "./...", "./...", "x/...", "x/...", "...", "x", "x/a", "y", "z", "all", "std", "cmd", "tool",
		"./a", "../y", "./vendor/...", "x/vendor/...", ".../vendor/...", "y/...", "x...", "nosuch/...",
		"./nosuch", "./nosuch/...", "$R/gopath/src/x", "$R/gopath/src/x/...", "$R/gopath2/src/x/a",
		"$R/gopath2/src/...", "x/vendor/q", "./testdata/t", ".../a", "vendor/...", "x/a/...",
	}
	gopathModules = []string{
		"module x\n", "module y/v2\n", "module \"y/v2\"\n", "go 1.12\nmodule y/v2\n", "module y\n",
		"module y/v3\n", "", "module  y/v2 \r\n", " module y/v2\n", "module (\n\ty/v2\n)\n",
	}
)

// isGopath reports whether the input is one without modules that has a
// file in an entry of GOPATH.
func isGopath(in input) bool {
	inEntry := func(f file) bool {
		return strings.HasPrefix(f.path, "gopath/") || strings.HasPrefix(f.path, "gopath2/")
	}
	return in.mode != "on" && slices.ContainsFunc(in.files, inEntry)
}

// editGopath edits what an input has in GOPATH: a file more or less
// there, a go.mod file, the patterns, the working directory.
func editGopath(random *rand.Rand, in *input, n names) {
	dir := pick(random, gopathDirs)
	switch random.Intn(10) {
	case 0, 1, 2:
		name := pick(random, []string{"a.go", "a.go", "b.go", "a_test.go", "x_test.go"})
		in.files = append(in.files, file{path.Join(dir, name), goSource(random, n)})
	case 3:
		in.files = append(in.files, file{path.Join(dir, "go.mod"), pick(random, gopathModules)})
	case 4:
		// A directory without Go files, which hides nothing in a
		// vendor directory and something in an entry of GOPATH.
		in.files = append(in.files, file{path.Join(dir, "README"), "no Go files\n"})
	case 5:
		at := random.Intn(len(in.files))
		if len(in.files) > 1 {
			in.files = slices.Delete(in.files, at, at+1)
		}
	case 6, 7:
		in.patterns = nil
		for range 1 + random.Intn(3) {
			in.patterns = append(in.patterns, strings.ReplaceAll(pick(random, gopathPatterns), "$R", *work+"/k0"))
		}
	case 8:
		in.cwd = pick(random, []string{dir, dir, "m"})
		if !slices.ContainsFunc(in.files, func(f file) bool { return strings.HasPrefix(f.path, in.cwd+"/") }) {
			in.files = append(in.files, file{path.Join(in.cwd, "a.go"), goSource(random, n)})
		}
	default:
		in.mode = pick(random, []string{"off", "auto"})
	}
}
