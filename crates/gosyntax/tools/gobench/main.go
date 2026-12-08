// Command gobench times Go's go/scanner and go/parser on the cases of
// examples/bench.rs and prints the same lines, through the Go twin of the
// stopwatch crate.
//
//	(cd crates/gosyntax/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . file.go...)
//
// scan/<file> reads every token. parse/<file> builds the tree in the mode
// gopls parses in: comments, all errors and no object resolution.
//
// retained/<file> is the bytes of heap that the tree and the line table
// of the file hold once it is parsed. grown, which comes first and is
// printed for the first file alone, is the bytes by which the most memory
// the process has held grew while that file was parsed.
package main

import (
	"fmt"
	"go/ast"
	"go/parser"
	"go/scanner"
	"go/token"
	"os"
	"path/filepath"
	"runtime"

	"rgopls.local/stopwatch"
)

const mode = parser.ParseComments | parser.AllErrors | parser.SkipObjectResolution

func tokens(src []byte) int {
	fset := token.NewFileSet()
	file := fset.AddFile("", fset.Base(), len(src))
	var s scanner.Scanner
	s.Init(file, src, nil, scanner.ScanComments)
	count := 0
	for {
		if _, tok, _ := s.Scan(); tok == token.EOF {
			return count
		}
		count++
	}
}

func parse(src []byte) (*token.FileSet, *ast.File) {
	fset := token.NewFileSet()
	file, _ := parser.ParseFile(fset, "", src, mode)
	return fset, file
}

func identifiers(file *ast.File) int {
	count := 0
	ast.Inspect(file, func(node ast.Node) bool {
		if _, ok := node.(*ast.Ident); ok {
			count++
		}
		return true
	})
	return count
}

func grow(src []byte) {
	before, ok := stopwatch.Memory("VmHWM:")
	_, file := parse(src)
	after, also := stopwatch.Memory("VmHWM:")
	if ok && also {
		stopwatch.Weigh("grown", after-before, identifiers(file))
	}
}

func measure(name string, src []byte) {
	stopwatch.Report("scan/"+name, func() int { return tokens(src) })
	stopwatch.Report("parse/"+name, func() int {
		_, file := parse(src)
		return identifiers(file)
	})
	before := stopwatch.Heap()
	fset, file := parse(src)
	after := stopwatch.Heap()
	stopwatch.Weigh("retained/"+name, after-before, identifiers(file))
	runtime.KeepAlive(fset)
	runtime.KeepAlive(file)
	// The source must outlive the last measurement, or the collector
	// takes it and its bytes are subtracted from what the tree holds.
	runtime.KeepAlive(src)
}

func main() {
	for index, path := range os.Args[1:] {
		src, err := os.ReadFile(path)
		if err != nil {
			fmt.Fprintln(os.Stderr, err)
			os.Exit(1)
		}
		if index == 0 {
			grow(src)
		}
		measure(filepath.Base(path), src)
	}
}
