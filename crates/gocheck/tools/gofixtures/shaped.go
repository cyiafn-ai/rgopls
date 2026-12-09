package main

// structs are declarations of one file of package p that write struct
// types.
var structs = []string{
	`type S struct{}
var a S
var b struct{}
var c = a == a
var d = a == b
var e S = b
var f struct{} = a`,
	`type S struct {
	a int
	b, c string
	d *S
}
var s S
var t = s == s
var u = &s
var v = *u == s`,
	`type S struct {
	a int "x"
	b, c string "y:\"z\""
	d bool ` + "`raw`" + `
}
type T struct {
	a int
	b, c string
	d bool
}
var s S
var t T
var a = T(s)
var b = S(t)
var c = s == t
var d T = s
var e = (*T)(&s)
var f = struct{a int; b, c string; d bool}(s)
var g struct{a int; b, c string; d bool} = t
var h struct{a int; b, c string; d bool} = s`,
	`type S struct {
	a int "\q"
	b int 'x'
	c int 1
	d int "ok" "more"
}`,
	`type T int
type U = string
type S struct {
	T
	*U
	_ int
	_ string
	error
	any
}
var s S
var t = s == s`,
	`type P *int
type Q = *int
type I any
type S struct {
	P
	Q
	*P
	*Q
	*error
	*any
	*I
	I
	*int
	*undefined
	undefined
}`,
	`type S struct {
	a int
	a string
	b, b bool
	_, _ int
}
type T int
type U struct {
	T
	T
	*T
	T string
}`,
	`type S struct { **T }
type T int
type U struct { (T) }
type V struct { []T }
type W struct { *(T) }
type X struct { T, U int; int, string }`,
	`type T struct { t T }
var a T`,
	`type T struct { T }
var a T
var b = a == a`,
	`type T struct { *T }
var a T
var b = a == a
var c = &a == nil`,
	`type T struct { a [2]T }
type U struct { a []U; b *U; c map[int]U; d chan U; e func(U) U }
type V struct { a struct { b V } }
type W struct { a [0]W }
var w W
var v V
var u U`,
	`type A struct { b B }
type B struct { c C }
type C struct { a A }
var a A
var b B
var c C`,
	`type A struct { b B }
type B = struct { a A }
var a A`,
	`type A = struct { a A }
var a A`,
	`type A = struct { a *A }
var a A`,
	`type A struct { b [2]B }
type B [2]struct { a A }
type C struct { c D }
type D C
var c C
var d D`,
	`type S struct { a []int }
type T struct { s S }
type U struct { f func() }
type V struct { m map[int]int }
type W [2]S
type X struct { a any; e error; c chan int; p *[]int }
var s S
var t T
var u U
var v V
var w W
var x X
var a = s == s
var b = t == t
var c = u == u
var d = v == v
var e = w == w
var f = x == x
var g = s != s`,
	`type S struct { a []int }
type T struct { a int }
type M map[S]int
type N map[T]int
type O map[struct{ f func() }]int
type P map[struct{ a, b int }]string
type Q map[[2]S]int
var m map[S]S`,
	`type S struct { a int }
type T struct { a int }
type U struct { b int }
type V struct { a int; b int }
type W struct { a string }
var s S
var a = T(s)
var b = U(s)
var c = V(s)
var d = W(s)
var e T = s
var f = s == T(s)
var g = s == a
var h = struct{ a int }(s) == s
var i struct{ a int } = s
var j = i == a`,
	`type S struct { a int }
var s S
var a = -s
var b = s + s
var c = !s
var d = *s
var e = <-s
var f = s < s
var g = s << 1
var h = 1 << s
var i = s == nil
var j S = nil
var k S = 1
var l int = s
var m = int(s)
var n = S(1)
var o = &s == nil
var p = s && s`,
	`type S struct { a int }
const a S = 1
const b struct{} = 2
const c = S(1)
var d = struct{}
var e = struct{ a int }
var f = S
var g [S]int
var h [struct{}]int`,
	`type S struct { a undefined; b [-1]int; c, d [x]int; e *undefined }
var s S
var t = s == s`,
	`const n = 2
type S struct { a [n]int; b [m]int }
const m = 3
var s S
var t struct { a [2]int; b [3]int } = s`,
	`var a struct { f [b]int }
const b = 2
var c struct { f [d]int }
var d = 2
var e struct { f [e]int }`,
	`type S struct { s S2 }
type S2 struct { s S3 }
type S3 struct { s *S }
var s S
var t = s == s
var u = &s`,
	`type T struct { a T2 }
type T2 = T
var t T`,
	`type T struct { a T2 }
type T2 = [1]T
var t T`,
	`type T struct { a, b, c int; d, e string }
type U struct { a int; b int; c int; d string; e string }
var t T
var u U = U(t)
var v = struct { a, b, c int; d, e string }(u)`,
	`type T struct { a int; _ int }
type U struct { a int; _ int }
type V struct { a int; _ string }
var t T
var u = U(t)
var v = V(t)
var w = t == t`,
	`type T struct { A int }
type U struct { a int }
type V struct { A int "t" }
var t T
var u = U(t)
var v = V(t)
var w = (*V)(&t)
var x = (*U)(&t)
var y *V = &t`,
	`type T struct { T2 }
type T2 struct { T3 }
type T3 struct { T }
var t T`,
	`type T struct { *T2 }
type T2 struct { *T }
var t T
var u = t == t`,
	`type E int
type S struct { E }
type T struct { E E }
type U struct { E int }
var s S
var a = T(s)
var b = U(s)
var c = struct{ E }(s)`,
	`var a struct { x int }
var b struct { x int }
var c = a == b
var d struct { y int }
var e = a == d
var f = &a == &b
var g = &a == &d
var h struct { x int "t" }
var i = a == h`,
	`type S struct { a int }
var a *S
var b = *a
var c = **(**S)(nil)
var d = a == nil
var e = *a == b
var f S = *a`,
	`type S struct { c chan S; m map[string]S }
var s S
var a = &s
var b = <-(chan S)(nil)
var c = b == s`,
	`type A = struct { a int }
type B = struct { a int }
type C struct { a int }
var a A
var b B = a
var c C = a
var d = a == b
var e = a == c
var f A = c`,
	`type S struct {
	// a comment
	a int // trailing
	/* another */ b string
}
var s S`,
	`type S struct { a int; b }
type b int`,
	`type T struct { c int; d.e }
type U struct { f g.h }`,
	`type S struct {
	a int
	b string = "x"
	c
}`,
	`type S struct { S2 }
type S2 = *S3
type S3 struct{}
type T struct { *S2 }
type U struct { S4 }
type S4 = S3
type V struct { *S4 }`,
	`type S struct { a int }
type T S
type U T
var s S
var t = T(s)
var u = U(t)
var v S = S(u)
var w = t == T(u)
var x T = s`,
}

// funcs are declarations of one file of package p that write function
// types.
var funcs = []string{
	`var a func()
var b func(int)
var c func(x int)
var d func(x, y int)
var e func() int
var f func() (int, string)
var g func() (x int, y string)
var h func(int, string) (bool, error)`,
	`type F func()
type G func(a int) (b string)
var f F
var g G
var a = f == nil
var b = g != nil
var c = f == f
var d = f == g
var e = nil == f`,
	`type F func(a int, b string) bool
type G func(x int, y string) bool
type H func(int, string) bool
var f F
var g = G(f)
var h H = H(g)
var i func(int, string) bool = f
var j F = i
var k G = f
var l = f == nil`,
	`var a func(...int)
var b func(x ...int)
var c func(x int, y ...string)
var d func(x ...int, y int)
var e func(x, y ...int)
var f func() ...int
var g func() (...int)
var h func(...int, ...string)
var i func(... int)
var j func(x ...)`,
	`var a func(x int, x string)
var b func(x int) (x int)
var c func(_ int, _ string) (_ bool)
var d func(x, x int)
var e func(x int) (y int, x, y string)`,
	`var a func(a int, int)
var b func(int, a int)
var c func(a, int)
var d func(a b)
var e func(a, b)
var f func() (a int, int)
var g func(a int, b)`,
	`const n = 2
var a func(x int, y [x]int)
var b func(n int) [n]int
var c func(int int) int
var d func(string int, y string)
var e func(x T) x
type T int
var x T`,
	`var a func(func(int) string) func()
var b func(x func(y int) (z string)) (w func())
var c func(struct{ a int }) struct{ b func(c int) }
var d struct { f func(a int); g func(b int) (c int) }`,
	`type F func(F) F
type G func() G
type H func(*H, []H, map[string]H, chan H)
var f F
var g G
var h H
var a = f == nil
var b = F(nil)
var c = G(g)`,
	`type A = func(A)
var a A`,
	`type A = func() B
type B = func() A
var a A`,
	`type T [2]func(T)
type U struct { f func(U) U }
type V func() struct { v V }
var t T
var u U
var v V`,
	`var f func()
var a = -f
var b = f + f
var c = !f
var d = *f
var e = <-f
var g = f < f
var h = f << 1
var i = &f
var j = *i == nil
var k = f && f
var l int = f
var m func() = 1
var n = int(f)
var o = (func())(1)`,
	`const a func() = nil
const b = (func())(nil)
var c = func()
var d = (func())
var e [func()]int
var f = func() int
var g map[func()]int
var h map[struct{ f func() }]int
var i map[[1]func()]int`,
	`var a func(undefined)
var b func() undefined
var c func(x undefined, y int) (z undefined2)
var d func(x [-1]int)
var e = a == nil
var f = c == nil`,
	`var a func(x, y int, z string)
var b func(int, int, string)
var c = a == nil
var d func(int, int, string) = a
var e func(y, x int, s string) = b
var f func(int, int) = a
var g func(int, int, string) int = a
var h func(int, int, ...string) = a`,
	`var a func(...int)
var b func([]int)
var c func(...int) = b
var d func([]int) = a
var e = (func([]int))(a)
type F func(...int)
type G func([]int)
var f F
var g = G(f)
var h G = G(a)`,
	`var a func() (int)
var b func() int = a
var c func() (x int) = a
var d func() (int, int) = a
var e func() = a
var f func() () = e
var g func(())
var h func() ((int))`,
	`type S struct { f func(S) }
type F func(S)
var s S
var f F
var a = s == s
var b = f == nil`,
	`type F func(a int) (b int)
type G F
type H = F
var f F
var g G = G(f)
var h H = f
var i = f == nil
var j F = g
var k G = h`,
	`var a (func())
var b *func()
var c []func(int) string
var d map[string]func()
var e chan func()
var f = *b == nil
var g = <-e == nil
var h [2]func()
var i = h == h`,
	`var a func(x int,
	y string,
) (
	z bool,
)
var b func(
	// a comment
	int, // one
	string,
)`,
	`var a func(x int = 1)
var b func(x int;)
var c func(x, )
var d func(,)
var e func(x int y string)`,
	`var f func(a int) func(a string) func(a bool)
var g func(a func(a int))
var h func(a int) (b func(a, b int))`,
	`type T int
var a func(T) T
var b func(x T) (y T)
var c func(T T) T
var d func(T int, x T)
var e func(x T, T int)`,
	`var a func(_ int)
var b func(_, _ int)
var c func(_ int) (_ string)
var d func(a int, _ string, a bool)`,
	`var f func(func(), func(), func())
var g func(x func(a int), y func(a int), z func(b, c int))
var h struct { a func(); b func(x int); c struct { d func(y int) } }`,
	`var f func()
var a = f()
var b = f(1)`,
	`type F func()
var a = F(nil)()
var b = (func())(nil)`,
	// Go keeps the tag of a field that it refuses, so the tags that
	// follow stand one field late.
	`var a struct { a int "x"; a int "y"; b int "z" }
var b struct { a int; a int "y"; b int "z"; c int }
var c struct { a int; a int "y"; b int; c int "w" }
var d struct { a, a, b int "x"; c int "y" }
var e struct { a int "x"; a int; b int }
var f struct { a int; a int; b int "x" }`,
	// An error of two parts in a value that the next line repeats.
	`const (
	a = (func(x, x int))(nil) == nil
	b
)
const (
	c = (*struct{ x, x int })(nil) == nil
	d
	e
)`,
	"var a struct { x int \"\\xff\" }",
	"var a = 1 +\nvar b struct { x int \"\\xff\" }",
	"var a struct { x int \"\\u00e9\"; y int `\xc3\xa9`; z int \"\\xc3\\xa9\" }",
	"var a struct { x int `\xff` }",
	`var a struct { x int "a" "b" }
var b struct { x int 1 }
var c struct { x int 'a' }
var d struct { x int "\q" }
var e struct { x int "a
}`,
	`type T struct { a [2]T }
type U struct { a [2]struct { b U } }
type V struct { a *V; b []V; c map[V]V; d chan V; e func(V) V }
type A struct { a struct { b struct { c A } } }
type B struct { a C }
type C struct { b [1]D }
type D struct { c B; d B }`,
	`type T struct { a U; b U }
type U struct { a T; b T }
var t T
var u = t == t`,
	`type T = struct { a T }
type U = struct { a *U }
type V = func(V)
type A = struct { a B }
type B = struct { a A }`,
	`type T struct { T }
type U struct { *U }
type V struct { A }
type A struct { V }
type B struct { *B; b B }`,
	// A struct that holds itself is found after the values are
	// checked, so a comparison meets it again and passes it by.
	`type T struct { a T; f func() }
var x T
var c = x == x
type U struct { a [2]U; b []int; c map[int]int }
var y U
var d = y == y
type V struct { a struct { b V }; s []int }
var e = *(*V)(nil) == *(*V)(nil)`,
	// A field of a defined type that holds nothing does not end the
	// search for a struct that holds itself.
	`type I int
type S struct { a I; b S }
type F func()
type U struct { f F; p *U; a [2]I; u U }
type P *V
type V struct { p P; i [1]I; s struct { j I; v V } }`,
	// Nor does a field that is a struct which holds nothing of the
	// kind.
	`type W struct { a struct { x int }; w W }
type X struct { a Y; b [2]Y; x X }
type Y struct { i int; s struct{} }`,
	// An interface in a struct can be compared, whatever it holds.
	`var a struct { x any; f func() }
var b = a == a
var c struct { x error; y struct { z any; s []int } }
var d = c == c
var e struct { x any; y error; z comparable }
var f = e == e`,
	`type T [2]struct { a T }
type U [2]struct { a *U }
type V struct { a [0]V }
type A struct { a [0]struct { A } }`,
}

// shapedPackages are packages of several files with struct and
// function types.
var shapedPackages = [][]string{
	{"package p\n\ntype S struct { t T }\n", "package p\n\ntype T struct { s S }\nvar s S\n"},
	{"package p\n\ntype S struct { t *T }\n", "package p\n\ntype T struct { s *S }\nvar s S\nvar t = s == s\n"},
	{"package p\n\nvar f func(x int) T\n", "package p\n\ntype T func(y int) T\nvar g T = f\n"},
	{"package p\n\nvar f func(a int)\n", "package p\n\nvar g func(a int)\nvar h = f == nil\n"},
	{"package p\n\ntype S struct { a int; a string }\n", "package p\n\ntype T struct { S; S }\nvar f func(a, a int)\n"},
	{"package p\n\n//line x.go:10\ntype S struct { a int\n//line y.go:20\na string }\n"},
	{"package p\n\n//line x.go:10\nvar f func(a int,\n//line y.go:20\na string)\n"},
	{"//go:build go1.12\n\npackage p\n\ntype S struct { any }\nvar f func(any) comparable\n"},
}
