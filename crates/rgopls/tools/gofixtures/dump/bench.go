package main

import (
	"context"
	"encoding/binary"
	"fmt"
	"os"
	"path/filepath"
	"strings"

	"golang.org/x/tools/go/packages"
	"golang.org/x/tools/gopls/internal/cache"
	"golang.org/x/tools/gopls/internal/cache/metadata"
	"golang.org/x/tools/gopls/internal/file"
	"golang.org/x/tools/gopls/internal/golang"
	"golang.org/x/tools/gopls/rgoplsstopwatch"
)

// benchCase is a workspace whose views are chosen again and again.
type benchCase struct {
	name string
	c    cache.RgoplsCase
}

// timedCase is a case with the files of files under /w, one folder at /w
// and the named files open as Go files.
func timedCase(name string, files map[string]string, names ...string) benchCase {
	c := cache.RgoplsCase{Files: tree(files), Folders: []cache.RgoplsFolder{within(".")}, Open: uris(names...)}
	for _, name := range names {
		c.Overlays = append(c.Overlays, open(name, "go", files[name]))
	}
	return benchCase{name, c}
}

// benchCases are the cases of examples/views.rs, with the same names.
func benchCases() []benchCase {
	inModule := map[string]string{"go.mod": modA}
	var fifty []string
	for i := range 50 {
		name := fmt.Sprintf("internal/pkg%d/sub/file%d.go", i%10, i)
		inModule[name] = "// Copyright\n\n//go:build linux || darwin\n\npackage sub\n\nimport \"fmt\"\n\nfunc F() { fmt.Println() }\n"
		fifty = append(fifty, name)
	}
	return []benchCase{
		timedCase("work", map[string]string{
			"go.work": "go 1.18\nuse (\n\t./a\n\t./b\n)\n", "a/go.mod": modA, "a/a.go": "package a",
			"b/go.work": "go 1.18\nuse (\n\t.\n)\n", "b/go.mod": modB, "b/b.go": "package b",
			"b/c/go.mod": "module golang.org/c\ngo 1.18\n", "b/c/c.go": "package c",
		}, "a/a.go", "b/b.go", "b/c/c.go"),
		timedCase("module50", inModule, fifty...),
		timedCase("ports", map[string]string{
			"go.mod": modA, "a.go": "package a\n", "w.go": "//go:build windows\n\npackage a\n",
			"p.go": "//go:build plan9 && arm\n\npackage a\n", "n.go": "//go:build ignore\n\npackage a\n",
		}, "a.go", "w.go", "p.go", "n.go"),
	}
}

// benchListing is what go list prints for count packages of one
// module: package i has five files and imports the eight packages
// before it. It is the listing of examples/load.rs.
func benchListing(count int) string {
	const files = `"f0.go","f1.go","f2.go","f3.go","f4.go"`
	const module = `{"Path":"m","Main":true,"Dir":"/w","GoMod":"/w/go.mod","GoVersion":"1.27"}`
	var b strings.Builder
	for i := range count {
		var imports []string
		for to := max(i-8, 0); to < i; to++ {
			imports = append(imports, fmt.Sprintf(`"m/p%d"`, to))
		}
		fmt.Fprintf(&b, `{"ImportPath":"m/p%d","Dir":"/w/p%d","Name":"p%d","GoFiles":[%s],"CompiledGoFiles":[%s],"Imports":[%s],"Module":%s}`+"\n",
			i, i, i, files, files, strings.Join(imports, ","), module)
	}
	return b.String()
}

// benchGraph times what gopls makes of the packages of a load: under
// graph the packages of the graph and a graph of them, under regraph
// that graph again when its last package comes anew, and under
// workspace the choice of the workspace packages of the graph in a
// view of the module of the packages with three files open.
func benchGraph(pkgs []*packages.Package) {
	filter := cache.RgoplsFilter("/w", "/cache/mod", nil)
	build := func() map[metadata.PackageID]*metadata.Package {
		return cache.RgoplsBuild(pkgs, "/tmp", false, nil, filter).Updates
	}
	rgoplsstopwatch.Report(fmt.Sprintf("graph/%d", len(pkgs)), func() int {
		return len((&metadata.Graph{}).Update(build()).Packages)
	})
	whole := (&metadata.Graph{}).Update(build())
	last := metadata.PackageID("")
	for id := range whole.Packages {
		last = max(last, id)
	}
	one := map[metadata.PackageID]*metadata.Package{last: build()[last]}
	rgoplsstopwatch.Report(fmt.Sprintf("regraph/%d", len(pkgs)), func() int {
		return len(whole.Update(one).Packages)
	})
	choose := cache.RgoplsWorkspace(cache.RgoplsView{
		Dir: "/w", GoModCache: "/cache/mod", Type: "GoMod", ModFiles: []string{"/w/go.mod"},
		Open: []string{"/w/p1/f0.go", "/w/p7/f1.go", "/x/y.go"},
	})
	rgoplsstopwatch.Report(fmt.Sprintf("workspace/%d", len(pkgs)), func() int {
		return choose(whole).Len()
	})
}

// benchLoad times packages.Load, as gopls calls it, against a go
// command that prints a listing of count packages, and then what
// gopls makes of the packages.
func benchLoad(home string, count int) {
	file := filepath.Join(home, fmt.Sprintf("listing%d", count))
	must(os.WriteFile(file, []byte(benchListing(count)), 0o644))
	script := "#!/bin/sh\ncase \"$*\" in\n*ReleaseTags*) echo '[go1.1 go1.27]' ;;\n" +
		"*GOARCH*) echo 'amd64 gc' ;;\n*) exec /bin/cat " + file + " ;;\nesac\n"
	must(os.WriteFile(filepath.Join(home, "go.new"), []byte(script), 0o755))
	must(os.Rename(filepath.Join(home, "go.new"), filepath.Join(home, "go")))
	cfg := loadConfig("/tmp", []string{"PATH=" + home})
	rgoplsstopwatch.Report(fmt.Sprintf("load/%d", count), func() int {
		pkgs, err := packages.Load(cfg, "./...")
		must(err)
		reached := 0
		packages.Visit(pkgs, nil, func(*packages.Package) { reached++ })
		return reached
	})
	if count > 0 {
		pkgs, err := packages.Load(cfg, "./...")
		must(err)
		benchGraph(pkgs)
	}
}

// benchText is a Go file of count functions, the one of
// examples/folding.rs.
func benchText(count int) string {
	var b strings.Builder
	b.WriteString("package p\n\nimport (\n\t\"fmt\"\n\t\"os\"\n)\n")
	for i := range count {
		fmt.Fprintf(&b, "\n// F%[1]d does a thing.\n// It has two lines of comment.\n"+
			"func F%[1]d(a int, b string) (int, error) {\n\tif a > %[1]d {\n"+
			"\t\treturn fmt.Fprintf(os.Stdout, `%%d\n%%s`, a, b)\n\t}\n\tswitch b {\n"+
			"\tcase \"x\":\n\t\treturn 0, nil\n\tdefault:\n\t\tv := []int{\n\t\t\t1,\n"+
			"\t\t\t2,\n\t\t}\n\t\treturn len(v), nil\n\t}\n}\n", i)
	}
	return b.String()
}

// A benchFile is a file that gopls has not parsed whenever its number
// changes: the number is its hash, which is what gopls knows a text by.
type benchFile struct {
	foldedText
	number uint64
}

func (f benchFile) Identity() file.Identity {
	var hash file.Hash
	binary.LittleEndian.PutUint64(hash[:], f.number)
	return file.Identity{URI: f.uri, Hash: hash}
}

// benchFolding times golang.FoldingRange on the files of
// examples/folding.rs: under fold/parse with a file that gopls has not
// parsed, and under fold with one that it has.
func benchFolding() {
	ctx := context.Background()
	for _, count := range []int{100, 2000} {
		snapshot := cache.RgoplsParsing()
		text := benchFile{foldedText: foldedText{uri: "file:///f/folded.go", src: []byte(benchText(count))}}
		fold := func() int {
			ranges, err := golang.FoldingRange(ctx, snapshot, text, false)
			must(err)
			return len(ranges)
		}
		rgoplsstopwatch.Report(fmt.Sprintf("fold/parse/%d", count), func() int {
			text.number++
			return fold()
		})
		rgoplsstopwatch.Report(fmt.Sprintf("fold/%d", count), fold)
	}
}

// bench times the choice of the views of each case, a load of
// packages and the folding ranges of a file, and prints the lines of
// the stopwatch.
func bench() {
	for _, c := range benchCases() {
		rgoplsstopwatch.Report("views/"+c.name, cache.RgoplsSelecting(c.c))
	}
	home, err := os.MkdirTemp("", "rgopls-loadbench")
	must(err)
	defer os.RemoveAll(home)
	// The process looks for the go command in its own PATH.
	must(os.Setenv("PATH", home))
	for _, count := range []int{0, 200} {
		benchLoad(home, count)
	}
	benchFolding()
}
