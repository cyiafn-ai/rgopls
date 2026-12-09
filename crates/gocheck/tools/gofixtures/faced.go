package main

import (
	"fmt"
	"strings"
)

// faces are declarations of one file of package p that write
// interface types.
var faces = []string{
	`type I interface{}
var a I
var b interface{}
var c any = a
var d = a == b
var e I = 1
var f = interface{}(1) == any("x")`,
	`type I interface {
	m()
	n(x int) string
	o(I) (I, error)
}
var a I
var b interface{ m() } = a
var c I = b
var d = a == b
var e = I(b)
var f = interface{ n(int) string }(a)`,
	`type I interface {
	m()
	m()
	n()
	m(int)
	n()
}
var a I`,
	`type I interface {
	_()
	m()
	_(int)
}
var a I
var b interface{ _() }
var c = a == b`,
	`type I interface{ m() }
type J interface{ n() }
type K interface {
	I
	J
	o()
}
var a K
var b I = a
var c J = a
var d K = b
var e interface{ m(); n(); o() } = a
var f K = e`,
	`type I interface{ m() }
type J interface {
	I
	m()
}
type K interface {
	m()
	I
}
type L interface {
	I
	I
}
var a J
var b K
var c L`,
	`type I interface{ m() }
type J interface{ m(int) }
type K interface {
	I
	J
}
type L interface {
	J
	I
	m() string
}
var a K
var b L
var c I = a
var d J = a`,
	`type I interface{ m() }
type J interface{ I }
type K interface{ I }
type L interface {
	J
	K
}
var a L
var b I = a`,
	`type I interface {
	error
	any
	comparable
}
var a I
type J interface{ error; Error() string }
type K interface{ error; Error() }
var b J
var c K
var d error = b
var e error = c`,
	`type T int
type S struct{ x int }
type I interface{ T }
type J interface{ S; *T; []int; int }
type K interface{ x; m() }
type L interface{ int; string }
var a I
var b J
var c K
var d L`,
	`type I interface{ int | string }
type J interface{ ~int | ~string | float64 }
type K interface{ I; J }
type L interface{ I | J }
type M interface{ ~int }
var a I
var b = I(1)
var c interface{ int | string }`,
	`type T int
type U string
type I interface{ m() }
type C = comparable
type E interface {
	~int | T | ~T | U | ~U | I | ~I | comparable | C | error
	int | int
	~string | string | ~U
	[]int | ~[]int | struct{} | interface{ comparable }
}`,
	`type I interface{ m() }
type F interface {
	I
	interface{ I; n() }
	x()
}
type G interface { F; x(); n(int) }
var a F
var b G
var c F = b
var d G = a`,
	`type H interface { J; a() }
type J interface { H; b() }
var k H
var l J = k
var m H = l`,
	`type H interface { J; a() }
type J interface { H; b() }
var k J
var l H = k
var m J = l`,
	`type H interface { J; a() }
type J interface { H; b() }
var k = H(nil) == J(nil)`,
	`type H interface { J; a() }
type J interface { H; b() }
var k = J(H(nil))
var l = H(J(nil))`,
	`type I interface{ I }
var a I`,
	`type I interface{ J }
type J interface{ K }
type K interface{ I; m() }
var a I
var b J = a
var c K = b`,
	`type I interface{ S }
type S struct{ I }
var a S
type J interface{ *J }
type K interface{ []K | int }
type L interface{ ~L }
type M interface{ M | int }`,
	`type I interface{ m() I }
type J interface{ m() J }
var a I
var b J = a
var c I = b
var d = a == b
var e = I(b)`,
	`type I interface{ m(I) }
type J interface{ m(interface{ m(I) }) }
var a I
var b J = a
var c = J(a)`,
	`type A = interface{ m() }
type B = interface{ A; n() }
type C = A
var a A
var b B
var c C = b
var d B = a`,
	`type A = interface{ A }
type B = interface{ m() B }
type C = interface{ D }
type D = interface{ C }
var a A
var b B`,
	`type T (interface{ m() })
type U ((interface{ m(); n() }))
type V = (interface{ m() })
type W *interface{ m() }
type X []interface{ m() }
var a T
var b U
var c V = b
var d T = c`,
	`type T interface{ m() }
type U T
type V U
type W interface{ U; V }
var a W
var b T = a
var c U = b
var d = T(c) == a`,
	`var a interface{ int }
var b interface{ comparable }
var c interface{ ~int | string }
var d interface{ m(); int }
var e interface{ interface{ comparable } }
var f interface{ interface{ int } }
var g []interface{ int }
var h *interface{ comparable }`,
	`type I interface{ int }
type C interface{ comparable }
var a I
var b C
var c struct{ I }
var d func(I) C
var e map[I]C
var f = I(1)
var g = C(1)
var h = any(1) == I(nil)`,
	`type I interface{ m() }
var a I = 1
var b I = "x"
var c I = nil
var d I = struct{}{}
var e int = a
var f = I(1)
var g = int(a)
var h = a == 1`,
	`type I interface{ m() }
type J interface{ m(); n() }
type K interface{ m(int) }
type L interface{ M() }
var i I
var j J = i
var k K = i
var l L = i
var m = J(i)
var n = K(i)
var o = i == k
var p = j == i`,
	`type I interface{ m(); n(); o() }
var a interface{ m() }
var b interface{ n(); m() }
var c interface{ m(); n(); o(int) }
var d I = a
var e I = b
var f I = c
var g I = (*int)(nil)
var h I = any(nil)`,
	`type I interface{ String() string }
type J interface{ string() String }
type String string
var a I
var b J
var c I = b
var d J = a
var e interface{ string() } = a
var f interface{ String() } = a`,
	`type I interface{ m() }
var a, b I
var c = a == b
var d = a != nil
var e = a < b
var f = a + b
var g = &a == &b
var h = *&a == b
var i = !a
var j = -a`,
	`type S struct{ x interface{ m() } }
type T struct{ x interface{ m(); m() } }
type U struct{ x interface{ int } }
var a S
var b T
var c = a == a
var d = S(b)
var e = b == T(a)`,
	`type F func(interface{ m() }) interface{ n() }
type G func(x interface{ m(); m() }) (y interface{ int })
var a F
var b G
var c = F(b)
var d = a == nil`,
	`type M map[interface{ m() }]interface{ comparable }
type N map[interface{ int }]int
type O chan interface{ m(); m() }
type P [2]interface{ J }
type J interface{ int | string }
var a M
var b N
var c O
var d P`,
	`type I interface {
	m()
	interface{ n() }
	interface{ interface{ o() } }
	interface{}
}
var a I
var b interface{ m(); n(); o() } = a`,
	`type I interface{ int | string | bool }
type J interface{ I | float64 }
type K interface{ any | int }
type L interface{ interface{} | error }
type M interface{ interface{ m() } | int }
type N interface{ interface{ int } | interface{ string } }
type O interface{ N; ~int }`,
	`type T int
type P *int
type S []int
type I interface{ ~T }
type J interface{ ~P | ~S | ~*int | ~[]int }
type K interface{ ~int | ~T }
type L interface{ ~struct{ x int } | ~func() | ~map[int]int | ~chan int | ~[2]int }
type M interface{ ~any | ~error | ~interface{ m() } }`,
	`type T int
type I interface{ int | T | ~int }
type J interface{ ~int | int }
type K interface{ int | string | int }
type L interface{ T | T }
type M interface{ ~string | string | ~string }
type N interface{ ~T | int }
type O interface{ []int | []int }`,
	`type I interface{ x | int }
type J interface{ int | x }
type K interface{ ~x }
type L interface{ ~x | y | ~z }
type M interface{ nil | int }
type N interface{ ~nil }
type O interface{ 1 | int }
type P interface{ ~1 }`,
	`type I interface{ (int) | (string) }
type J interface{ (int | string) }
type K interface{ ~(int) }
type L interface{ (~int) }
type M interface{ ((int)) }
type N interface{ (interface{ m() }) }
type O interface{ ~(int) | (~string) }`,
	`type I interface{ int | string; m() }
type J interface{ m(); ~int }
type K interface{ I; J }
type L interface{ J; I }
type M interface{ I; m() }
type N interface{ I; m(int) }`,
	`type I interface{ int }
type J interface{ string }
type K interface{ I; J }
type L interface{ ~int; int }
type M interface{ ~int | ~string; int | float64 }
type N interface{ comparable; []int }
type O interface{ []int; comparable }
type P interface{ comparable; int }`,
	`type I interface{ comparable }
type J interface{ I; m() }
type K interface{ J }
type L interface{ K | int }
type M interface{ int | I }
type N interface{ comparable | comparable }
type O interface{ ~comparable }`,
	`type I interface{ m() }
type J interface{ I | I }
type K interface{ I | int | I }
type L interface{ ~I }
type M interface{ error | int }
type N interface{ ~error }
type O interface{ interface{} | interface{} }`,
	`const c = 1
var v int
type I interface{ c }
type J interface{ v }
type K interface{ c | v }
type L interface{ ~c }
type M interface{ len }
type N interface{ iota }
type O interface{ true | false }`,
	`type I interface{ *int | []string | map[int]bool | chan int | func() | struct{ x int } | [2]int }
type J interface{ *I | []I | func(I) }
type K interface{ struct{ I } | int }
var a struct{ x I }`,
	`type I interface{ m() }
type J interface{ I }
var a J
var b I = a
type K interface{ J; J; I }
var c K = b`,
	`type I interface{ m() }
type J interface{ m() }
type K interface{ I; J }
type L interface{ J; I; K }
var a K
var b L = a`,
	`type I interface{ m() }
type J interface{ m() int }
type K interface{ I; J }
var a K
var b I = a
var c J = a
var d K = b`,
	`type I = interface{ m() }
type J = interface{ m() }
type K = interface{ I; J; I }
type L = interface{ m(); I }
var a K
var b L`,
	`type I interface{ m(x int) (y string) }
type J interface{ m(z int) (w string) }
type K interface{ m(int) string }
type L interface{ I; J; K }
var a L
var b I = a`,
	`type I interface{ m(...int) }
type J interface{ m([]int) }
type K interface{ I; J }
var a I
var b J = a`,
	`type I interface{ m(x, x int); n() (y, y int); o(_, _ int) }
type J interface{ m(int, ...int, int) }
type K interface{ m(x int, y) }
var a I`,
	`type I interface{ m() }
var a = interface{ m() }(nil)
var b = interface{ m(); m() }(nil)
var c = (interface{ int })(nil)
var d = interface{ I; n() }(a)
var e = d == a
var f = interface{}(a) == interface{ m() }(nil)`,
	`type I interface{ m() }
type S struct{ I }
type T struct{ *I }
type U struct{ interface{ m() } }
type V struct{ I; J }
type J interface{ int }
var a S
var b T
var c V`,
	`type I interface{ m() }
type P *I
type Q **I
var a P
var b = *a
var c I = *a
var d = **Q(nil)
var e = &b == a`,
	`type I interface{ J }
type J interface{ int | K }
type K interface{ string }
var a I
type L interface{ M | int }
type M interface{ L | string }`,
	`type I interface{ m() T }
type T [2]I
type J interface{ m() U }
type U struct{ J }
type K interface{ V }
type V [1]K
var a T
var b U`,
	`type T interface{ m() }
var a interface{ T; n() }
var b interface{ n(); T } = a
var c T = b
var d interface{ n() } = c`,
	`var a interface{ m() }
var b interface{ m() }
var c = a == b
var d interface{ m(int) } = a
var e interface{ m(); n() } = a
var f interface{} = a
var g interface{ m() } = f`,
	`type I interface{ m() }
const a I = nil
const b interface{} = 1
const c = I(nil)
var d [interface{}(1)]int
var e [I]int`,
	`type T interface{ T2 }
type T2 = interface{ T; m() }
var a T
var b T2 = a`,
	`type T interface{ int | U }
type U = interface{ string | T }
type V interface{ ~V | int }
type W = interface{ W | int }`,
	`type I interface {
	m()
	//line x.go:10
	m()
	J
}
//line y.go:3:4
type J interface{ m(int) }
var a I`,
	`type I interface{ J; K }
type J interface{ m() }
type K interface{ m() }
var a = I(nil) == J(nil)
var b J = K(nil)`,
	`type T int
type I interface{ T; U }
type U string
var a I
var b = I(T(1))
var c interface{ T | U } = a`,
	`type E interface{ error }
type F interface{ E; Error() string }
type G interface{ E; Error() int }
var a E
var b error = a
var c E = b
var d F = b
var e = a == b
var f G`,
	`type I interface{ m() }
type J interface{ I; comparable }
var a J
var b I = a
var c comparable
var d = c == c
var e any = c
var f struct{ comparable }`,
	`type U interface{ m(T); n() }
type T [2 << a]int
var a [0]U`,
	`type U interface{ m(); n(T); o() }
type T [2 << a]int
var a [0]U
var b interface{ m() } = *(*U)(nil)`,
	`type I interface{ m() }
type J interface{ m(int) }
type K interface{ I; J }
var a = (interface{}(K(nil)) == nil) == (interface{ n(); n() }(nil) == nil)`,
	`type I interface{ m() }
type J interface{ m(int) }
type K interface{ I; J }
var a = (interface{}(K(nil)) == nil) == (map[[]int]int(nil) == nil)`,
	`type I interface{ m() }
type J interface{ m(int) }
type K interface{ I; J }
var a = (map[[]int]int(nil) == nil) == (interface{}(K(nil)) == nil)`,
	`type I interface{ m() }
type J interface{ m(int) }
type K interface{ I; J }
var a = (interface{ n(); n() }(nil) == nil) == (interface{}(K(nil)) == nil)`,
	"type I interface{ " + methods(11) + "; m4() }\nvar a I",
	"type I interface{ " + methods(10) + "; m4(); m4() }\nvar a I",
	"type I interface{ m9(int); " + methods(10) + "; m0(int) }\nvar a I",
	"type I interface{ " + methods(12) + " }\nvar a I\nvar b interface{ m3() } = a",
	"type I interface{ " + methods(12) + "; m4() }\nvar a I",
	"type I interface{ " + methods(13) + " }\nvar a I\nvar b interface{ m12(); m0() } = a",
	"type I interface{ " + methods(13) + "; m4() }\nvar a I",
	"type I interface{ " + methods(12) + "; _(); _() }\nvar a I",
	"type I interface{ " + methods(12) + "; m4(); _() }\nvar a I",
	"type I interface{ " + methods(11) + "; m4(); m4() }\nvar a I",
	"type J interface{ " + methods(13) + " }\ntype K interface{ " + methods(14) + " }\ntype I interface{ J; K }\nvar a I\nvar b J = a",
	"type J interface{ " + methods(20) + " }\ntype I interface{ J; m4(); m19(int) }\nvar a I",
	"type I interface{ " + union(99, "int") + " }",
	"type I interface{ " + union(100, "int") + " }",
	"type I interface{ " + union(101, "int") + " }\nvar a I",
	"type I interface{ " + union(102, "~x") + " }",
	"type I interface{ " + union(105, "interface{ m() }") + "; m() }\ntype J interface{ I; n() }\nvar a J",
	"type I interface{ " + union(60, "~int") + " }\ntype J interface{ " + union(60, "string") + " }\ntype K interface{ I | J }\ntype L interface{ K }",
	"type I interface{ " + distinct(60, 0) + " }\ntype J interface{ " + distinct(60, 60) + " }\ntype K interface{ I | J }\ntype L interface{ K; m() }\ntype M interface{ I | J | I }",
	"type I interface{ " + distinct(100, 0) + " }\ntype J interface{ I | ~int }\ntype K interface{ J }\ntype L interface{ I; I }",
}

// methods are count methods, m0 and up, as written in an interface
// type.
func methods(count int) string {
	var out []string
	for at := range count {
		out = append(out, fmt.Sprintf("m%d()", at))
	}
	return strings.Join(out, "; ")
}

// union is a union of count terms, each the type.
func union(count int, typ string) string {
	return strings.Join(listOf(count, func(int) string { return typ }), " | ")
}

// distinct are count terms of a union, each an array type of another
// length: the lengths begin at from.
func distinct(count, from int) string {
	return strings.Join(listOf(count, func(at int) string { return fmt.Sprintf("[%d]int", from+at) }), " | ")
}

// listOf is a list of count texts.
func listOf(count int, text func(int) string) []string {
	var out []string
	for at := range count {
		out = append(out, text(at))
	}
	return out
}

// facedPackages are packages with interface types that take more than
// a body: several files, and files of other language versions.
var facedPackages = [][]string{
	{"package p\n\ntype I interface{ J; m() }\nvar a I\n", "package p\n\ntype J interface{ n(); m() }\nvar b J = a\n"},
	{"//go:build go1.12\n\npackage p\n\ntype I interface{ int | string }\ntype J interface{ int }\ntype K interface{ ~int }\n"},
	{"//go:build go1.17\n\npackage p\n\ntype I interface{ int }\ntype J interface{ I }\ntype K interface{ comparable }\n",
		"package p\n\ntype L interface{ I; string }\nvar a I\n"},
	{"//go:build go1.13\n\npackage p\n\ntype I interface{ m() }\ntype J interface{ m() }\ntype K interface{ I; J }\nvar a K\n"},
	{"//go:build go1.14\n\npackage p\n\ntype I interface{ m() }\ntype J interface{ m() }\ntype K interface{ I; J }\nvar a K\n"},
	{"//go:build go1.13\n\npackage p\n\ntype I interface{ m() }\ntype J interface{ m() }\ntype K interface{ I; J }\n",
		"package p\n\nvar a = K(nil) == nil\nvar b I = K(nil)\n"},
	{"package p\n\ntype I interface{ m() }\ntype J interface{ m() }\ntype K interface{ I; J }\n",
		"//go:build go1.13\n\npackage p\n\nvar a = K(nil) == nil\nvar b I = K(nil)\n"},
	{"//go:build go1.13\n\npackage p\n\nvar a = K(nil) == nil\nvar b I = K(nil)\n",
		"package p\n\ntype I interface{ m() }\ntype J interface{ m() }\ntype K interface{ I; J }\n"},
	{"//go:build go1.17\n\npackage p\n\ntype K interface{ int; T }\ntype T int\n",
		"package p\n\nvar a struct{ x interface{ K } }\nvar b = a == a\n"},
	{"package p\n\ntype K interface{ int; T }\ntype T int\n",
		"//go:build go1.17\n\npackage p\n\nvar a struct{ x interface{ K } }\nvar b = a == a\n"},
	{"//go:build go1.17\n\npackage p\n\nvar a struct{ x interface{ K } }\nvar b = a == a\n",
		"package p\n\ntype K interface{ int; T }\ntype T int\n"},
	{"//go:build go1.17\n\npackage p\n\ntype K interface{ J; T }\ntype T int\nvar a K\n",
		"package p\n\ntype J interface{ K; string }\nvar b J = a\n"},
	{"package p\n\ntype K interface{ J; T }\ntype T int\nvar a K\n",
		"//go:build go1.17\n\npackage p\n\ntype J interface{ K; string }\nvar b J = a\n"},
	{"//go:build go1.13\n\npackage p\n\ntype I interface{ m() }\ntype K interface{ J; I }\n",
		"package p\n\ntype J interface{ I; K }\nvar a = J(nil) == K(nil)\n",
		"//go:build go1.21\n\npackage p\n\nvar b = K(nil) == J(nil)\n"},
	{"//go:build go1.17\n\npackage p\n\ntype I interface{ " + union(101, "int") + " }\n", "package p\n\nvar a struct{ x I }\nvar b = a == a\n"},
	{"//go:build go1.17\n\npackage p\n\ntype I interface{ " + distinct(101, 0) + " }\ntype J interface{ I }\n",
		"package p\n\ntype K interface{ I }\n"},
	{"//go:build go1.17\n\npackage p\n\ntype I interface{ ~int | int | error }\ntype A = interface{ I }\n"},
	{"package p\n\ntype K interface{ int }\nvar a = b == (interface{}(K(nil)) == nil)\n", "//go:build go1.21\n\npackage p\n\nvar b = true\n"},
	{"//go:build go1.21\n\npackage p\n\ntype K interface{ int }\nvar a = b == (interface{}(K(nil)) == nil)\n", "package p\n\nvar b = true\n"},
	{"package p\n\ntype K interface{ int }\nvar a = (interface{}(K(nil)) == nil) == b\n", "//go:build go1.21\n\npackage p\n\nvar b = true\n"},
	{"//go:build go1.21\n\npackage p\n\ntype K interface{ int }\nvar a = (interface{}(K(nil)) == nil) == b\n", "package p\n\nvar b = true\n"},
	{"package p\n\ntype I interface{ m() }\ntype K interface{ I; I }\nvar a = b == (interface{}(K(nil)) == nil)\n", "//go:build go1.21\n\npackage p\n\nvar b = true\n"},
	{"//go:build go1.21\n\npackage p\n\ntype I interface{ m() }\ntype K interface{ I; I }\nvar a = b == (interface{}(K(nil)) == nil)\n", "package p\n\nvar b = true\n"},
	{"package p\n\ntype I interface{ m() }\ntype K interface{ I; I }\nvar a = (interface{}(K(nil)) == nil) == b\n", "//go:build go1.21\n\npackage p\n\nvar b = true\n"},
	{"//go:build go1.21\n\npackage p\n\ntype I interface{ m() }\ntype K interface{ I; I }\nvar a = (interface{}(K(nil)) == nil) == b\n", "package p\n\nvar b = true\n"},
	{"package q\n\ntype T int\ntype I interface{ ~q | T | ~T }\n"},
	{"package main\n\ntype main interface{ main }\ntype init interface{ m(); m() }\n"},
	{"package p\n\ntype I interface{ m()\n", "package p\n\nvar a I\n"},
	{"package p\n\ntype I interface{ m[P any]() }\n"},
	{"package p\n\ntype I interface{ m(), n() }\n"},
	{"package p\n\ntype I interface{ int | }\n"},
	{"package p\n\ntype I interface{ ~ }\n"},
	{"package p\n\ntype I interface{ m() } \ntype T[P I] int\n"},
	{"package p\n\ntype I interface{ m() }\nvar a I\nvar b = a.m\n"},
	{"package p\n\ntype I interface{ m() }\nfunc (I) n() {}\n"},
	{"package p\n\nvar a ~int\n"},
	{"package p\n\nvar a int | string\n"},
	{"package p\n\ntype T ~int\ntype U int | string\n"},
	{"package p\n\nvar a = ~1\nvar b = int | string\nvar c = ~int\n"},
	{"package p\n\ntype I interface{ m() }\n//line a.go:5\ntype J interface{ I; m(int) }\n", "package p\n\n//line a.go:5\nvar a J\n"},
}
