package main

import (
	"bufio"
	"fmt"
	"math/rand"
	"strconv"
	"strings"

	"golang.org/x/tools/gopls/internal/golang"
	"golang.org/x/tools/internal/imports"
)

// importFixed is what gopls's ComputeImportFixEdits answers for the
// import of path under name added to src, as completion asks it: each
// edit as its range and its quoted text, a line each, or the error.
func importFixed(name, path, src string) string {
	edits, err := golang.ComputeImportFixEdits("", []byte(src), &imports.ImportFix{
		StmtInfo:  imports.ImportInfo{ImportPath: path, Name: name},
		IdentName: name,
		FixType:   imports.AddImport,
	})
	if err != nil {
		return "error: " + err.Error()
	}
	var b strings.Builder
	for _, edit := range edits {
		r := edit.Range
		fmt.Fprintf(&b, "%d:%d-%d:%d %s\n", r.Start.Line, r.Start.Character, r.End.Line, r.End.Character, strconv.Quote(edit.NewText))
	}
	return b.String()
}

// importFixSeeds are files whose imports an added import meets in each
// shape: none, one, a block, runs of a block, two declarations, a cgo
// import, comments on the package line, after specs and between them,
// groups of the standard library and of other modules, a duplicate,
// declarations after the imports and a file the parser fails on.
var importFixSeeds = []string{
	"package p\n",
	"package p",
	"package p // c\n\nfunc f() {}\n",
	"// Doc.\npackage p\n\nvar x = 1\n",
	"package p\n\nimport \"fmt\"\n",
	"package p\n\nimport \"fmt\"\n\nfunc f() { fmt.Println() }\n",
	"package p\n\nimport (\n\t\"fmt\"\n\t\"os\"\n)\n",
	"package p\n\nimport (\n\t\"fmt\"\n\n\t\"example.com/a\"\n)\n",
	"package p\n\nimport (\n\t\"os\" // os\n\t\"fmt\"\n)\n",
	"package p\n\nimport \"fmt\"\nimport \"os\"\n",
	"package p\n\n// #include <x.h>\nimport \"C\"\n\nimport \"fmt\"\n",
	"package p\n\nimport \"C\"\n",
	"package p\n\nimport ()\n",
	"package p\n\nimport (\n\t\"fmt\"\n\t\"fmt\"\n)\n",
	"package p\n\nimport (\n\t// first\n\t\"fmt\"\n\n\t// second\n\t\"strings\"\n)\n",
	"package p; import \"fmt\"; func f() {}",
	"package p\n\nimport x \"fmt\"\nimport . \"os\"\nimport _ \"embed\"\n",
	"package p\n\nfunc",
	"pakage p\n",
	"",
}

var importFixPaths = []string{
	"fmt", "os", "strings", "bytes", "net/http", "net/url", "embed", "C", "appengine", "appengine/datastore",
	"example.com/a", "example.com/a/b", "example.com/b", "golang.org/x/tools/go/ast/astutil", "a.b/c", "zz",
}

var importFixNames = []string{"", "", "", "", "x", "_", ".", "fmt", "http"}

// importFixFile is a file made at random of the shapes of the seeds.
func importFixFile(rng *rand.Rand) string {
	var b strings.Builder
	if rng.Intn(4) == 0 {
		b.WriteString("// Package p does.\n")
	}
	b.WriteString("package p")
	if rng.Intn(4) == 0 {
		b.WriteString(" // c")
	}
	b.WriteString("\n")
	spec := func() string {
		s := strconv.Quote(pick(rng, importFixPaths))
		if n := pick(rng, importFixNames); n != "" && rng.Intn(2) == 0 {
			s = n + " " + s
		}
		if rng.Intn(5) == 0 {
			s += " // " + pick(rng, []string{"why", "a", "z"})
		}
		return s
	}
	for range rng.Intn(4) {
		b.WriteString(pick(rng, []string{"\n", "\n", "", "\n\n"}))
		if rng.Intn(6) == 0 {
			b.WriteString("// Doc.\n")
		}
		if rng.Intn(3) == 0 {
			b.WriteString("import " + spec() + "\n")
			continue
		}
		b.WriteString("import (")
		if rng.Intn(8) == 0 {
			b.WriteString(")\n")
			continue
		}
		b.WriteString("\n")
		for range 1 + rng.Intn(4) {
			if rng.Intn(4) == 0 {
				b.WriteString("\n")
			}
			if rng.Intn(6) == 0 {
				b.WriteString("\t// above\n")
			}
			b.WriteString("\t" + spec() + "\n")
		}
		b.WriteString(")\n")
	}
	if rng.Intn(2) == 0 {
		b.WriteString(pick(rng, []string{"\nfunc f() {}\n", "\nvar x = 1\n", "\n// T is.\ntype T int\n", "\nconst c = 1", "\nfunc"}))
	}
	text := b.String()
	if rng.Intn(10) == 0 && len(text) > 0 {
		at := rng.Intn(len(text))
		text = text[:at] + text[at+1:]
	}
	return text
}

// recordImportFixes writes a record for each seed with each fix of a
// list, and for n files made at random with a fix at random: the fix
// and the file, and gopls's edits.
func recordImportFixes(out *bufio.Writer, n int) {
	record := func(name, path, src string) {
		input := name + " " + path + "\n" + src
		fmt.Fprintf(out, "%s\t%s\n", strconv.Quote(input), strconv.Quote(importFixed(name, path, src)))
	}
	fixes := [][2]string{{"", "strings"}, {"", "example.com/z"}, {"y", "fmt"}, {"", "fmt"}, {"", "appengine"}, {"_", "embed"}}
	for _, seed := range importFixSeeds {
		for _, fix := range fixes {
			record(fix[0], fix[1], seed)
		}
	}
	rng := rand.New(rand.NewSource(29))
	for range n {
		record(pick(rng, importFixNames), pick(rng, importFixPaths), importFixFile(rng))
	}
}
