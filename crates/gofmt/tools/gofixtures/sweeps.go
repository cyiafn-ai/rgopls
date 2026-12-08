package main

import (
	"fmt"
	"maps"
	"slices"
	"strings"
)

// sweeps are files that walk a size across a limit of the printer, one
// declaration for each size: the body of a function that goes on the
// line of its header up to 100 columns, the one field of a struct or an
// interface that stays on one line up to 30, and the elements of a
// list, which stop lining up where one is 2.5 times longer or shorter
// than the mean of those before it and they are not both under 40.
// Random texts rarely stand on such a limit.
func sweeps() []string {
	name := func(n int) string { return strings.Repeat("a", n) }
	var texts []string
	// file adds a file of declarations: each format with a name of
	// every length around the one where gofmt changes its layout.
	file := func(formats map[string]int) {
		var text strings.Builder
		text.WriteString("package p\n")
		for _, format := range slices.Sorted(maps.Keys(formats)) {
			for n := formats[format] - 4; n < formats[format]+4; n++ {
				text.WriteString("\n" + strings.ReplaceAll(format, "NAME", name(n)) + "\n")
			}
		}
		texts = append(texts, text.String())
	}
	// Bodies on one line: statements and comments.
	file(map[string]int{
		"func f() { return NAME }":                           85,
		"func f() { NAME(); b() }":                           85,
		"func (r R) f() (x, y int) { NAME() }":               73,
		"var _ = func() { return NAME }":                     88,
		"var _ = f(func() { return NAME })":                  88,
		"func f() { /* c */ return NAME }":                   78,
		"func f() { return NAME /* c */ }":                   78,
		"func NAME() {}":                                     93,
		"func NAME() { /* c */ }":                            86,
		"func f() { var x int /* NAME */; y() }":             72,
		"func f() { _ = struct{ x int /* NAME */ }{}; y() }": 60,
	})
	// The number of statements, and what does not fit a line.
	texts = append(texts, `package p

func f() { a(); b(); c(); d() }
func f() { a(); b(); c(); d(); e() }
func f() { a(); b(); c(); d(); e(); f() }
func f() { L: }
func f() { L: for { break L } }
func f() { if a { b() } }
func f() { a() // c
}
func f(
) { a() }
func f() { a()
}
func f() { go func() { a() }(); defer func() { b() }() }
`)
	// One field on one line.
	file(map[string]int{
		"type T struct{ a NAME }":                         30,
		"type T struct{ NAME }":                           31,
		"type T struct{ a, b NAME }":                      30,
		"type T interface{ NAME }":                        31,
		"type T interface{ m(NAME) }":                     24,
		"var _ struct{ a NAME }":                          30,
		"func f(x struct{ a NAME }) interface{ m(NAME) }": 24,
	})
	texts = append(texts, `package p

type T struct{ a int "tag" }
type T struct{ a int /* c */ }
type T struct{ a int; b int }
type T struct{}
type T struct{ /* c */ }
type T interface{ m() /* c */ }
type T interface{ m(); n() }
type T interface{}
type T interface{ ~int | ~string }
type T struct{ a int
}
type T interface{ m()
}
`)
	// Lists: an element of each size after one of each other size, as
	// elements and as keys, with comments that show what lines up.
	for _, format := range []string{"\t\"%s\", // c\n", "\t\"%s\": 1, // c\n"} {
		var text strings.Builder
		text.WriteString("package p\n")
		for _, first := range []int{39, 40, 41, 42} {
			for _, second := range []int{3, 15, 16, 17, 40, 41, 97, 98, 99, 100, 101, 102, 103, 104, 105, 106} {
				text.WriteString("\nvar _ = T{\n")
				for _, size := range []int{first, second, 9} {
					// The quotes count.
					fmt.Fprintf(&text, format, name(size-2))
				}
				text.WriteString("}\n")
			}
		}
		texts = append(texts, text.String())
	}
	return texts
}
