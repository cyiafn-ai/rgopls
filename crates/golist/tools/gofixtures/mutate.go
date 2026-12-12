package main

import (
	"math/rand"
	"path"
	"slices"
	"strings"
)

// The pools that the random edits draw from. A `$` in an import path or
// a pattern is the path of the module.
var (
	fileNames = []string{
		"a.go", "b.go", "c.go", "a_test.go", "x_test.go", "a_linux.go", "a_windows.go", "a_arm64.go",
		"a_js_wasm.go", "_a.go", ".a.go", "A.go", "a.c", "a.h", "a.s", "a.S", "a.cc", "a.m", "a.f",
		"a.syso", "a.swig", "a.swigcxx", "a.txt", "b.txt", ".hidden", "go.mod", "a b.go", "-a.go",
		"_cgo_x.go", "é.go", "a!.go",
	}
	dirNames = []string{
		"", "", "sub", "sub", "sub/deep", "internal/x", "sub/internal/y", "vendor/v", "sub/vendor/v",
		"testdata", "_h", ".d", "cmd/c", "x", "y", "SUB", "a.go", "data", "data/more",
	}
	packageNames = []string{
		"a", "a", "a", "main", "a_test", "x", "documentation", "_", "sub",
		`a // import "x/y"`, `a /* import "." */`, `a // import "example.com/m"`, `a // import x`,
	}
	importPaths = []string{
		"fmt", "os", "net", "unsafe", "C", "embed", "errors", "testing", "runtime", "runtime/cgo",
		"syscall", "sync", "strings", "internal/abi", "cmd/hello", "cmd/internal/greet",
		"golang.org/x/net/idna", "vendor/golang.org/x/net/idna", "testing/internal/testdeps",
		"nosuch", "nosuch/x", "builtin",
		"$", "$/sub", "$/sub", "$/sub/deep", "$/internal/x", "$/sub/internal/y", "$/vendor/v",
		"$/sub/vendor/v", "$/x", "$/y", "$/cmd/c", "$/nosuch", "$/SUB", "$/testdata", "$/data",
		"", ".", "./x", "../x", "/abs", "a@v1", "mod/x", "std", "all", "appengine", "example.org/other",
		"Example.com/m", "$/sub/", "$//sub", "a b",
		"./sub", "./sub", "./internal/x", "../m/sub", "./sub/", "..", "fmt/", "x/y", "x/v2/y",
	}
	lines = []string{
		"//go:build linux", "//go:build !linux", "//go:build ignore", "// +build windows",
		"//go:build (", "//go:build cgo", "//go:build foo || go1.27", "import \"C\"",
		"//go:embed *.txt", "//go:embed data", "//go:embed all:data a.go", "//go:embed nosuch",
		"//go:embed [", "//go:embed ../a.txt", "func {", "var x = \x00", "//go:binary-only-package",
		"//line x.go:9", "/*line y.go:3:4*/", "", "// A comment.", "package b", "import \"fmt\"",
		"import _ \"embed\"", "var s string", ")", "\"",
		"func TestA(t *testing.T) {}", "func TestB(t testing.T) {}", "func TestMain(m *testing.M) {}",
		"func BenchmarkA(b *testing.B) {}", "func FuzzA[T any](f *testing.F) {}", "func Test() {}",
		"//go:debug panicnil=1", "//go:debug panicnil=0", "//go:debug nosuch=1", "//go:debug",
		"//go:debug tlskyber=0", "//go:debugx", "//go:debug default=go1.21", "//go:debug a b=1",
	}
	patterns = []string{
		"./...", "./...", ".", "./sub", "./sub/...", "builtin", "fmt", "$/sub", "$", "./x/..", "..",
		"../...", "./nosuch", "$M/sub", "$M/...", "./.../deep", "./s...", "sub", "./vendor/...",
		"./internal/...", "unsafe", "./cmd/...", "net", "os", "errors", "./sub/", "$/nosuch",
		"./testdata", "./_h/...", "nosuch", "./a.go", "./a.go/...", "./data/...", "$/x@v1",
		"./sub/../sub", "$M", "$G/src/fmt", "./../m", "x/y", "fmt/", "vendor/golang.org/x/net/idna",
	}
	// goFiles are arguments that name Go files, or look as if they did.
	goFiles = []string{
		"a.go", "a.go", "b.go", "c.go", "a_test.go", "x_test.go", "./a.go", "./b.go", "sub/a.go", "./sub/a.go",
		"sub/b.go", "$M/a.go", "$M/b.go", "$M/sub/a.go", "../a.go", "../m/a.go", "a_linux.go", "a_windows.go",
		"_a.go", ".a.go", "A.go", "nosuch.go", "a.txt", "./...", "-a.go", "a b.go", "sub/deep/a.go", "x/a.go",
		"internal/x/a.go", "$G/src/fmt/print.go", "$R/gopath/src/x/y/y.go", "$R/out/x.go", "testdata/a.go",
	}
	modes    = []string{"on", "auto", "auto", "off"}
	systems  = [][2]string{{"linux", "amd64"}, {"linux", "amd64"}, {"windows", "amd64"}, {"darwin", "arm64"}, {"js", "wasm"}, {"linux", "arm"}}
	tagLists = []string{"", "", "foo", "foo,bar"}
	modules  = []string{"example.com/m", "example.com/m", "m", "example.com/m/v2", "fmt", "errors/x"}
	goLines  = []string{"", "go 1.16\n", "go 1.20\n", "go 1.21\n", "go 1.27\n", "go 1.27\n", "go 1.27.0\n"}
)

func pick(random *rand.Rand, pool []string) string {
	return pool[random.Intn(len(pool))]
}

// modulePath is the path that the go.mod file of the input declares.
func modulePath(in input) string {
	for _, f := range in.files {
		if _, after, isThere := strings.Cut(f.content, "module "); isThere && f.path == "m/go.mod" {
			line, _, _ := strings.Cut(after, "\n")
			return strings.Fields(line + " x")[0]
		}
	}
	return "example.com/m"
}

// goSource is a Go file made of the pools.
func goSource(random *rand.Rand, n names) string {
	var text strings.Builder
	for random.Intn(4) == 0 {
		text.WriteString(pick(random, lines) + "\n")
		if random.Intn(2) == 0 {
			text.WriteString("\n")
		}
	}
	text.WriteString("package " + pick(random, packageNames) + "\n")
	for range random.Intn(4) {
		name := pick(random, []string{"", "", "", "_ ", ". ", "x "})
		text.WriteString("\nimport " + name + "\"" + n.imported(random) + "\"\n")
	}
	for random.Intn(5) == 0 {
		text.WriteString("\n" + pick(random, lines) + "\n")
	}
	return text.String()
}

// content is what a new file with the name holds.
func content(random *rand.Rand, name string, n names) string {
	switch {
	case strings.HasSuffix(name, ".go"):
		return goSource(random, n)
	case name == "go.mod":
		return "module example.com/nested\n"
	case strings.HasSuffix(name, ".c"):
		return "int x;\n"
	case random.Intn(3) == 0:
		return pick(random, lines) + "\n"
	}
	return ""
}

// editLine changes one line of a file: it puts a line of the pool in, or
// takes a line out, or names another package.
func editLine(random *rand.Rand, text string, n names) string {
	all := strings.SplitAfter(text, "\n")
	at := random.Intn(len(all))
	switch random.Intn(4) {
	case 0:
		return strings.Join(all[:at], "") + strings.Join(all[at+1:], "")
	case 1:
		for i, line := range all {
			if strings.HasPrefix(line, "package ") {
				all[i] = "package " + pick(random, packageNames) + "\n"
			}
		}
		return strings.Join(all, "")
	case 2:
		return strings.Join(all[:at], "") + "import \"" + n.imported(random) + "\"\n" + strings.Join(all[at:], "")
	}
	return strings.Join(all[:at], "") + pick(random, lines) + "\n" + strings.Join(all[at:], "")
}

// mutate edits a seed at random: its files, the build, the patterns,
// and what it says about the modules it requires. It asks for the tests
// of every seed that does, and of half of the others.
func mutate(random *rand.Rand, in input) input {
	in.files = append([]file(nil), in.files...)
	in.patterns = append([]string(nil), in.patterns...)
	for range 1 + random.Intn(4) {
		n := namesOf(in)
		if isWorkspace(in) && random.Intn(2) == 0 {
			editWork(random, &in, n)
			continue
		}
		if isGopath(in) && random.Intn(2) == 0 {
			editGopath(random, &in, n)
			continue
		}
		if (hasVendor(in) || isWorkspace(in) && random.Intn(10) == 0) && random.Intn(2) == 0 {
			editVendor(random, &in, n)
			continue
		}
		at := random.Intn(len(in.files))
		chosen := in.files[at]
		isRoot := chosen.path == "m/go.mod"
		switch random.Intn(15) {
		case 0, 1, 2:
			name := path.Join("m", pick(random, dirNames), pick(random, fileNames))
			if random.Intn(40) == 0 {
				// A package of GOPATH, which counts without modules.
				name = "gopath/src/x/y/y.go"
			}
			if name == "m/go.mod" || strings.HasPrefix(name, "m/vendor/") {
				continue
			}
			in.files = append(in.files, file{name, content(random, path.Base(name), n)})
		case 3:
			if !isRoot && len(in.files) > 2 {
				in.files = append(in.files[:at], in.files[at+1:]...)
			}
		case 4, 5:
			if strings.HasSuffix(chosen.path, ".go") {
				in.files[at].content = editLine(random, chosen.content, n)
			}
		case 6:
			if strings.HasSuffix(chosen.path, ".go") {
				in.files[at].content = goSource(random, n)
			}
		case 7:
			if hasGoFile(in.patterns) && random.Intn(4) > 0 {
				// An input that names Go files mostly keeps doing so.
				editFiles(random, &in)
				continue
			}
			in.patterns = nil
			for range random.Intn(4) {
				in.patterns = append(in.patterns, n.pattern(random))
			}
		case 8:
			if dir := path.Dir(chosen.path); strings.HasPrefix(dir+"/", "m/") && !strings.HasSuffix(chosen.path, "/") {
				in.cwd = dir
			}
		case 9:
			system := systems[random.Intn(len(systems))]
			in.goos, in.goarch = system[0], system[1]
			in.tags = pick(random, tagLists)
			in.old = random.Intn(2) == 0
		case 10:
			for i, f := range in.files {
				if f.path == "m/go.mod" {
					in.files[i].content = "module " + pick(random, modules) + "\n\n" + pick(random, goLines)
				}
			}
		case 11:
			in.cgo = random.Intn(3) == 0
		case 12:
			// GO111MODULE, and with auto half of the time no go.mod
			// file, which is the go command without modules.
			in.mode = pick(random, modes)
			if in.mode == "auto" && random.Intn(2) == 0 {
				in.files = slices.DeleteFunc(in.files, func(f file) bool { return f.path == "m/go.mod" })
				if len(in.files) == 0 {
					in.files = []file{{"m/a.go", "package a\n"}}
				}
			}
		default:
			editModules(random, &in, n)
		}
	}
	if in.goos != "linux" || in.goarch != "amd64" {
		in.cgo = false
	}
	// gopls asks with -test, so half of the inputs do.
	in.tests = in.tests || random.Intn(2) == 0
	return dedup(in)
}

// hasGoFile reports whether an argument looks like a Go file.
func hasGoFile(arguments []string) bool {
	return slices.ContainsFunc(arguments, func(argument string) bool { return strings.HasSuffix(argument, ".go") })
}

// editFiles changes the arguments of an input that names Go files: one
// more, one less, or another in the place of one.
func editFiles(random *rand.Rand, in *input) {
	root := *work + "/k0"
	argument := strings.NewReplacer("$M", root+"/m", "$G", *work+"/goroot", "$R", root).Replace(pick(random, goFiles))
	at := random.Intn(len(in.patterns))
	switch random.Intn(4) {
	case 0:
		if len(in.patterns) > 1 {
			in.patterns = slices.Delete(in.patterns, at, at+1)
		}
	case 1:
		in.patterns[at] = argument
	default:
		in.patterns = slices.Insert(in.patterns, at, argument)
	}
}

// dedup keeps the last of the files with one path, and no file under a
// path that is a file, so that the tree can be written.
func dedup(in input) input {
	last := map[string]int{}
	for i, f := range in.files {
		last[f.path] = i
	}
	var files []file
	for i, f := range in.files {
		isUnderFile := false
		for dir := path.Dir(f.path); dir != "."; dir = path.Dir(dir) {
			_, isFile := last[dir]
			isUnderFile = isUnderFile || isFile
		}
		if last[f.path] == i && !isUnderFile {
			files = append(files, f)
		}
	}
	in.files = files
	// The working directory is one that a file is in.
	hasCwd := false
	for _, f := range files {
		hasCwd = hasCwd || in.cwd == "." || strings.HasPrefix(f.path, in.cwd+"/")
	}
	if !hasCwd {
		in.cwd = "m"
	}
	// With modules rgopls leaves a pattern that names packages with
	// dots, or a set of them, to the go command, and says which. Only
	// seeds ask for one, so that the recorder need not know when that
	// reason comes first.
	if withModules(in) {
		for i, pattern := range in.patterns {
			isLocal := pattern == "." || pattern == ".." || strings.HasPrefix(pattern, "./") || strings.HasPrefix(pattern, "../") || path.IsAbs(pattern)
			switch {
			case pattern == "all" || pattern == "std" || pattern == "cmd" || pattern == "tool" || pattern == "work",
				!isLocal && strings.Contains(pattern, "..."):
				in.patterns[i] = "./..."
			}
		}
	}
	return in
}

// withModules reports whether the go command works with modules for
// the input: GO111MODULE is on, or auto with a go.mod file in the
// working directory or above it.
func withModules(in input) bool {
	if in.mode != "auto" {
		return in.mode == "on"
	}
	for _, f := range in.files {
		if dir, isMod := strings.CutSuffix(f.path, "/go.mod"); isMod && (in.cwd == dir || strings.HasPrefix(in.cwd, dir+"/")) {
			return true
		}
	}
	return false
}
