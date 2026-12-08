// Command gobench times Go's modfile on the cases of examples/bench.rs and
// prints the same lines, through the Go twin of the stopwatch crate.
//
//	(cd crates/gomodfile/tools/gobench && GOTOOLCHAIN=go1.27.0 go run .)
//
// The drop, replace and flip cases are the edits gopls makes, each with
// the parse before it and the format after it.
//
// The last two lines are bytes of heap: retained/huge is what the tree of
// a file with 200,000 requirements holds, and retained/rules what a File
// of the same text holds, tree and directives.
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

// tidyWidth is the digits in the number of a requirement of a file whose
// lines are in order: with leading zeros the order of the numbers is the
// order of the bytes.
const tidyWidth = 6

// goMod is the file of the same name in examples/bench.rs.
func goMod(requirements, width int) []byte {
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
		fmt.Fprintf(&text, "\texample.com/dep%0*d/pkg v1.%d.0%s\n", width, index, index, mark)
	}
	text.WriteString(")\n\nreplace (\n")
	for index := range requirements / 10 {
		fmt.Fprintf(&text, "\texample.com/dep%0*d/pkg => ../dep%d\n", width, index, index)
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

// edit times the three edits that gopls makes, each from the bytes of
// the file to the bytes of the edited file. The file is in the order
// that the go command keeps one in.
func edit(size string, requirements int) {
	text := goMod(requirements, tidyWidth)
	middle := fmt.Sprintf("example.com/dep%0*d/pkg", tidyWidth, requirements/2)
	stopwatch.Report("drop/"+size, func() int {
		file, err := modfile.Parse("go.mod", text, nil)
		if err != nil {
			return 0
		}
		file.DropRequire(middle)
		file.Cleanup()
		return len(modfile.Format(file.Syntax))
	})
	replaced := fmt.Sprintf("example.com/dep%0*d/pkg", tidyWidth, requirements/20)
	stopwatch.Report("replace/"+size, func() int {
		file, err := modfile.Parse("go.mod", text, nil)
		if err != nil {
			return 0
		}
		file.AddReplace(replaced, "", "../moved", "")
		file.Cleanup()
		return len(modfile.Format(file.Syntax))
	})
	stopwatch.Report("flip/"+size, func() int {
		file, err := modfile.Parse("go.mod", text, nil)
		if err != nil {
			return 0
		}
		requires := make([]*modfile.Require, 0, len(file.Require))
		for _, r := range file.Require {
			if r.Mod.Path == middle {
				r = &modfile.Require{Mod: r.Mod, Indirect: !r.Indirect}
			}
			requires = append(requires, r)
		}
		file.SetRequire(requires)
		return len(modfile.Format(file.Syntax))
	})
}

func measure(size string, requirements int) {
	text := goMod(requirements, 0)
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
	stopwatch.Report("rules/"+size, func() int {
		file, err := modfile.Parse("go.mod", text, nil)
		if err != nil {
			return 0
		}
		return len(file.Require) + len(file.Replace)
	})
	stopwatch.Report("format/"+size, func() int { return len(modfile.Format(file)) })
}

// heap is the bytes of heap in use after a collection.
func heap() uint64 {
	var stats runtime.MemStats
	runtime.GC()
	runtime.ReadMemStats(&stats)
	return stats.HeapAlloc
}

// weigh prints how much the heap grows when the tree of a huge file is
// built and kept, and then how much more when a File of the same text is.
func weigh() {
	text := goMod(200_000, 0)
	before := heap()
	tree, err := parse("go.mod", text)
	if err != nil {
		panic(err)
	}
	between := heap()
	file, err := modfile.Parse("go.mod", text, nil)
	if err != nil {
		panic(err)
	}
	after := heap()
	bytes := between - before
	fmt.Printf("retained/huge\t%d\t%d\t%d\t%d\n", bytes, bytes, bytes, lines(tree))
	bytes = after - between
	fmt.Printf("retained/rules\t%d\t%d\t%d\t%d\n", bytes, bytes, bytes, len(file.Require)+len(file.Replace))
	runtime.KeepAlive(tree)
	runtime.KeepAlive(file)
	// The text must outlive the last measurement, or the collector takes
	// it and its bytes are subtracted from what the trees hold.
	runtime.KeepAlive(text)
}

func main() {
	measure("small", 24)
	measure("large", 2000)
	edit("small", 24)
	edit("large", 2000)
	weigh()
}
