package main

// written are texts for what the tests of Go do not reach: each was the
// shortest text on which a deliberate mistake in the port showed.
var written = []string{
	"package p\n",
	"//go:build a b\n\npackage p\n",
	"//go:build a &&\n\npackage p\n",
	// An operator that would join the unary operator after it, in the
	// right operand of an operator of a lower precedence, at two depths.
	`package p

var _ = x[a+b / *c]
var _ = x[a+b & &c]
var _ = x[a+b & ^c]
var _ = x[a==b + +c]
var _ = x[a==b - -c]
var _ = x[a+b*c]
var _ = x[a*b+c*d]
var _ = a+b / *c
var _ = a*b - -c*d
var _ = f(a*b - -c*d, a / *b + c)
var _ = x[a / *b * c]
var _ = x[a * b / *c + d]
var _ = x[a / *b + c - d]
var _ = x[a + b - c / *d]
var _ = a + b*c + d/e - f
var _ = a<<b + c>>d | e&^f
var _ = -a + -b*-c - *d**e
`,
	// The results of a return statement on several lines.
	`package p

func f() {
	return a,
		b
}

func f() {
	return T{
		1,
	}, T{
		2,
	}
}

func f() {
	return &T{
		1,
	}, (&T{
		2,
	})
}

func f() {
	return -g(
		1,
	), -g(
		2,
	)
}

func f() {
	return g(
		1,
	), T{
		2,
	}
}

func f() {
	return g(
		1,
	), g(
		2,
	)
}

func f() {
	return g(
		1,
	)
}

func f() {
	return a, g(
		1,
	), b
}

func f() {
	return a, b,
		c
}
`,
	// A comment between two semicolons is the comment of the
	// declaration before it, and no body with one goes on one line.
	`package p

func f() { var x int; /* c */; y() }
func f() { type T int; /* c */; y() }
func f() { const c = 1; /* c */; y() }
func f() { var x, y = 1, 2; /* c */; y() }
func f() { var x int /* c */; y() }
func f() { var x int; /* c */ y() }
func f() { x(); /* c */; y() }
func f() { type T int /* c */
}
func f() {
	var y = func() { var x int /* c */; y() }
	var z = T{ func() { var x int; /* c */; y() }, 1}
	var _ = T{ struct{ x int; /* c */; y int }{}, 1}
	var _ = T{
		func() { var ( x int; /* c */; y int ) }: 1,
		a: 2,
	}
}
`,
	// Import blocks: a comment at the start of a line, comments before
	// and after a path, on a line of their own and at the end, several
	// specs on a line, duplicates, and two runs.
	`package p

import (
/* c */ "b"
"a"
)

import (
	"c"
	"b" // b
	/* a1 */ "a" /* a2 */ // a3
)

import (
	"b"
	/* own line */
	"a"
)

import (
	"b" /* b1 */ /* b2 */
	"a"
	// trailing
)

import ("b"; "a")

import (
	"a"
	"a" // dup with comment
	"a"
	x "a"
	x "a"
)

import (
	"b"
	"a" /*
	*/
	"c"
)

import (
	// lead
	"b"
	"a" // a

	// second run
	"d"
	"c"
	"c"
)
`,
	// Import blocks whose closing parenthesis moves.
	`package p

import (
	"b"
	"a")

import (
	"b"
	"b"
	"a"

)
import (
	"z"
	"y"
	"y"
	"x"
	"x"

	"w"
)
`,
	// The depth that operands, indices and arguments are printed with,
	// comments before a bracket, and a line break after `...`.
	`package p

var _ = f(a+b)[i]
var _ = f(a+b)[i, j]
var _ = f(a+b)[i:j]
var _ = m[a+b, c]
var _ = f(m[a+b, c], 1)
var _ = m[(a+b), c]
var _ = f(m[(a+b), c], 1)
var _ = s /* c */ [1:2]
var _ = s /* c */ [1]
var _ = s /* c */ [T, U]
var _ = f(a+b).(T)
var _ = f(x.(T)[a+b], 1)

func _() {
	f(a..., // x
	) // y
	f(a...,
	) // y
	g(a, // x
		b...,
	) // y
}
`,
	// A return whose results start on the first line of the file.
	`package p; func f() (int, T) { return 1, T{
2,
},
	T{
3,
}
}
`,
	`package p; func f() (int, T) { return 1,
	T{
2,
}
}
`,
	`package p; func f() (int, int) { return 1,
	2 }
`,
	// Comments before a colon, an arrow and after a closing brace, and
	// the depth of the operands of statements.
	`package p

var _ = T{
	a /* c */ : 1,
	b: 2,
}
var _ = T{a /* c */ : 1}
var _ chan /* c */ <- int
var _ chan/* c */<- int
var x struct{a int}/* c */ = y
var x struct{a int} /* c */ = y
var x interface{m()}/* c */ = y
var _ = /* c */ func() {}

func _() {
	a + b++
	f(a+b)[i]++
	a, b = (c+d), e
	a, b = c+d, e
	a = (c+d)
	x <- a+b
	a+b <- x
}
`,
	// Trees with syntax errors: an else without a block, and what is no
	// declaration, no statement and no expression.
	"package p\n\nfunc f() {\n\tif a {\n\t} else b()\n\tc()\n}\n",
	"package p\n\nfunc f() { if a { } else b() }\n",
	"package p\n\nfoo bar\n\nvar x int\n",
	"package p\n\nvar x = \n\nfunc f() {\n\tx := )\n\t]\n\ty()\n}\n",
	"package p\n\nfunc f() {\n\tgo x\n\tdefer\n\tvar y [\n}\n",
	"package p\n\ntype T struct {\n\ta int\n\t)\n}\n\nvar _ = f(a, , b)\n",
	"package p\n\nfunc f() {\n\tselect /* c */ {\n",
	"package p\n\nfunc f() {\n\tselect /* c */ {}\n}\n",
	// A list of results whose last one ends before the first one starts.
	"package p\n\nfunc f() {\n\n\treturn x.ReshapeToUint64s(\n// c\n).BitsToInt64,\n()\n\n}\n",
	// Types that hold a function literal with a body on one line, a
	// struct and an interface over several lines, and a comment: with
	// an empty file set no node has a line.
	"package p\n\nfunc f() ([unsafe.Sizeof(func() { g() })]byte, struct {\n\ta int // c\n\n\tb, c string\n}, interface {\n\tm()\n\n\tn(x int) (y int)\n}, func(\n\ta int,\n) (\n\tb int,\n), map[k]struct{}, <-chan /* c */ int) {\n\treturn\n}\n",
	// A struct with one field, whose type is short only when it is
	// measured without lines too.
	"package p\n\nfunc f() struct {\n\ta struct {\n\t\tx int\n\t}\n} {\n\treturn\n}\n",
}
