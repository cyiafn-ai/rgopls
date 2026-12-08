package main

import (
	"bufio"
	"encoding/json"
	"fmt"
	"math/rand"
	"path/filepath"
	"strconv"
	"strings"

	"golang.org/x/tools/gopls/internal/cache"
)

// tree makes paths under /w of the names of files.
func tree(files map[string]string) map[string]string {
	rooted := map[string]string{}
	for name, text := range files {
		rooted[filepath.Join("/w", name)] = text
	}
	return rooted
}

// uri is the URI of the file with the name `name` under /w.
func uri(name string) string {
	return "file://" + strings.ReplaceAll(filepath.Join("/w", name), " ", "%20")
}

func uris(names ...string) []string {
	var list []string
	for _, name := range names {
		list = append(list, uri(name))
	}
	return list
}

// within is a folder with gopls's default settings and the environment of
// a Linux machine with nothing set, but for the pairs of env.
func within(dir string, env ...string) cache.RgoplsFolder {
	folder := cache.RgoplsFolder{Dir: uri(dir), ZeroConfig: true, Env: map[string]string{
		"GOOS": "linux", "GOARCH": "amd64", "GOPATH": "/gp", "GO111MODULE": "", "GOWORK": "", "GOPACKAGESDRIVER": "",
	}}
	for i := 0; i+1 < len(env); i += 2 {
		folder.Env[env[i]] = env[i+1]
	}
	return folder
}

// replacing is a folder as within, with includeReplaceInWorkspace on.
func replacing(dir string, env ...string) cache.RgoplsFolder {
	folder := within(dir, env...)
	folder.IncludeReplace = true
	return folder
}

const (
	modA  = "module golang.org/a\ngo 1.18\n"
	modB  = "module golang.org/b\ngo 1.18\n"
	modC  = "module golang.org/c\ngo 1.18\n"
	useAB = "go 1.18\nuse (\n\t./a\n\t./b\n)\n"
	// replaced is the go.mod of upstream's cases with a nested replace.
	replaced = "module golang.org/a\n require golang.org/b v1.2.3\nreplace example.com/b => ./b"
	// parent is a go.mod that replaces a module with the directory above.
	parent = "module golang.org/b\ngo 1.18\nrequire golang.org/a v1.2.3\nreplace golang.org/a => ../"
	// several is the go.mod of upstream's case with two replaced modules.
	several    = "\nmodule golang.org/root\n\nrequire (\n\tgolang.org/a v1.2.3\n\tgolang.org/b v1.2.3\n\tgolang.org/c v1.2.3\n)\n\nreplace (\n\tgolang.org/b => ./b\n\tgolang.org/c => ./c\n\t// Note: d is not replaced\n)\n"
	forWindows = "//go:build windows\n\npackage p\n"
	forLinux   = "//go:build linux\n\npackage p\n"
)

// upstream holds the cases of gopls's TestZeroConfigAlgorithm, in its
// order, with the tree under /w.
var upstream = []cache.RgoplsCase{
	{Files: tree(map[string]string{"go.work": useAB, "a/go.mod": modA, "b/go.mod": modB}), Folders: []cache.RgoplsFolder{within(".")}},
	{Files: tree(map[string]string{"go.mod": modA}), Folders: []cache.RgoplsFolder{within(".")}},
	{
		Files:   tree(map[string]string{"src/golang.org/a/a.go": "package a", "src/golang.org/b/b.go": "package b"}),
		Folders: []cache.RgoplsFolder{within("src", "GOPATH", "/w")},
		Open:    uris("src/golang.org/a/a.go", "src/golang.org/b/b.go"),
	},
	{Files: tree(map[string]string{"foo.go": "package foo"}), Folders: []cache.RgoplsFolder{within(".")}},
	{Files: tree(map[string]string{"a/go.mod": modA, "b/go.mod": modB}), Folders: []cache.RgoplsFolder{within("a"), within("b")}},
	{Files: tree(map[string]string{"a/go.mod": modA, "b/go.mod": modB}), Folders: []cache.RgoplsFolder{within(".")}},
	{
		Files:   tree(map[string]string{"a/go.mod": modA, "a/a.go": "package a", "b/go.mod": modB, "b/b.go": "package b"}),
		Folders: []cache.RgoplsFolder{within(".")},
		Open:    uris("a/a.go"),
	},
	{
		Files:   tree(map[string]string{"a/go.mod": modA, "a/a.go": "package a", "b/go.mod": modB, "b/b.go": "package b"}),
		Folders: []cache.RgoplsFolder{within(".")},
		Open:    uris("a/a.go", "b/b.go"),
	},
	{
		Files:   tree(map[string]string{"go.work": useAB, "a/go.mod": modA, "a/a.go": "package a", "b/go.mod": modB, "b/b.go": "package b"}),
		Folders: []cache.RgoplsFolder{within(".")},
		Open:    uris("a/a.go", "b/b.go"),
	},
	{
		Files:   tree(map[string]string{"nested/go.work": "go 1.18\nuse (\n\t../a\n\t../b\n)\n", "a/go.mod": modA, "a/a.go": "package a", "b/go.mod": modB, "b/b.go": "package b"}),
		Folders: []cache.RgoplsFolder{within(".", "GOWORK", "/w/nested/go.work")},
		Open:    uris("a/a.go", "b/b.go"),
	},
	{
		Files:   tree(map[string]string{"go.work": "go 1.18\nuse (\n\t./a\n)\n", "a/go.mod": modA, "a/a.go": "package a", "b/go.mod": modA, "b/b.go": "package b"}),
		Folders: []cache.RgoplsFolder{within(".")},
		Open:    uris("a/a.go", "b/b.go"),
	},
	{
		Files:   tree(map[string]string{"go.work": useAB, "a/go.mod": modA, "a/a.go": "package a", "b/go.work": "go 1.18\nuse (\n\t.\n\t./c\n)\n", "b/go.mod": modB, "b/b.go": "package b", "b/c/go.mod": modC}),
		Folders: []cache.RgoplsFolder{within(".")},
		Open:    uris("a/a.go", "b/b.go", "b/c/c.go"),
	},
	{
		Files:   tree(map[string]string{"go.work": useAB, "a/go.mod": modA, "a/a.go": "package a", "b/go.work": "go 1.18\nuse (\n\t.\n)\n", "b/go.mod": modB, "b/b.go": "package b", "b/c/go.mod": modC}),
		Folders: []cache.RgoplsFolder{within(".")},
		Open:    uris("a/a.go", "b/b.go", "b/c/c.go"),
	},
	{
		Files:   tree(map[string]string{"go.mod": replaced, "a.go": "package a", "b/go.mod": modB, "b/b.go": "package b"}),
		Folders: []cache.RgoplsFolder{replacing(".")},
		Open:    uris("a/a.go", "b/b.go"),
	},
	{
		Files:   tree(map[string]string{"go.mod": "module golang.org/a", "a.go": "package a", "b/go.mod": parent, "b/b.go": "package b"}),
		Folders: []cache.RgoplsFolder{replacing(".")},
		Open:    uris("a/a.go", "b/b.go"),
	},
	{
		Files: tree(map[string]string{
			"go.mod": several, "a.go": "package a", "b/go.mod": "module golang.org/b\ngo 1.18", "b/b.go": "package b",
			"c/go.mod": "module golang.org/c\ngo 1.18", "c/c.go": "package c", "d/go.mod": "module golang.org/d\ngo 1.18", "d/d.go": "package d",
		}),
		Folders: []cache.RgoplsFolder{replacing(".")},
		Open:    uris("b/b.go", "c/c.go", "d/d.go"),
	},
	{
		Files:   tree(map[string]string{"go.mod": "module golang.org/a\ngo 1.18", "a.go": "package a", "b/go.mod": parent, "b/b.go": "package b"}),
		Folders: []cache.RgoplsFolder{within("b")},
		Open:    uris("a.go", "b/b.go"),
	},
	{
		Files:   tree(map[string]string{"go.mod": replaced, "a.go": "package a", "b/go.mod": modB, "b/b.go": "package b"}),
		Folders: []cache.RgoplsFolder{within(".")},
		Open:    uris("a/a.go", "b/b.go"),
	},
}

// open is an open file: its name under /w, its language and its text.
func open(name, lang, text string) [3]string {
	return [3]string{uri(name), lang, text}
}

// more holds cases for what upstream's test leaves out.
var more = []cache.RgoplsCase{
	// A file for another system gets a view of its own.
	{
		Files:    tree(map[string]string{"go.mod": modA, "a.go": "package a"}),
		Overlays: [][3]string{open("w.go", "go", forWindows), open("a.go", "go", "package a")},
		Folders:  []cache.RgoplsFolder{within(".")},
		Open:     uris("w.go", "a.go"),
		Probes:   uris("w.go", "a.go", "go.mod", "b/missing.go"),
	},
	// The first port in gopls's order that takes the file wins.
	{
		Overlays: [][3]string{
			open("d.go", "go", "//go:build !linux\n\npackage p\n"), open("p.s", "go.s", "// +build plan9\n\nTEXT"),
			open("x_js.go", "go", "package p"), open("two.go", "go", "//go:build windows\n//go:build darwin\npackage p\n"),
			open("never.go", "go", "//go:build ignore\n\npackage p\n"), open("cgo.go", "go", "//go:build cgo && arm\n\npackage p\n"),
		},
		Folders: []cache.RgoplsFolder{within(".")},
		Open:    uris("d.go", "p.s", "x_js.go", "two.go", "never.go", "cgo.go"),
		Probes:  uris("d.go", "p.s", "x_js.go", "two.go", "never.go", "cgo.go"),
	},
	// The language of an open file counts, not its name.
	{
		Overlays: [][3]string{open("a.txt", "go", forWindows), open("b.go", "plaintext", forWindows), open("c.go", "", forWindows), open("d.go", "go.mod", forWindows)},
		Folders:  []cache.RgoplsFolder{within(".")},
		Open:     uris("a.txt", "b.go", "c.go", "d.go"),
		Probes:   uris("a.txt", "b.go", "c.go", "d.go"),
	},
	// A file on disk for another system, and one that is missing.
	{
		Files:   tree(map[string]string{"w.go": forWindows, "a/w_windows.go": "package p"}),
		Folders: []cache.RgoplsFolder{within("."), within("a")},
		Open:    uris("w.go", "a/w_windows.go", "missing.go"),
		Probes:  uris("w.go", "a/w_windows.go", "missing.go"),
	},
	// GO111MODULE, GOWORK and a driver decide before the files do.
	{Files: tree(map[string]string{"go.mod": modA, "go.work": "use .\n"}), Folders: []cache.RgoplsFolder{within(".", "GO111MODULE", "off"), within(".", "GO111MODULE", "on"), within(".", "GO111MODULE", "auto")}},
	{Files: tree(map[string]string{"go.mod": modA, "go.work": "use .\n"}), Folders: []cache.RgoplsFolder{within(".", "GOWORK", "off"), within(".", "GOPACKAGESDRIVER", "/bin/driver"), within("a", "GOWORK", "/w/go.work")}},
	{Folders: []cache.RgoplsFolder{within(".", "GOPATH", "/w", "GO111MODULE", "on"), within("src/x", "GOPATH", "/elsewhere:/w"), within("src", "GOPATH", "/w"), within(".", "GOPATH", "/w"), within("src", "GOPATH", "")}},
	// A go.work that cannot be read or parsed.
	{Files: tree(map[string]string{"go.work": "use\n", "a/go.mod": modA, "a/a.go": "package a"}), Folders: []cache.RgoplsFolder{within(".")}, Open: uris("a/a.go"), Probes: uris("a/a.go", "go.work")},
	{Files: tree(map[string]string{"a/go.mod": modA, "dir/x": ""}), Folders: []cache.RgoplsFolder{within(".", "GOWORK", "/w/none/go.work"), within("a", "GOWORK", "/w/dir"), within(".", "GOWORK", "/w/dir/x/go.work")}},
	// The module files of a go.work and of the replace directives of a go.mod.
	{Files: tree(map[string]string{"go.work": "use (\n\t/abs/m\n\t../up\n\t./a/../b\n)\n"}), Folders: []cache.RgoplsFolder{within(".")}, Probes: []string{"file:///abs/m/x.go", "file:///up/x.go"}},
	{
		Files:   tree(map[string]string{"go.mod": "module m\nreplace (\n\ta => /abs/a\n\tb v1.0.0 => c v1.0.0\n\td => ./d/\n)\n", "d/go.mod": "module d\n", "d/d.go": "package d"}),
		Folders: []cache.RgoplsFolder{replacing("."), within(".")},
		Open:    uris("d/d.go"),
		Probes:  uris("d/d.go"),
	},
	{Files: tree(map[string]string{"go.mod": "module\n", "b/go.mod": modB, "b/b.go": "package b"}), Folders: []cache.RgoplsFolder{within(".")}, Open: uris("b/b.go")},
	// An open go.mod that is not on disk makes a module.
	{Overlays: [][3]string{open("a/go.mod", "go.mod", modA), open("a/a.go", "go", "package a")}, Folders: []cache.RgoplsFolder{within("."), within("a")}, Open: uris("a/a.go")},
	// Folders inside folders, a vendor directory, and a folder that turns the guessing off.
	{
		Files:   tree(map[string]string{"go.mod": modA, "vendor/v/v.go": forWindows, "in/x.go": forWindows, "in/vendor/v/v.go": forWindows, "off/x.go": forWindows}),
		Folders: []cache.RgoplsFolder{within("."), within("in"), within("in/vendor"), {Dir: uri("off"), Env: within(".").Env}},
		Open:    uris("vendor/v/v.go", "in/x.go", "in/vendor/v/v.go", "off/x.go"),
		Probes:  uris("vendor/v/v.go", "in/x.go", "in/vendor/v/v.go", "off/x.go"),
	},
	// A folder and an open file by other spellings, and a file in no folder.
	{
		Files:   tree(map[string]string{"a/go.mod": modA, "a/a.go": forWindows, "my dir/x.go": forWindows}),
		Folders: []cache.RgoplsFolder{{Dir: "file:///w/a/", ZeroConfig: true, Env: within(".").Env}, within("my dir")},
		Open:    []string{"file:///w/a//a.go", "file:///w/a/a.go", "file:///w/my%20dir/x.go", "file:///other/x.go"},
		Probes:  []string{"file:///w/a//a.go", "file:///w/a/a.go", "file:///w/a/../a/a.go", "file:///other/x.go"},
	},
	// A file for the system of its folder adds nothing to the environment, and a
	// file of another language is not read for its port.
	{
		Files:    tree(map[string]string{"go.work": "use ./a\n", "a/go.mod": modA, "b/go.mod": modB, "b/l.go": forLinux, "c/go.mod": modC, "c/l.go": "//go:build unix\n\npackage p\n"}),
		Overlays: [][3]string{open("b/d.go", "go.mod", forWindows)},
		Folders:  []cache.RgoplsFolder{within(".")},
		Open:     uris("b/d.go", "b/l.go", "c/l.go"),
		Probes:   uris("b/d.go", "b/l.go", "c/l.go"),
	},
	// A folder with zeroConfig off has the view of the folder alone.
	{Files: tree(map[string]string{"off/x.go": forWindows}), Folders: []cache.RgoplsFolder{{Dir: uri("off"), Env: within(".").Env}}, Open: uris("off/x.go"), Probes: uris("off/x.go")},
	// A folder is under GOPATH by its path as written, and not with GO111MODULE on.
	{Folders: []cache.RgoplsFolder{{Dir: "file:///w/x/../src", ZeroConfig: true, Env: within(".", "GOPATH", "/w").Env}, within("src/x", "GOPATH", "/w", "GO111MODULE", "on")}},
	// A folder in a module that the go.work file leaves out still has the go.work
	// view, and so has a file in no module.
	{
		Files:   tree(map[string]string{"go.work": "use ./a\n", "a/go.mod": modA, "b/go.mod": modB, "x/x.go": "package x"}),
		Folders: []cache.RgoplsFolder{within("b"), within(".")},
		Open:    uris("x/x.go"),
		Probes:  uris("x/x.go", "b/b.go"),
	},
	// Of the views whose root counts, those with the longest root hold a file.
	{Folders: []cache.RgoplsFolder{within("src", "GOPATH", "/w"), within("src/x", "GOPATH", "/w"), within("src", "GOPATH", "/w")}, Probes: uris("src/x/f.go", "src/f.go", "f.go")},
	{Folders: []cache.RgoplsFolder{within("src/x", "GOPATH", "/w"), within("src", "GOPATH", "/w")}, Probes: uris("src/x/y/f.go")},
	{
		Folders: []cache.RgoplsFolder{within(".", "GOPACKAGESDRIVER", "d"), within("a", "GOPACKAGESDRIVER", "d"), within(".", "GOPACKAGESDRIVER", "d")},
		Probes:  append(uris("a/f.go", "f.go", "a/b/f.go"), "file:///other/f.go"),
	},
	{
		Files:   tree(map[string]string{"go.work": "use ./b\n", "b/go.work": "use .\n", "b/go.mod": modB}),
		Folders: []cache.RgoplsFolder{within("."), within("b"), within(".")},
		Probes:  uris("b/b.go"),
	},
	// Module views with the module of a file all hold it, whatever their roots.
	{Files: tree(map[string]string{"go.mod": "module m\nreplace b => ./b\n", "b/go.mod": modB}), Folders: []cache.RgoplsFolder{replacing("."), within("b")}, Probes: uris("b/b.go", "a.go")},
	// The types of view, in the order in which one is preferred to the next.
	{Files: tree(map[string]string{"go.work": "use ./a\n", "a/go.mod": modA}), Folders: []cache.RgoplsFolder{within("a", "GOWORK", "off"), within(".")}, Probes: uris("a/a.go")},
	{Files: tree(map[string]string{"src/x/m/go.mod": modA}), Folders: []cache.RgoplsFolder{within("src/x", "GOPATH", "/w"), within("src/x/m", "GOPATH", "/w")}, Probes: uris("src/x/m/f.go")},
	{Folders: []cache.RgoplsFolder{within("src", "GOPACKAGESDRIVER", "d"), within("src", "GOPATH", "/w")}, Probes: uris("src/f.go")},
	{Folders: []cache.RgoplsFolder{within("."), within(".", "GOPACKAGESDRIVER", "d")}, Probes: uris("f.go")},
	// A go.work file that uses no module holds no file but itself.
	{Files: tree(map[string]string{"go.work": "go 1.18\n"}), Folders: []cache.RgoplsFolder{within(".")}, Probes: uris("x.go", "go.work")},
	// Of two folders as long, a file is in the first. A folder named vendor has its files.
	{
		Files:   tree(map[string]string{"d.go": "//go:build darwin\n\npackage p\n", "vendor/w.go": forWindows}),
		Folders: []cache.RgoplsFolder{within("."), within(".", "GOOS", "plan9", "GOARCH", "386"), within("vendor")},
		Open:    uris("d.go", "vendor/w.go"),
	},
	// No folder at all, and the root as a folder.
	{Open: uris("a.go"), Probes: uris("a.go")},
	{Files: map[string]string{"/go.mod": modA, "/x/a.go": "package a"}, Folders: []cache.RgoplsFolder{{Dir: "file:///", ZeroConfig: true, Env: within(".").Env}}, Open: []string{"file:///x/a.go"}, Probes: []string{"file:///x/a.go", "file:///go.mod"}},
	// A folder on a Windows drive, on Linux: the search for go.mod stops at
	// the drive, and the path of the folder is not cleaned on the way up.
	{Files: map[string]string{"/go.mod": modA, "C:/x/a.go": "package a"}, Folders: []cache.RgoplsFolder{onDrive("x")}, Open: []string{"file:///C:/x/a.go"}, Probes: []string{"file:///C:/x/a.go", "file:///go.mod"}},
	{Files: map[string]string{"C:/y/go.mod": modA, "C:/y/x/a.go": "package a"}, Folders: []cache.RgoplsFolder{onDrive("y/x")}, Open: []string{"file:///C:/y/x/a.go"}, Probes: []string{"file:///C:/y/x/a.go", "file:///C:/y/go.mod"}},
	{Files: map[string]string{"C:/a/go.mod": modA, "C:/b/b.go": "package b"}, Folders: []cache.RgoplsFolder{onDrive("a/../b"), onDrive("b//")}, Open: []string{"file:///C:/b/b.go"}, Probes: []string{"file:///C:/b/b.go", "file:///C:/a/go.mod"}},
}

// onDrive is a folder as within, at dir on the drive C.
func onDrive(dir string) cache.RgoplsFolder {
	folder := within(".")
	folder.Dir = "file:///C:/" + dir
	return folder
}

var (
	viewDirs = []string{".", ".", "a", "a", "b", "a/c", "b/vendor/v", "my dir", "nested", "src/x"}
	modTexts = []string{
		modA, modB, "module m\nreplace x => ./b\n", "module m\nreplace x => ../\n", "module m\nreplace x => ./c\n", "module m\nreplace x => /w/b\n",
		"module m\nreplace x v1.0.0 => y v1.0.0\n", "module m\nreplace (\n\tx => ./a\n\ty => ../b\n)\n", "module\n", "bogus line\n", "",
	}
	workTexts = []string{
		"go 1.18\nuse ./a\n", useAB, "use .\n", "use /w/b\n", "use ../a\n", "use (\n\t.\n\t./c\n\t./x/y\n)\n", "go 1.18\n", "use\n", "bogus\n", "",
	}
	goNames = []string{"x.go", "y.go", "x_windows.go", "x_linux_arm64.go", "x_test.go", "x.s", "x_plan9.s", "_x.go", "x.txt", "x.c", "x_js_wasm.go"}
	goTexts = []string{
		"package p\n", forWindows, "//go:build darwin && arm64\n\npackage p\n", "// +build plan9\n\npackage p\n",
		"// +build js,wasm\n// +build !cgo\n\npackage p\n", "//go:build linux\n//go:build windows\npackage p\n", "//go:build cgo\n\npackage p\n",
		"//go:build ignore\n\npackage p\n", "//go:build go1.28\n\npackage p\n", "//go:build go1.27 && !linux\n\npackage p\n", "//go:build amd64.v1 && freebsd\n",
		"//go:build unix && !linux && !darwin\n\npackage p\n", "//go:build (\n\npackage p\n", "/* c */ //go:build windows\npackage p\n", "// +build windows\npackage p\n",
		"//go:build windows\x00\n\npackage p\n", "", "//go:build !windows && !linux && !darwin\n\npackage p\n", "//go:build gccgo\n\npackage p\n",
		"// +build windows\n\nTEXT x\n", "//go:build arm64\n\nTEXT x\n", "#include \"x.h\"\n// +build windows\n\n", "// +build !amd64 !linux\n\npackage p\n",
	}
	langs       = []string{"go", "go", "go", "go.s", "go.mod", "go.work", "", "plaintext", "gotmpl"}
	goosPorts   = []string{"linux/amd64", "linux/amd64", "windows/amd64", "darwin/arm64", "js/wasm", "plan9/386", "/", "linux/"}
	gopaths     = []string{"", "/gp", "/w", "/gp:/w", "/w/a:", "/w/src/.."}
	modes       = []string{"", "", "on", "off", "auto", "other"}
	goworks     = []string{"", "", "", "", "", "", "", "", "", "", "", "off", "/w/go.work", "/w/nested/go.work", "/w/missing/go.work", "/w/a"}
	drivers     = []string{"", "", "", "", "", "", "", "", "", "", "", "", "", "", "/bin/driver"}
	folderRoots = []string{"file:///", "file:///w/", "file:///w/a/../a", "file:///elsewhere", "file:///w/my%20dir/"}
)

func pick(rng *rand.Rand, from []string) string {
	return from[rng.Intn(len(from))]
}

// somewhere is the URI of a file a case may have, or one spelled in
// another way, or one that it does not have.
func somewhere(rng *rand.Rand, known []string) string {
	if len(known) > 0 && rng.Intn(5) > 0 {
		name := known[rng.Intn(len(known))]
		if rng.Intn(12) == 0 {
			slash := strings.LastIndex(name, "/")
			return name[:slash] + "/" + name[slash:]
		}
		return name
	}
	return uri(filepath.Join(pick(rng, viewDirs), pick(rng, goNames)))
}

// randomCase makes up a tree, open files, folders and probes.
func randomCase(rng *rand.Rand) cache.RgoplsCase {
	c := cache.RgoplsCase{Files: map[string]string{}}
	var known []string
	for n := rng.Intn(11); n > 0; n-- {
		dir := pick(rng, viewDirs)
		name, text := pick(rng, goNames), pick(rng, goTexts)
		switch rng.Intn(5) {
		case 0, 1:
			name, text = "go.mod", pick(rng, modTexts)
		case 2:
			name, text = "go.work", pick(rng, workTexts)
		}
		at := filepath.Join(dir, name)
		if rng.Intn(4) == 0 {
			lang := pick(rng, langs)
			if rng.Intn(2) == 0 {
				lang = map[string]string{"go.mod": "go.mod", "go.work": "go.work"}[name]
				if lang == "" {
					lang = "go"
				}
			}
			c.Overlays = append(c.Overlays, open(at, lang, text))
			if rng.Intn(2) == 0 {
				c.Files[filepath.Join("/w", at)] = pick(rng, goTexts)
			}
		} else {
			c.Files[filepath.Join("/w", at)] = text
		}
		known = append(known, uri(at))
	}
	for n := 1 + rng.Intn(3); n > 0; n-- {
		port := strings.Split(pick(rng, goosPorts), "/")
		folder := within(pick(rng, viewDirs), "GOOS", port[0], "GOARCH", port[1], "GOPATH", pick(rng, gopaths),
			"GO111MODULE", pick(rng, modes), "GOWORK", pick(rng, goworks), "GOPACKAGESDRIVER", pick(rng, drivers))
		if rng.Intn(10) == 0 {
			folder.Dir = pick(rng, folderRoots)
		}
		folder.ZeroConfig = rng.Intn(10) > 0
		folder.IncludeReplace = rng.Intn(2) == 0
		c.Folders = append(c.Folders, folder)
	}
	if rng.Intn(30) == 0 {
		c.Folders = nil
	}
	for n := rng.Intn(5); n > 0; n-- {
		c.Open = append(c.Open, somewhere(rng, known))
	}
	for n := rng.Intn(4); n > 0; n-- {
		c.Probes = append(c.Probes, somewhere(rng, known))
	}
	return c
}

// views records the seed cases and n more: the case as JSON, and what
// gopls chooses.
func views(out *bufio.Writer, n int) {
	cases := append(append([]cache.RgoplsCase{}, upstream...), more...)
	rng := rand.New(rand.NewSource(1))
	for i := 0; i < n; i++ {
		cases = append(cases, randomCase(rng))
	}
	for _, c := range cases {
		input, err := json.Marshal(c)
		if err != nil {
			panic(err)
		}
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(string(input)), strconv.Quote(cache.RgoplsViews(c)))
	}
}

// A judged is a file to read the build constraints of: its language,
// its path, its text, and ports to judge it for besides gopls's own.
type judged struct {
	Lang  string   `json:"lang"`
	Path  string   `json:"path"`
	Text  string   `json:"text"`
	Extra []string `json:"extra"`
}

var (
	headLines = []string{
		"//go:build %s", "// +build %s", "//+build %s", "//go:build %s  ", "\t//go:build %s", "//go:build %s\r", "", "", "package p", "/*", "*/", "/* c */",
		"// c", "import \"C\"", "//go:build", "//go:buildx", "// +build", "// +build %s %s", "// +build %s,%s", "x", " ", "/* //go:build %s", "*/ //go:build %s",
		"//go:build %s // c", "#include \"x.h\"", "TEXT x", "//go:binary-only-package", "// +build\t%s", "//go:build %s\x00", "// +build %s\x00",
	}
	tags = []string{
		"linux", "windows", "darwin", "amd64", "arm64", "cgo", "ignore", "go1.27", "go1.28", "gc", "gccgo", "unix", "android", "ios", "illumos", "solaris", "js", "wasm",
		"amd64.v1", "amd64.v2", "arm64.v8.0", "goexperiment.jsonv2", "goexperiment.none", "!linux", "!cgo", "linux && amd64", "windows || darwin", "(", "!(linux || windows)",
		"plan9", "386", "wasip1", "!!x", "a,b", "",
	}
	judgedPaths = []string{
		"/w/x.go", "/w/x.go", "/w/x.go", "/w/x_windows.go", "/w/x_linux_arm64.go", "/w/x_test.go", "/w/x.s", "/w/x.s", "/w/_x.go", "/w/.x.go", "/w/x.txt", "/w/x.syso",
		"/w/x.c", "/w/x_android.go", "/w/x_arm64_test.go", "/w/linux.go", "/w/a/../x_js.go", "/w/x_illumos.s", "/w/x.S", "/w/x",
	}
	extras = []string{"linux/amd64", "/", "freebsd/riscv64", "linux/", "android/arm64", "ios/arm64", "illumos/amd64", "nonesuch/amd64", "linux/nonesuch"}
)

// constraintSeeds are files whose constraints are read in ways that differ.
var constraintSeeds = []judged{
	{"go", "/w/x.go", "package p\n", nil},
	{"go", "/w/x.go", forWindows, []string{"linux/amd64"}},
	{"go", "/w/x.go", "// +build windows\n// +build amd64\n\npackage p\n", nil},
	{"go", "/w/x.go", "// +build windows\npackage p\n", nil},
	{"go", "/w/x.go", "// +build windows\n//go:build linux\n\npackage p\n", nil},
	{"go", "/w/x.go", "// c\n\n  // +build   plan9  \n\n/* c\n// +build js\n*/\n\npackage p\n// +build linux\n", nil},
	{"go", "/w/x.go", "//go:build linux\n//go:build windows\npackage p\n", nil},
	{"go", "/w/x.go", "/* c */ //go:build windows\n/*\n//go:build linux\n*/ //go:build darwin\npackage p\n", nil},
	{"go", "/w/x.go", "package p\n//go:build windows\n", nil},
	{"go", "/w/x.go", "//go:build (\n\npackage p\n", nil},
	{"go", "/w/x.go", "//go:build windows\x00\n\npackage p\n", nil},
	{"go", "/w/x.go", "// +build !a\x00b\n\npackage p\n", nil},
	{"go", "/w/x.go", "//go:build cgo\n\npackage p\n", []string{"linux/amd64"}},
	{"go", "/w/x.go", "//go:build amd64.v1 && goexperiment.jsonv2 && go1.27 && !go1.28 && gc\n\npackage p\n", []string{"linux/amd64"}},
	{"go", "/w/x.go", "//go:build unix\n\npackage p\n", []string{"android/arm64", "ios/arm64", "illumos/amd64"}},
	{"go", "/w/x.go", "//go:build linux && !android\n\npackage p\n", []string{"android/arm64"}},
	{"go", "/w/x.go", "\xef\xbb\xbf//go:build windows\n\npackage p\n", nil},
	{"go", "/w/x.go", "//go:build windows\r\n\r\npackage p\r\n", nil},
	{"go", "/w/x.go", "", nil},
	{"go", "/w/x.go", "//go:build windows", nil},
	{"go", "/w/x.go", "// +build windows", nil},
	{"go.s", "/w/x.s", "// +build windows\n\nTEXT x\n", nil},
	{"go.s", "/w/x.s", "//go:build windows\nTEXT x\n", nil},
	{"go.s", "/w/x.s", "TEXT x\n", nil},
	{"go.s", "/w/x.go", "// +build windows\n\n", nil},
	{"go", "/w/x.s", forWindows, nil},
	{"go", "/w/x_windows.go", "//go:build linux || windows\n\npackage p\n", nil},
	{"go", "/w/x_linux_arm64.go", "package p\n", []string{"linux/amd64"}},
	{"go", "/w/x_test.go", "package p\n", nil},
	{"go", "/w/_x.go", "package p\n", nil},
	{"go", "/w/.x.go", "package p\n", nil},
	{"go", "/w/x.txt", "package p\n", nil},
	{"go", "/w/x.syso", forWindows, nil},
	{"go", "/w/x.c", forWindows, nil},
	{"go", "/w/x", "package p\n", nil},
	{"go", "/w/a/../x_js.go", "package p\n", nil},
	{"go", "/w/x.go/.", "package p\n", nil},
	{"go", "/w/x.go/", "package p\n", nil},
	{"go", "/w/./x_windows.go/", "package p\n", nil},
	{"go.mod", "/w/x.go", forWindows, nil},
	{"", "/w/x.go", forWindows, nil},
}

// randomJudged makes up the top of a file from lines that count for a
// constraint and lines that end where one may stand.
func randomJudged(rng *rand.Rand) judged {
	var text strings.Builder
	for n := rng.Intn(6); n > 0; n-- {
		line := pick(rng, headLines)
		for strings.Contains(line, "%s") {
			line = strings.Replace(line, "%s", pick(rng, tags), 1)
		}
		text.WriteString(line)
		if n > 1 || rng.Intn(4) > 0 {
			text.WriteByte('\n')
		}
	}
	j := judged{Lang: "go", Path: pick(rng, judgedPaths), Text: text.String()}
	if rng.Intn(4) == 0 {
		j.Lang = "go.s"
	}
	for n := rng.Intn(3); n > 0; n-- {
		j.Extra = append(j.Extra, pick(rng, extras))
	}
	return j
}

// constraints records the seed files and n more: the file as JSON, what
// gopls keeps of it, and the ports it is for.
func constraints(out *bufio.Writer, n int) {
	files := append([]judged{}, constraintSeeds...)
	rng := rand.New(rand.NewSource(2))
	for i := 0; i < n; i++ {
		files = append(files, randomJudged(rng))
	}
	for _, j := range files {
		input, err := json.Marshal(j)
		if err != nil {
			panic(err)
		}
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(string(input)), strconv.Quote(cache.RgoplsConstraint(j.Lang, j.Path, j.Text, j.Extra)))
	}
}
