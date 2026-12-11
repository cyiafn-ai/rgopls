package main

import (
	"math/rand"
	"path"
	"strings"
)

// The pools of the edits of a workspace. A `$K` is the directory that
// holds go.work.
var (
	workGoLines = []string{
		"", "go 1.13\n", "go 1.18\n", "go 1.20\n", "go 1.21\n", "go 1.27\n", "go 1.27\n", "go 1.27\n", "go 1.27\n",
		"go 1.27\n", "go 1.27\n", "go 1.27\n", "go 1.27\n", "go 1.27.0\n", "go 1.27.0\n", "go 1.99\n",
	}
	useLines = []string{
		"use ./m\n", "use ./b\n", "use ./m/sub\n", "use .\n", "use ./nosuch\n", "use $K/m\n", "use $K/b\n",
		"use $K/./b\n", "use ./x\n", "use ./m/\n", "use (\n\t./b\n\t./m/sub // nested\n)\n", "use \"./b\"\n",
	}
	workLines = []string{
		"replace example.com/x => ./x\n", "godebug panicnil=1\n", "godebug nosuch=1\n", "toolchain go1.27.0\n",
		"toolchain go1.21.0\n", "toolchain go1.28.0\n", "toolchain default\n", "bogus\n", "use\n", "// A comment.\n", "godebug tlskyber=0\n", "godebug tlskyber=1\n",
		"godebug default=go1.21\n", "godebug default=go1.99\n", "godebug (\n\tpanicnil=1\n\thttp2client=0\n)\n",
	}
	workReplaceLines = []string{
		"replace example.com/x => ./x\n", "replace example.com/x v1.0.0 => ./x\n", "replace example.com/x v1.1.0 => ./x\n",
		"replace example.com/x => example.com/y v1.1.0\n", "replace example.com/x v1.0.0 => example.com/y v1.1.0\n",
		"replace example.com/m => ./x\n", "replace example.com/m v1.0.0 => ./x\n", "replace example.com/b => ./x\n",
		"replace example.com/y => ./x\n", "replace example.com/y v1.1.0 => ./b\n", "replace example.com/x => $K/x\n",
		"replace example.com/x => $K/./x\n", "replace example.com/x => ./nosuch\n", "replace example.com/x => ./b\n",
		"replace example.com/x v1.0 => ./x\n", "replace example.com/x => example.com/y v1.1\n",
		"replace (\n\texample.com/x => ./x\n\texample.com/x => ./b\n)\n", "replace example.com/x => ./x // the same\nreplace example.com/x => ./x\n",
		"replace example.com/nosuch => example.com/y v1.1.0\n", "replace example.com/x => ./m\n",
	}
	workModules = []string{
		"example.com/b", "example.com/b", "example.com/m", "example.com/m/sub", "example.com/x", "b",
		"example.com/b.", "go", "example.com/.b", "example.com/bbbbbbbb", "example.com/c", "example.com/d",
		"example.com/b/lib", "example.com/x/y", "example.com/e", "x",
	}
	workGoMods = []string{
		"", "go 1.16\n", "go 1.20\n", "go 1.20\n", "go 1.21\n", "go 1.22\n", "go 1.27\n", "go 1.27\n", "go 1.99\n",
		"go 1.27\n\ngodebug nosuch=1\n", "go 1.27\n\nrequire example.com/x v1.0.0\n",
		"go 1.27\n\nrequire example.com/y v1.1.0 // indirect\n", "go 1.16\n\nrequire example.com/x v1.0.0\n",
		"go 1.27\n\nrequire example.com/b v0.0.1\n", "require example.com/y v1.1.0\n",
		"go 1.21\n\nrequire (\n\texample.com/x v1.0.0\n\texample.com/y v1.0.0\n)\n",
	}
	moduleDirs  = []string{"b", "b", "x", "m/sub", "m/x", "c", ""}
	goworkPaths = []string{"", "", "off", "$K/go.work", "$K/none.work", "$K/m", "$K/x/other.work"}
	workImports = []string{"", "", "/sub", "/lib", "/nosuch", "/internal/x", "/x"}
)

// isWorkspace reports whether the input has a go.work file.
func isWorkspace(in input) bool {
	for _, f := range in.files {
		if path.Base(f.path) == "go.work" {
			return true
		}
	}
	return false
}

// moduleRoots returns the directories of the input with a go.mod file,
// outside the module cache and GOPATH, with the path each file declares.
func moduleRoots(in input) (roots, paths []string) {
	for _, f := range in.files {
		dir := path.Dir(f.path)
		if path.Base(f.path) != "go.mod" || strings.HasPrefix(dir+"/", "mc/") || strings.HasPrefix(dir+"/", "gopath/") {
			continue
		}
		_, after, _ := strings.Cut(f.content, "module ")
		line, _, _ := strings.Cut(after, "\n")
		roots = append(roots, dir)
		paths = append(paths, strings.Fields(line + " example.com/m")[0])
	}
	return roots, paths
}

// inK spells the pool entry text with the directory that holds go.work.
func inK(text string) string {
	return strings.ReplaceAll(text, "$K", *work+"/k0")
}

// editWorkFile changes a go.work file: the Go it is for, the modules it
// names, or a line of it. Most of the modules it adds are in roots,
// which have a go.mod file.
func editWorkFile(random *rand.Rand, text string, roots []string) string {
	switch random.Intn(10) {
	case 0:
		if wholeGoLine.MatchString(text) {
			return wholeGoLine.ReplaceAllLiteralString(text, pick(random, workGoLines))
		}
		return pick(random, workGoLines) + text
	case 1, 2, 5, 6, 7:
		if len(roots) > 0 && random.Intn(3) > 0 {
			return text + "use " + pick(random, []string{"./", "./", inK("$K/")}) + pick(random, roots) + "\n"
		}
		return text + inK(pick(random, useLines))
	case 3:
		all := strings.SplitAfter(text, "\n")
		at := random.Intn(len(all))
		return strings.Join(all[:at], "") + strings.Join(all[at+1:], "")
	case 4:
		return text + pick(random, workLines)
	case 8:
		return text + inK(pick(random, workReplaceLines))
	}
	return text
}

// editProxy sets GOPROXY to off, to a directory or to the server of the
// recorder. Three times in four it also takes the go.mod file of a
// module out of the module cache, and now and then puts it into the
// directory, from where the go command downloads it.
func editProxy(random *rand.Rand, in *input) {
	in.goproxy = pick(random, []string{"", "off", "off", "dir", "dir"})
	var mods []int
	for i, f := range in.files {
		if strings.HasPrefix(f.path, "mc/cache/download/") && strings.HasSuffix(f.path, ".mod") {
			mods = append(mods, i)
		}
	}
	if len(mods) == 0 || random.Intn(4) == 0 {
		return
	}
	at := mods[random.Intn(len(mods))]
	moved := in.files[at]
	in.files = append(in.files[:at:at], in.files[at+1:]...)
	if random.Intn(4) == 0 {
		moved.path = "proxy/" + strings.TrimPrefix(moved.path, "mc/cache/download/")
		in.files = append(in.files, moved)
	}
}

// editWork changes what an input says about its workspace: the go.work
// file, the go.mod file of a module, a file of a module, GOWORK, the
// working directory or the patterns.
func editWork(random *rand.Rand, in *input, n names) {
	roots, paths := moduleRoots(*in)
	at := random.Intn(len(in.files))
	switch random.Intn(14) {
	case 12, 13:
		editProxy(random, in)
	case 0, 1, 2:
		for i, f := range in.files {
			if path.Base(f.path) == "go.work" {
				in.files[i].content = editWorkFile(random, f.content, roots)
			}
		}
	case 3:
		if len(roots) > 0 {
			name := path.Join(roots[random.Intn(len(roots))], "go.mod")
			edit(in, name, func(string) string {
				return "module " + pick(random, workModules) + "\n\n" + pick(random, workGoMods)
			})
		}
	case 4:
		dir := pick(random, moduleDirs)
		in.files = append(in.files,
			file{path.Join(dir, "go.mod"), "module " + pick(random, workModules) + "\n\n" + pick(random, workGoMods)},
			file{path.Join(dir, pick(random, dirNames), pick(random, fileNames)), goSource(random, n)})
		if random.Intn(3) > 0 {
			edit(in, "go.work", func(text string) string { return text + "use ./" + dir + "\n" })
		}
	case 5, 6:
		if len(roots) > 0 {
			name := path.Join(roots[random.Intn(len(roots))], pick(random, dirNames), pick(random, fileNames))
			if path.Base(name) != "go.mod" || random.Intn(4) == 0 {
				in.files = append(in.files, file{name, content(random, path.Base(name), n)})
			}
		}
	case 7:
		in.gowork = inK(pick(random, goworkPaths))
	case 8:
		if dir := path.Dir(in.files[at].path); !strings.HasPrefix(dir+"/", "mc/") && !strings.HasSuffix(in.files[at].path, "/") {
			in.cwd = dir
		}
	case 9, 10:
		pattern := "./..."
		if len(roots) > 0 {
			i := random.Intn(len(roots))
			pattern = pick(random, []string{
				inK("$K/" + roots[i] + "/..."), inK("$K/" + roots[i]), paths[i] + pick(random, workImports),
				"./...", "builtin", inK("$K/..."),
			})
		}
		if random.Intn(3) == 0 {
			in.patterns = nil
		}
		in.patterns = append(in.patterns, pattern)
	default:
		if random.Intn(3) == 0 {
			in.files = append(in.files, file{"vendor/x/x.go", "package x\n"})
		}
	}
}
