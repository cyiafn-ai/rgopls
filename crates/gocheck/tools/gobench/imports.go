package main

import (
	"fmt"
	"go/token"
	"go/types"
	"strings"

	"rgopls.local/stopwatch"
)

// exporting is a file of package q with n groups of five declarations
// for another package to use: a constant, a struct type, a method of
// it, a function and a variable, behind one interface.
func exporting(n int) string {
	var src strings.Builder
	src.WriteString("package q\n\ntype I interface{ M() int }\n")
	for at := range n {
		fmt.Fprintf(&src, "const C%d = %d\n", at, at)
		fmt.Fprintf(&src, "type T%d struct{ A, b int }\n", at)
		fmt.Fprintf(&src, "func (T%d) M() int { return %d }\n", at, at)
		fmt.Fprintf(&src, "func F%d(x int) int { return x + C%d }\n", at, at)
		fmt.Fprintf(&src, "var V%d T%d\n", at, at)
	}
	return src.String()
}

// importing is a file of n declarations of eight kinds that use what
// the package of exporting declares: a variable with a constant of it
// in its value, one of a type of it, a literal of that type, a field
// and a method of the two before, a function over its types, a call
// of a function of it, a variable of its interface and a struct that
// embeds a type of it.
func importing(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\nimport \"q\"\n\n")
	for at := range n {
		of := at / 8
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "var a%d = q.C%d + %d\n", at, of, at)
		case 1:
			fmt.Fprintf(&src, "var b%d q.T%d\n", at, of)
		case 2:
			fmt.Fprintf(&src, "var c%d = q.T%d{A: %d}\n", at, of, at)
		case 3:
			fmt.Fprintf(&src, "var d%d = c%d.A + b%d.M()\n", at, at-1, at-2)
		case 4:
			fmt.Fprintf(&src, "func f%d(x q.T%d) q.I { return x }\n", at, of)
		case 5:
			fmt.Fprintf(&src, "var e%d = q.F%d(a%d)\n", at, of, at-5)
		case 6:
			fmt.Fprintf(&src, "var g%d q.I = q.V%d\n", at, of)
		default:
			fmt.Fprintf(&src, "type S%d struct {\n\tq.T%d\n\tn int\n}\n", at, of)
		}
	}
	return src.String()
}

// known is the importer of the one package q.
type known struct{ q *types.Package }

func (k known) Import(path string) (*types.Package, error) {
	if path != "q" {
		return nil, fmt.Errorf("no package %s", path)
	}
	return k.q, nil
}

// timedImporting times the check of the package of dep at the path q
// and then of the package of text, which imports it, and prints the
// line of the case name. The work is the errors of both plus the names
// of both.
func timedImporting(name, dep, text string) {
	fset := token.NewFileSet()
	q, p := parseInto(fset, []string{dep}), parseInto(fset, []string{text})
	stopwatch.Report(name, func() int {
		checked, _, exported := q.checkAt("q", nil)
		_, _, work := p.checkAt("p", known{checked})
		return exported + work
	})
}
