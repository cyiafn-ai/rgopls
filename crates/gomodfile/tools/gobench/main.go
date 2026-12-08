// Command gobench times Go's modfile on the cases of examples/bench.rs and
// prints the same lines, through the Go twin of the stopwatch crate.
//
//	(cd crates/gomodfile/tools/gobench && GOTOOLCHAIN=go1.27.0 go run .)
//
// The last line, retained/huge, is the bytes of heap that the tree of a
// file with 200,000 requirements holds.
//
// The package does not export its syntax-only parser, which is what the
// Rust crate has, so this program reaches it by name.
package main

import (
	"fmt"
	"runtime"
	"strings"
	_ "unsafe"

	"golang.org/x/mod/modfile"
	"rgopls.local/stopwatch"
)

//go:linkname parse golang.org/x/mod/modfile.parse
func parse(file string, data []byte) (*modfile.FileSyntax, error)

// goMod is the file of the same name in examples/bench.rs.
func goMod(requirements int) []byte {
	var text strings.Builder
	text.WriteString("// The module of the benchmark.\nmodule example.com/bench\n\ngo 1.27.0\n\ntoolchain go1.27.0\n\nrequire (\n")
	for index := range requirements {
		if index%8 == 7 {
			fmt.Fprintf(&text, "\t// Group %d.\n", index)
		}
		mark := ""
		if index%2 == 1 {
			mark = " // indirect"
		}
		fmt.Fprintf(&text, "\texample.com/dep%d/pkg v1.%d.0%s\n", index, index, mark)
	}
	text.WriteString(")\n\nreplace (\n")
	for index := range requirements / 10 {
		fmt.Fprintf(&text, "\texample.com/dep%d/pkg => ../dep%d\n", index, index)
	}
	text.WriteString(")\n")
	return []byte(text.String())
}

func lines(file *modfile.FileSyntax) int {
	count := 0
	for _, stmt := range file.Stmt {
		switch x := stmt.(type) {
		case *modfile.Line:
			count++
		case *modfile.LineBlock:
			count += len(x.Line)
		}
	}
	return count
}

func measure(size string, requirements int) {
	text := goMod(requirements)
	file, err := parse("go.mod", text)
	if err != nil {
		panic(err)
	}
	stopwatch.Report("parse/"+size, func() int {
		file, err := parse("go.mod", text)
		if err != nil {
			return 0
		}
		return lines(file)
	})
	stopwatch.Report("format/"+size, func() int { return len(modfile.Format(file)) })
}

// weigh prints how much the heap grows when the tree of a huge file is
// built and kept.
func weigh() {
	text := goMod(200_000)
	var before, after runtime.MemStats
	runtime.GC()
	runtime.ReadMemStats(&before)
	file, err := parse("go.mod", text)
	if err != nil {
		panic(err)
	}
	runtime.GC()
	runtime.ReadMemStats(&after)
	bytes := after.HeapAlloc - before.HeapAlloc
	fmt.Printf("retained/huge\t%d\t%d\t%d\t%d\n", bytes, bytes, bytes, lines(file))
	runtime.KeepAlive(file)
}

func main() {
	measure("small", 24)
	measure("large", 2000)
	weigh()
}
