package main

import (
	"fmt"

	"golang.org/x/tools/gopls/internal/cache"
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

// bench times the choice of the views of each case and prints the lines
// of the stopwatch.
func bench() {
	for _, c := range benchCases() {
		rgoplsstopwatch.Report("views/"+c.name, cache.RgoplsSelecting(c.c))
	}
}
