package main

import (
	"bufio"
	"fmt"
	"slices"
	"strings"

	"golang.org/x/tools/internal/stdlib"
)

// writeStdlib writes x/tools' manifest of the standard library: a line
// for each symbol of each package, in the order of the paths, with its
// kind letter and the minor version of Go 1 that brought it, 0 for
// Go 1.0, then for a function its signature, and a line of the path
// alone for a package without symbols.
func writeStdlib(out *bufio.Writer) {
	letters := map[stdlib.Kind]string{
		stdlib.Const: "C", stdlib.Field: "F", stdlib.Func: "f",
		stdlib.Method: "M", stdlib.Type: "T", stdlib.Var: "V",
	}
	paths := make([]string, 0, len(stdlib.PackageSymbols))
	for path := range stdlib.PackageSymbols {
		paths = append(paths, path)
	}
	slices.Sort(paths)
	for _, path := range paths {
		symbols := stdlib.PackageSymbols[path]
		if len(symbols) == 0 {
			fmt.Fprintln(out, path)
		}
		for _, sym := range symbols {
			minor := strings.TrimPrefix(sym.Version.String(), "go1.")
			fmt.Fprintf(out, "%s\t%s\t%s\t%s", path, sym.Name, letters[sym.Kind], minor)
			if sym.Kind == stdlib.Func {
				fmt.Fprintf(out, "\t%s", sym.Signature)
			}
			fmt.Fprintln(out)
		}
	}
}
