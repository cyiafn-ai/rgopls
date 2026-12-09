package main

import (
	"go/parser"
	"go/types"
	"strings"

	"rgopls.local/stopwatch"
)

// deep is how deep the last case is nested.
const deep = 1000

// writingExprs writes an expression as an error of the checker shows
// it and prints the length of the text.
func writingExprs() {
	cases := [][2]string{
		{"expr/name", "x"},
		{"expr/call", "f(a, b.c[i], x + y*z, s...)"},
		{"expr/literal", "func(a, b int, c ...string) (n int, err error) { return }"},
		{"expr/type", "map[string][]struct{a, b int; c chan<- func(x T) error}"},
		{"expr/deep", strings.Repeat("(", deep) + "x" + strings.Repeat(")", deep)},
		{"expr/chain", "x" + strings.Repeat(` + "a"`, deep)},
	}
	for _, c := range cases {
		x, err := parser.ParseExpr(c[1])
		if err != nil {
			panic(err)
		}
		stopwatch.Report(c[0], func() int { return len(types.ExprString(x)) })
	}
}
