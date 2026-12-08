// Command gobench times Go's go/format and go/printer on the cases of
// examples/bench.rs and prints the same lines, through the Go twin of the
// stopwatch crate.
//
//	(cd crates/gofmt/tools/gobench && GOTOOLCHAIN=go1.27.0 go run . file.go...)
//
// format/<file> is format.Source: parse, sort the imports, print.
// print/<file> prints a tree that is already parsed with the settings of
// gofmt. The work of both is the bytes of the answer.
//
// grown, which comes first and is printed for the first file alone, is the
// bytes by which the most memory the process has held grew while that file
// was formatted.
package main

import (
	"bytes"
	"fmt"
	"go/format"
	"go/parser"
	"go/printer"
	"go/token"
	"os"
	"path/filepath"
	"runtime"
	"strconv"
	"strings"

	"rgopls.local/stopwatch"
)

// gofmt is the configuration of format.Source. Its last flag is the
// unexported normalizeNumbers of go/printer.
var gofmt = printer.Config{Mode: printer.UseSpaces | printer.TabIndent | 1<<30, Tabwidth: 8}

// peak is the most memory the process has held, in bytes, as Linux
// reports it.
func peak() (int, bool) {
	status, err := os.ReadFile("/proc/self/status")
	if err != nil {
		return 0, false
	}
	for _, line := range strings.Split(string(status), "\n") {
		if rest, ok := strings.CutPrefix(line, "VmHWM:"); ok {
			kilobytes, err := strconv.Atoi(strings.TrimSpace(strings.TrimSuffix(strings.TrimSpace(rest), "kB")))
			return kilobytes * 1024, err == nil
		}
	}
	return 0, false
}

// formatted is the length of what formatting src gives, and 0 where it
// fails.
func formatted(src []byte) int {
	out, err := format.Source(src)
	if err != nil {
		return 0
	}
	return len(out)
}

func grow(src []byte) {
	before, ok := peak()
	work := formatted(src)
	after, also := peak()
	if ok && also {
		bytes := after - before
		fmt.Printf("grown\t%d\t%d\t%d\t%d\n", bytes, bytes, bytes, work)
	}
}

func measure(name string, src []byte) {
	stopwatch.Report("format/"+name, func() int { return formatted(src) })
	fset := token.NewFileSet()
	file, err := parser.ParseFile(fset, "", src, parser.ParseComments|parser.SkipObjectResolution)
	if err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
	stopwatch.Report("print/"+name, func() int {
		var out bytes.Buffer
		if err := gofmt.Fprint(&out, fset, file); err != nil {
			return 0
		}
		return out.Len()
	})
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
