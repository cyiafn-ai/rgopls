package main

// depQ is a package for others to import: constants, variables, types
// with fields and methods, functions and interfaces, exported and
// not.
const depQ = `package q

const C = 1
const c = 2
const S, F64 = "s", 1.5
const Big = 1 << 100

type N int

const K N = 3

func (N) M() int { return 0 }
func (N) m()     {}

type T struct {
	A int
	b string
	U
}

type U struct {
	f int
	G float64
}

func (*T) P()   {}
func (T) v()    {}
func (U) Um() N { return 0 }

type t int

type I interface {
	M() int
	m()
}

type J interface{ M() int }

type E = T

type Fn func(T) U

type Pub struct {
	A int
	B string
}

var V int
var v string
var W, X = T{}, &T{}
var Err error
var Anon struct{ A int }
var anon struct{ a int }
var Hidden struct{ a int }

func F(x int) (int, error) { return x, nil }
func G(a ...I) T            { return T{} }
func f()                    {}
`

// depR is a second package to import, with names that depQ has too.
const depR = `package r

type T struct{ X, y int }

type U int

func (U) M() int { return 0 }

type I interface{ M() int }

const C = "r"

var V T
var R = 1
`

// depChain imports depR, so that a package that imports it meets types
// of a package it does not import itself.
const depChain = `package q

import "r"

type T struct{ r.T }

var V r.T
var W = r.V
var Q []r.U

func F() r.I { return nil }
`

// depBroken is a package with errors of its own.
const depBroken = `package q

const C = undefined
const D int = "a"

var V = undefined
var W int = "a"

type T struct{ A undefined }

func F(x undefined) undefined

func G() int {}
`

// importedPackages are packages that import others. A source that
// starts with a colon is the path of the package whose files follow,
// for the packages before it to import.
var importedPackages = [][]string{
	// A generic function of another package, as a value, called and where a type is wanted: not built.
	{`package p

import "q"

var a = q.G
`, ":q", `package q

func G[P any](x P) P { return x }
`},
	{`package p

import "q"

var a = q.G(1)
var b = q.H
`, ":q", `package q

func G[P any](x P) P { return x }
func H() {}
`},
	{`package p

import "q"

var a q.G
`, ":q", `package q

func G[P any](x P) P { return x }
`},
	// A package that only imports one with generic functions is checked.
	{`package p

import "q"

var b = q.H
var c int = q.H
`, ":q", `package q

func G[P ~int | ~string](x P) P { return x + x }
func H() {}
`},
	// What a qualified name can be.
	{`package p

import "q"

const k = q.C + q.c
const big = q.Big >> 98
const s = q.S + "a"

var a = q.C + q.c
var b q.T = q.T{A: 1}
var c = q.W.A
var d = q.V
var e, err = q.F(1)
var f = q.G(q.N(1), nil)
var g q.Fn = func(x q.T) q.U { return x.U }
var h = q.K + 1
var i [q.C]int
var j = q.X.P
var l error = q.Err
var m q.E = b
var n = q.F64 * 2
var o = q.Big

func use() {
	q.V = 1
	q.V++
	q.C = 2
	q.F = nil
	q.W.A, q.X.A = 1, 2
	var x q.I = q.K
	_ = x.M()
	x.m()
	_ = q.N.M
	_ = q.N.m
	_ = (*q.T).P
	_ = q.T.P
	_ = q.T.v
}
`, ":q", depQ},
	// What a package does not have or does not export.
	{`package p

import "q"

var a = q.c
var b = q.Missing
var c = q.missing
var d = q.f64
var e = q.ERR
var f q.t
var g q.Nope
var h = q._
var i q._
var j = q.v
var k = q.f()
var l = q.Init
var m = q.fn
`, ":q", depQ},
	// The name of a package where no selector is.
	{`package p

import "q"

var a = q
var b q
var c = q + 1
var d = q()
var e = q{}
var f = &q
var g = (q).C
var h = q.T.A
var i = q.C.x
var j = [q]int{}
var k = [...]q{}
var l = q.q
var m = *q
var n = q == q

func f1() {
	q = 1
	q.T = 1
	q++
	var x q.T
	_ = x.q
}
`, ":q", depQ},
	// The names of imports: given, a dot, the blank name, the name of
	// the package and a name that is not the last part of the path.
	{`package p

import (
	"q"
	r "q"
	. "x/r"
	_ "q"
	other "x/r"
)

var a q.T
var b r.T
var c T
var d other.T
var e = R
var f = other.R + r.C
`, ":q", depQ, ":x/r", depR},
	// Imports that nothing uses.
	{`package p

import (
	"q"
	"x/r"
	. "y/r"
	_ "q"
	other "x/r"
	r2 "x/r"
	r "x/r"
	q2 "q"
	"x/named"
	"missing"
	gone "missing/too"
	. "not/there"
)
`, ":q", depQ, ":x/r", depR, ":y/r", depR, ":x/named", "package other\n"},
	{`package p

import "q"

func f() {
	q := 1
	_ = q
}
`, `package p

import "q"

func g(q struct{ T int }) {
	_ = q.T
}
`, `package p

import . "q"

var x int

func h(T int) { _ = T }
`, `package p

import . "q"

var _ T
`, `package p

import . "q"

var _ = t(0)
`, ":q", depQ},
	// Packages that cannot be imported.
	{`package p

import (
	"missing"
	m2 "missing"
	"a/b/"
	"x/"
	"missing/v2"
	"/"
	"a//"
	. "dot/missing"
)

var a = missing.X
var b missing.T
var c = missing.x
var d = m2.Y(1)
var e = b.F(v2.C)
var f v2.t
var g = x.A + x.b
var h = [missing.N]int{}
var i = missing
var j = b
var k = Anything
`, `package p

import "missing"

var _ = missing.X
`},
	// Paths that are no paths.
	{"package p\n\nimport \"\"\nimport \"a b\"\nimport \"a!b\"\nimport \"a\\x00b\"\nimport `q`\nimport \"a\\tb\"\nimport \"\u00e9\"\n" +
		"import \"a\\ufffdb\"\nimport \"\\x71\"\nimport \"a\\qb\"\nimport \"a\xffb\"\nimport \"a\u00a0b\"\nimport \"a\u200bb\"\nimport ``\nimport `a\nb`\n" +
		"import \"a\\\"b\"\nimport \"a#b\"\nimport \"a$b%c&d'e(f)g*h,i:j;k<l=m>n?o[p\\\\q]r^s{t|u}v`w\"\nimport \"a\u3000b\"\nimport \"\\u0301\"\n" +
		"import \"a\U000e0001b\"\nimport \"a.b/c-d_e+f~g@h\"\n",
		":q", depQ},
	{"package p\n\nimport 'q'\nimport 1\nimport q\nimport\nimport \"q\" \"r\"\nimport . . \"q\"\nimport x.y \"q\"\nimport (\n\t\"q\"\n\tq\n)\nimport \"unterminated\n",
		":q", depQ},
	{"package p\n\nimport \"q", ":q", depQ},
	// The name init, and a package that is named so.
	{`package p

import init "q"
import "named/init"
import "q"

var _ = init.C
var _ = q.C

func init() {}
`, ":q", depQ, ":named/init", "package init\n\nconst C = 1\n"},
	// Packages whose names are no names.
	{`package p

import (
	"blank"
	"none"
	b "blank"
	"broken"
	"q"
	"_"
)

var a = blank.C
var b = none.C
var c = broken.C
`, ":blank", "package _\n\nconst C = 1\n", ":none", ":broken", "package", ":q", "package main\n", ":_", "package x\n"},
	// A name that two imports of a file have.
	{`package p

import "q"
import q "x/r"
import "q"
import (
	a "q"
	a "x/r"
	_ "q"
	_ "x/r"
	. "q"
	. "q"
)

var _ = q.C
var _ = a.C
`, `package p

import q "x/r"

var _ = q.C
`, ":q", depQ, ":x/r", depR},
	// A name that a dot import brings and the file has.
	{`package p

import T "q"
import V "x/r"
import . "q"
import . "x/r"
import R "q"
import I "q"

var _ = T.C
var _ U
var _ = C
`, ":q", depQ, ":x/r", depR},
	// A name that an import and the package both declare.
	{`package p

import "q"
import r "x/r"
import . "y/r"
import _ "q"
import other "q"

var q int

type T int

const R = 1
`, `package p

import x "q"
import . "q"

func r() {}

var other, I, V int

type x struct{}

func F() {}
`, `package p

import "q"

var _ = q.C
`, ":q", depQ, ":x/r", depR, ":y/r", depR},
	// The scope of a file: an import of another file is not seen.
	{`package p

import "q"

var a = q.C
`, `package p

var b = q.C
var c q.T
`, `package p

import . "q"

var d = C
`, `package p

var e = C
`, ":q", depQ},
	// An import after other declarations.
	{`package p

var a = q.C

import "q"

var b = q.C

import . "x/r"

var c = R
`, ":q", depQ, ":x/r", depR},
	// Fields and methods of the types of another package.
	{`package p

import "q"

var t q.T
var p = &t
var n q.N
var i q.I

var (
	a = t.A
	b = t.b
	c = t.B
	d = t.a
	e = t.U
	f = t.G
	g = t.f
	h = t.F
	j = t.P
	k = p.P
	l = t.v
	m = t.V
	o = n.M()
	q1 = n.m
	r = n.Mm
	s = i.M
	u = i.m
	v = t.Um()
	w = t.um
	x = t.UM
	y = q.Anon.A
	z = q.Hidden.a
	aa = q.Hidden.A
	ab = q.W.U.f
	ac = q.X.G
	ad = t.u
	ae = n.x
)
`, ":q", depQ},
	// Literals of the types of another package.
	{`package p

import "q"

var (
	a = q.T{A: 1}
	b = q.T{b: ""}
	c = q.T{B: ""}
	d = q.T{a: 1}
	e = q.T{1, "", q.U{}}
	f = q.U{1, 2}
	g = q.U{G: 1, f: 2}
	h = q.Pub{1, "a"}
	i = q.Pub{A: 1, b: ""}
	j = q.T{U: q.U{G: 1}}
	k = q.T{G: 1}
	l = q.T{f: 1}
	m = q.T{u: q.U{}}
	n = []q.T{{A: 1}, {b: ""}}
	o = map[q.N]q.Pub{q.K: {A: 1}, 3: {}}
	p1 = &q.T{}
	q1 = q.E{A: 1}
	r = q.Fn(nil)
	s = q.N{}
	t = q.T{x: 1}
	u = q.T{1}
	v = q.Pub{1, "a", 3}
	w = q.U{}
	x = q.T{1, "", q.U{1, 2}}
)
`, ":q", depQ},
	// Types of another package in types of this one.
	{`package p

import "q"

type L q.T
type M struct {
	q.T
	b int
}
type O struct {
	*q.T
	q.N
}
type P struct {
	q.T
	T int
}
type Q struct {
	q.U
	q.T
}
type S struct {
	q.t
	q.Missing
	q.C
	q
}
type A = q.T
type B = *q.T
type F func(q.T, ...q.N) (q.U, error)
type X interface {
	q.I
	q.J
}
type Y interface {
	q.I
	m()
	M() int
}
type Z interface {
	q.J
	M() string
}
type H [q.C]q.T
type K map[q.N]chan q.T

var (
	a = M{}.A
	b = M{}.P
	c = L{}.A
	d = L{}.P
	e = M{}.b
	f = O{}.A
	g = O{}.M
	h = P{}.T
	i = Q{}.G
	j = Q{}.Um
	k = M{}.U.G
	l = M{}.f
	m = M{}.v
	n = (&M{}).P
	o = A{}.A
	p1 = B(nil).A
	r = X(nil).M
	s = Y(nil).m
)
`, ":q", depQ},
	// Methods for the types of another package.
	{`package p

import "q"
import . "x/r"

type A = q.T
type B = *q.T
type C q.T
type D = q.N

func (q.T) m1()    {}
func (*q.T) m2()   {}
func (A) m3()      {}
func (*A) m4()     {}
func (B) m5()      {}
func (C) m6()      {}
func (q.N) M()     {}
func (D) m7()      {}
func (T) m8()      {}
func (*U) m9()     {}
func (q.I) m10()   {}
func (q.Missing) m11() {}
func (q.t) m12()   {}
func (q) m13()     {}
func (q.T.A) m14() {}

var _ = C{}.m6
var _ = q.T{}.m1
`, ":q", depQ, ":x/r", depR},
	// A package of one declaration and a name of another package that
	// leads to a second one there.
	{"package p\n\nimport \"q\"\n\nvar x = q.E{}\n", ":q", depQ},
	// A field or a method of another package that is not exported is
	// another name than one of this package.
	{`package p

import "q"

type S q.T

func (S) b()  {}
func (S) A()  {}
func (S) U()  {}
func (*S) f() {}

type E struct {
	q.T
	x int
}

func (E) x() {}
func (E) T() {}
func (E) b() {}

type H q.U

func (H) f() {}
func (H) G() {}

var a = S{}.b
var b = E{}.b
var c = H{}.f
var d int = S{}.A
var e = E{}.A

type F interface {
	q.I
	m()
	M() int
}

type G interface {
	q.I
	m() int
	M() string
}

type impl int

func (impl) m()     {}
func (impl) M() int { return 0 }

var _ F = impl(0)
var _ q.I = F(nil)
var _ = F(nil).m
var _ interface{ m() } = F(nil)
var _ interface{ m() } = q.I(nil)
`, ":q", depQ},
	// Interfaces of another package and their methods that are not
	// exported.
	{`package p

import "q"

type impl int

func (impl) M() int { return 0 }
func (impl) m()     {}

type half int

func (half) M() int { return 0 }

type ptr int

func (*ptr) M() int { return 0 }

type wrong int

func (wrong) M() string { return "" }

type holds struct{ q.N }

type face struct{ q.I }

var (
	a q.I = impl(0)
	b q.J = impl(0)
	c q.I = q.N(0)
	d q.I = half(0)
	e q.J = half(0)
	f q.J = ptr(0)
	g q.J = wrong(0)
	h q.I = holds{}
	i q.I = face{}
	j interface{ m() } = q.N(0)
	k interface{ M() int } = q.N(0)
	l interface {
		M() int
		m()
	} = q.N(0)
	m interface{ q.I } = q.N(0)
	n = c.(impl)
	o = c.(q.N)
	p1 = c.(half)
	q1 = b.(q.I)
	r = c.(interface{ m() })
	s = any(c).(q.I)
	t = c == d
	u = q.I(impl(0))
	v = q.J(c)
	w, ok = b.(q.T)
)

func sw(x q.I) {
	switch y := x.(type) {
	case q.N:
		_ = y.M
	case impl:
	case q.J:
	case *q.T:
	case q.T, half:
	}
}
`, ":q", depQ},
	// Types that are the same but for the package of what is not
	// exported.
	{`package p

import "q"

type O struct {
	A int
	b string
	q.U
}
type Pub struct {
	A int
	B string
}
type u struct {
	f int
	G float64
}

var (
	a = q.T(O{})
	b = O(q.T{})
	c = q.Pub(Pub{})
	d = Pub(q.Pub{})
	e struct{ A int } = q.Anon
	f struct{ a int } = q.Hidden
	g = q.U(u{})
	h = struct {
		A int
		B string
	}(q.Pub{})
	i q.Pub = struct {
		A int
		B string
	}{}
	j = q.Anon == e
	k = q.Hidden == f
	l func(q.T) q.U = q.Fn(nil)
	m q.Fn = func(q.T) q.U { return q.U{} }
	n = [1]q.T{} == [1]q.E{}
	o interface{ M() int } = q.J(nil)
	p1 q.J = interface{ M() int }(nil)
	q1 interface{ m() } = q.I(nil)
	r q.I = interface {
		M() int
		m()
	}(nil)
	s = q.N(1) + 1
	t = q.N(1) + n1
	n1 int
	v = q.K == 3
	w q.N = 1 << q.C
	x = q.N(q.Big)
	y int = q.K
)
`, ":q", depQ},
	// How a message writes the package of a type.
	{`package p

import (
	"q"
	"x/r"
)

var a int = q.T{}
var b q.T = r.T{}
var c r.T = q.T{}
var d q.N = r.U(0)
var e = q.T{} + r.T{}
var f = q.V.x
var g = r.V.x
var h map[q.T]r.T = 1
var i func(q.T) r.T = 1
var j q.I = r.U(0)
`, ":q", depQ, ":x/r", depR},
	// Two packages of one name: both are written by their paths.
	{`package p

import (
	"q"
	other "x/q"
)

var a int = q.T{}
var b q.T = other.T{}
var c other.T = q.T{}
var d = other.V.x
var e = q.W.x
var f map[q.T]other.T = 1
var g = q.Missing
var h = q.c
`, ":q", depQ, ":x/q", "package q\n\ntype T struct{ X int }\n\nvar V T\n"},
	// The package itself has the name of one it imports.
	{`package q

import other "q"

type T int

var a int = other.T{}
var b T = other.T{}
var c other.T = T(0)
`, ":q", depQ},
	// A package that is imported under the name init does not count,
	// and one that could not be imported does.
	{`package p

import (
	init "x/q"
	"q"
	"y/q"
)

var a int = q.T{}
`, ":q", depQ, ":x/q", "package q\n"},
	{`package p

import (
	"q"
	gone "missing/q"
)

var a int = q.T{}
var b = gone.X
`, ":q", depQ},
	// The types of a package that is imported by an import only.
	{`package p

import "q"

var a int = q.V
var b = q.V.X
var c = q.V.y
var d = q.T{}.X
var e = q.F().M()
var f int = q.F()
var g int = q.Q
var h = q.W.x
var i = r.V
`, ":q", depChain, ":r", depR},
	// And with a package of the same name on the way: the path.
	{`package p

import "q"
import r "other/r"

var a int = q.V
var b r.T = q.V
var c int = r.V
`, ":q", depChain, ":r", depR, ":other/r", depR},
	// A package with errors of its own is imported as far as it got.
	{`package p

import "q"

const k = q.C
const l = q.D

var a = q.C
var b = q.D + 1
var c = q.V
var d = q.W
var e q.T
var f = e.A
var g = q.F(1)
var h int = q.G()
var i = q.C + 1
var j [q.C]int
var m = q.V.x
var n string = q.C
var o = q.T{A: 1}
`, ":q", depBroken},
	// Packages that import each other in a row, and one that imports
	// what comes before it.
	{`package p

import "a"

var x int = a.V
var y = a.F()
`, ":a", "package a\n\nimport \"b\"\n\nvar V = b.V\n\nfunc F() b.T { return b.T{} }\n",
		":b", "package b\n\nimport \"c\"\nimport \"a\"\n\ntype T struct{ c.T }\n\nvar V = c.V\nvar W = a.V\n",
		":c", "package c\n\ntype T struct{ X int }\n\nvar V T\n"},
	// The directory of a file is the one of its name where the name
	// of the package stands.
	{"//line x/y.go:10\npackage p\n\nimport \"missing\"\n", "//line /abs/z.go:1\npackage p\n\nimport \"missing\"\n",
		"//line /z.go:1\npackage p\n\nimport \"missing\"\n", "package /*line a\\b.go:1*/ p\n\nimport \"missing\"\n",
		"//line :7\npackage p\n\nimport \"missing\"\n", "package p\n//line later/z.go:1\n\nimport \"missing\"\n",
		"//line ../up.go:2\npackage p\n\nimport \"missing\"\nimport \"missing\"\n", "/*line dir/sub/f.go:1:1*/package p\n\nimport \"missing\"\n"},
	// What a dot import brings is used like the names of the package.
	{`package p

import . "q"

var a = C + c
var b T = T{A: 1, b: ""}
var c1 = W.A
var d N = K
var e I = N(0)
var f1, err = F(1)
var g t
var h = V

func use() {
	V = 1
	C = 2
	var T int
	_ = T
	W.A++
	_ = f
}

func (T) m() {}
func (N) n() {}

type U2 struct{ U }

var _ = U2{}.G
`, ":q", depQ},
	// The order of the values does not wait for another package.
	{`package p

import "q"

var a = b + q.V
var b = f() + q.C
var c = q.G().A + a

func f() int { return q.V + c }
`, ":q", depQ},
	// The Go version of a file and what a package gives.
	{"//go:build go1.99\n\npackage p\n\nimport \"q\"\n\nvar _ = q.C\n", "//go:build go1.21\n\npackage p\n\nimport \"q\"\nimport \"missing\"\n\nvar _ = q.V\n",
		":q", depQ},
	// Each character that no import path has, and some that one has.
	{"package p\n\nimport \"a!b\"\nimport \"a#b\"\nimport \"a$b\"\nimport \"a%b\"\nimport \"a&b\"\nimport \"a'b\"\nimport \"a(b\"\nimport \"a)b\"\nimport \"a*b\"\nimport \"a,b\"\nimport \"a:b\"\nimport \"a;b\"\nimport \"a<b\"\nimport \"a=b\"\nimport \"a>b\"\nimport \"a?b\"\nimport \"a[b\"\nimport \"a]b\"\nimport \"a^b\"\nimport \"a{b\"\nimport \"a|b\"\nimport \"a}b\"\nimport \"a`b\"\nimport \"a\\\\b\"\nimport `a\"b`\nimport \"a\ufffdb\"\nimport \"a+b\"\nimport \"a~b\"\nimport \"a@b\"\nimport \"a\u00e9b\"\n"},
	// Names of another package in other letters: the first exported
	// name in the order of the names is the hint, and a name that is
	// not exported is none.
	{`package p

import "d"

var _ = d.ONLY
var _ = d.Only
var _ = d.only
var _ = d.ab
var _ = d.aB
var _ = d.aa
var _ = d.ZED
var _ = d.zed
var _ = d.zeD
var _ d.t
var _ d.u

var t d.T
var _ = t.abc
var _ = t.aBC
var _ = t.ABC
var _ = t.Abc
var _ = t.ABc
var _ = t.def
var _ = t.dEF
var _ = t.DEF
var _ = t.mno
var _ = t.MNO
var _ = t.mNo
var _ = t.MNo
var _ = t.pqr
var _ = t.PQR
var _ = t.pQR
var _ = d.T{abc: 1}
var _ = d.T{aBC: 1}
var _ = d.T{ABC: 1}
var _ = d.T{Abc: 1}
var _ = d.T{def: 1}
var _ = d.T{DEF: 1}
var _ = d.T{dEF: 1}
`, ":d", `package d

var only int
var Ab, AB, aB, Aa, AA int
var Zed, zeD int

type T struct {
	aBC int
	Def int
}

type U struct{}

func (T) mNo() {}
func (T) Pqr() {}
`},
	// An import after the declarations that use it: the name of a
	// package is in the scope of the file from its start.
	{"package p\n\nvar a = q.C + C\n\nfunc f() int { return q.V + r.V + V }\n\nimport \"q\"\n\nvar b = q.C\n\nimport r \"q\"\nimport . \"q\"\n\nvar c = C\n",
		":q", depQ},
	// A selector that is wanted as a type and is invalid without an
	// error so far: its first name is a variable that waits for itself.
	{"package p\n\ntype Emb struct{ q.T }\n\nvar q q.T\n\nvar r = r.x\n\ntype S struct{ f r.T }\n"},
	// A key of a struct literal that names a method of an embedded
	// struct in other letters: a method of the pointer is no hint, one
	// of the value is.
	{"package p\n\ntype E struct{}\n\nfunc (*E) Error() {}\nfunc (E) Value()  {}\n\ntype U struct {\n\tE\n\ty int\n}\n\nvar _ = U{Error: 1}\nvar _ = U{error: 1}\nvar _ = U{value: 1}\nvar _ = U{Value: 1}\nvar _ = U{Y: 1}\nvar _ = &U{error: 1}\n"},
	// Packages that are not built.
	{"package p\n\nimport \"C\"\n"},
	{"package p\n\nimport `C`\n"},
	{"package p\n\nimport \"q\"\n\nvar _ = q.C\n", ":q", "package q\n\nconst C = 1\n\nfunc f[P any]() {}\n"},
}
