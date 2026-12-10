package main

// selects are declarations of one file of package p that select
// fields and methods.
var selects = []string{
	`type S struct {
	f int
	g, h string
}
var s S
var a = s.f
var b = s.g + s.h
var c int = s.f
var d string = s.f
var e = s.f + 1
var f = s.f == s.f
var g = -s.f
var h = s.f << 2
var i = 1 << s.f
var j uint8 = 1 << s.f
var k = int8(s.f)
var l = s.g + 1`,
	`type S struct{ f int }
var s S
var ps *S
var pps **S
var a = ps.f
var b = (*ps).f
var c = (&s).f
var d = pps.f
var e = (*pps).f
var f = (**pps).f
var g = (&ps).f
var h = (*S)(nil).f
var i = S(s).f`,
	`type S struct{ f int }
var s S
var ps *S
var a = &s.f
var b = &ps.f
var c = &(*ps).f
var d = &(&s).f
var e = &S(s).f
var f = &(*S)(nil).f
var g = &(s.f)
var h = &(s).f
var i = *&s.f
var j = &*&s.f`,
	`type T struct{ g, h string }
type S struct {
	f int
	T
	p *T
}
var s S
var a = s.g
var b = s.T.g
var c = s.T
var d = s.p.h
var e = s.p
var f = &s.g
var g = &s.p.h
var h = s.T.T
var i = s.g.x`,
	`type T struct{ g string }
type S struct {
	*T
	f int
}
var s S
var ps *S
var a = s.g
var b = ps.g
var c = s.T.g
var d = &s.g
var e = &S(s).g
var f = S(s).g
var g = S(s).f
var h = &S(s).T.g
var i = s.T`,
	`type A struct{ x, y int }
type B struct{ x, z int }
type S struct {
	A
	B
}
var s S
var a = s.x
var b = s.y
var c = s.z
var d = s.A.x
var e = s.B.x
var f = S.x
var g = (*S).x
var h = &s.x`,
	`type A struct{ x, y int }
type B struct{ x, z int }
type S struct {
	A
	B
	x string
}
var s S
var a = s.x
var b = s.A.x
var c = s.B.x`,
	`type A struct{ B }
type B struct{ x int }
type C struct{ x string }
type S struct {
	A
	C
}
var s S
var a = s.x
var b = s.A.x
var c = s.B
var d = s.B.x`,
	`type A struct{ *B }
type B struct{ *C }
type C struct{ x int }
type S struct{ A }
var s S
var a = s.x
var b = &s.x
var c = S(s).x
var d = &S(s).x
var e = s.A.B.C.x
var f = s.C
var g = s.B`,
	`type N struct {
	*N
	v int
}
var n N
var a = n.v
var b = n.N.v
var c = n.N.N.N.v
var d = n.w
var e = n.N.w
var f = &N(n).N.v`,
	`type N struct {
	*M
	v int
}
type M struct {
	*N
	w int
}
var n N
var a = n.v
var b = n.w
var c = n.N.M.N.w
var d = n.x`,
	`type S struct{ _ int; f int; _ string }
var s S
var a = s._
var b = s.f
var c = S._
var d = _.f
var e = s.f._`,
	`type S struct{ f int }
type P *S
type Q P
type R = *S
var p P
var q Q
var r R
var a = p.f
var b = q.f
var c = r.f
var d = &p.f
var e = (*p).f
var f = P(nil).f
var g = p.g`,
	`type I interface {
	m(x int) bool
	n()
}
var i I
var a = i.m
var b = i.n
var c = i.o
var d = i.M
var e func(int) bool = i.m
var f func() = i.m
var g = i.m == nil
var h = i.m == i.m
var j = I.m
var k = I.n
var l func(I, int) bool = I.m
var m func(I) = I.n
var n = I.o`,
	`type I interface {
	m(int) bool
	n(a, b string, c ...int) (x, y int)
	o(...I)
	p() (I, error)
}
var a = I.m
var b = I.n
var c = I.o
var d = I.p
var i I
var e = i.m
var f = i.n
var g = i.o
var h = i.p`,
	`type I interface{ m() }
type J interface {
	I
	n()
}
type K interface {
	J
	error
}
var k K
var a = k.m
var b = k.n
var c = k.Error
var d = K.m
var e = K.Error
var f = k.I
var g = k.error
var h = k.ERROR`,
	`var e error
var a = e.Error
var b = error.Error
var c = e.error
var d = e.Errors
var f = e.ERROR
var g = e.rror
var h = e.eRROR
var i = (*error).Error
var j = (&e).Error
var k any
var l = k.x
var m = any.x
var n = comparable.x
var o interface{ comparable }
var p = o.x
var q = e.eRror
var r = e.errOr`,
	`type I interface{ m() int }
type S struct {
	I
	f int
}
var s S
var ps *S
var a = s.m
var b = ps.m
var c = S.m
var d = (*S).m
var e = s.I.m
var f = S.I
var g = S.f
var h = (*S).f
var i = s.I`,
	`type I interface{ m() }
type S struct{ *I }
var s S
var a = s.m
var b = s.I
var c = s.I.m
var d = (*s.I).m`,
	`type I interface{ m() }
type T struct{ m int }
type S struct {
	I
	T
}
var s S
var a = s.m
var b = S.m
var c = s.I.m
var d = s.T.m`,
	`type I interface{ m() }
type J interface{ m() }
type S struct {
	I
	J
}
var s S
var a = s.m
var b = S.m
var c = (*S).m`,
	`type I interface{ m(); x() }
type T struct{ I }
type S struct {
	T
	x int
}
var s S
var a = s.m
var b = s.x
var c = s.T.x
var d = S.m
var e = S.x`,
	`type S struct{ f int }
type I interface{ m() }
var s S
var i I
var pi *I
var a = s.F
var b = s.ff
var c = i.M
var d = pi.m
var e = (*pi).m
var f = S.F
var g = I.M
var h = (*I).m
var j = (**I).m
var k = pi.x
var l = (*S).F`,
	`type S struct{ Foo, bar int }
var s S
var a = s.foo
var b = s.FOO
var c = s.Bar
var d = s.BAR
var e = s.fOO
var f = s.bAR
var g = s.Fooo
var h = s.Ba`,
	`type I interface{ Foo(); bar() }
var i I
var a = i.foo
var b = i.FOO
var c = i.Bar
var d = i.BAR
var e = I.foo
var f = I.Bar`,
	`var a = len.x
var b = nil.x
var c = 1 .x
var d = "s".x
var e = true.x
var f = iota.x
var g = x.y
var h = int.x
var i = (*int).x
var j = (1 + 2).x
var k = 1.5 .x
const l = 2
var m = l.x
var n = _.x
var o = any.x
var p = error.x`,
	`type S struct{ f int }
var s S
const a = s.f
const b int = s.f
var c [s.f]int
var d [S.f]int
type T [s.f]int
var e = [2]int(s.f)
var f map[s.f]int
var g = s.f.g
var h = s.f.g.h
var i = s.g.h`,
	`type S struct{ f int }
var s S
var a s.f
var b s.T
var c S.f
var d x.T
var e *s.T
var f []s.f
var g struct{ s.T }
var h struct{ *s.T }
var i struct{ x.T; f int }
var j interface{ s.T }
var k interface{ ~s.T | int }
var l func(s.T) x.U
type T s.f
type U = S.f
var m = s.T(1)
var n = (s.f)(1)
var o map[s.f]x.y
var p chan s.T`,
	`type S struct{ x.T; f int }
var s S
var a = s.T
var b = s.f
var c = s.T.f
type R struct{ *x.T; S.f }
var r R
var d = r.T
var e = r.f`,
	`type S struct {
	f int
	g [S.f]int
}
var s S
var a = s.g`,
	`type S struct {
	f int
	g [1]int
	h [s.f]int
}
var s S`,
	`type A B
type B struct {
	f int
	g [A.f]int
}
var a A
var b = a.f`,
	`type B struct {
	f int
	g [A.f]int
}
type A B
var a A
var b = a.f`,
	`type T struct{ S }
type S struct {
	f int
	g [T.f]int
}
var t T
var a = t.f`,
	`type S struct {
	f int
	g [T.f]int
}
type T struct{ S }
var t T
var a = t.f`,
	`type S struct {
	f int
	g *[s.f]int
}
var s S
var ps *S
var a = ps.g`,
	`type A = struct{ f [A.f]int }
type B = *struct{ f [B.f]int }
type C = interface{ m([C.m]int) }
var a A`,
	`type I interface {
	a()
	b([I.a]int)
}
type J interface {
	a()
	b(x [j.a]int)
}
var j J`,
	`type P *S
type S struct {
	f int
	g [p.f]int
}
var p P
var a = p.g`,
	`type S struct{ f T }
type T struct{ g [s.f]int }
var s S
var a = s.f.g`,
	`var a = b.f
var b struct{ f int }
var c = d.f + a
var d = e
var e struct{ f int }`,
	`var a = a.f
var b struct{ f int } = b
var c = c.f.g
var d = e.f
var e = d.f`,
	`var a struct{ f int } = b
var b = c
var c = a
var d = a.f + e.f
var e = a`,
	`type S struct{ f, g int }
var s S
var a, b = s.f, s.g
var c, d = s.f
var e, f int = s.f, s.g, s.f
var g = s.f, s.g`,
	`type S struct{ c chan int; m map[string]int; p *int; f func() }
var s S
var a = <-s.c
var b, ok = <-s.c
var c = *s.p
var d = &s.p
var e = s.m == nil
var f = s.f == nil
var g = s.c == s.c
var h = s.m == s.m
var i = <-s.m
var j = *s.f`,
	`type S struct{ f func(int) int; g func() }
var s S
var a = s.f(1)
var b = s.g()`,
	`type I interface{ m() int }
var i I
var a = i.m()
var b = I.m(i)`,
	`type I interface{ m() int }
var a = I.m(nil)`,
	`type S struct{ f int }
var a = S.f(1)
var b = S.g(1)`,
	`type I interface{ m(); m() }
var i I
var a = i.m
var b = map[[]int]int(nil)`,
	`type I interface{ m(); m() }
var b = map[[]int]int(nil)
var i I
var a = i.m`,
	`type I interface{ m(); m() }
var a = I.m
var b = I.n`,
	`type I interface{ m() }
type J interface{ m() }
type K interface{ I; J }
var k K
var a = k.m
var b = K.m`,
	`type I interface{ int; m() }
var a = I.m
var b = I.n
var i I
var c = i.m`,
	`type S struct{ f undefined; g int }
var s S
var a = s.f
var b = s.f.x
var c = s.g
var d = &s.f`,
	`var s undefined
var a = s.f
var b = s.f.g
type T undefined
var t T
var c = t.f
var d = T.f
type U = undefined
var u U
var e = u.f
var f = U.f`,
	`type S struct{ f int }
type A = S
type B = *A
type C = A
var a A
var b B
var c C
var d = a.f
var e = b.f
var f = c.f
var g = A.f
var h = B.f
var i = c.g`,
	`type T struct{ f int }
type A = T
type S struct{ A }
type R struct{ *A }
var s S
var r R
var a = s.f
var b = s.A
var c = s.T
var d = r.f
var e = r.A.f`,
	`type S struct{ f int }
var a = struct{ f int }(S{}).f
var b = (*struct{ f int })(nil).f
var c = struct{ f int }.f
var d = (struct{ g int }).g
var e = interface{ m() }.m
var f = (interface{ m() }).m
var g = interface{ m() }(nil).m
var h = struct{ I }.m
type I interface{ m() }
var i = (*struct{ I }).m
var j = struct{ I }(*(*struct{ I })(nil)).m`,
	`type S struct{ f int }
var s S
var a = (s).f
var b = (s.f)
var c = ((s)).f
var d = s . f
var e = s.
	f
var f = (S).f
var g = (*S)(nil).f`,
	`type S struct{ f int }
var s S
var a = s.
var b = s.f.
var c = .f
var d = s..f
var e = s.1
var f = s.(f)
var g = s.[0]`,
	`type S struct{ f [2]int; g []int; h map[int]S }
var s S
var a = s.f == s.f
var b = s.g == nil
var c = s == s
var d = s.h == nil
var e = [2]int(s.f)
var f = []int(s.g)
var g = s.f.len`,
	`type S struct{ f int }
type T struct{ S }
var t T
var a = T.S
var b = t.S
var c = t.S.f
var d = T.f
var e = (*T).S
var f = T.S.f`,
	`type S struct{ int; string; error; any }
var s S
var a = s.int
var b = s.string
var c = s.error
var d = s.any
var e = s.Error
var f = s.error.Error
var g = s.Int
var h = S.Error`,
	`type S struct{ *int; *error }
var s S
var a = s.int
var b = s.error
var c = s.Error
var d = *s.int`,
	`type I interface{ m() I }
var i I
var a = i.m
var b = I.m
var c func() I = i.m
var d func(I) I = I.m
var e = i.m == nil
var f interface{ m() I } = i
var g = f.m`,
	`type I interface{ m(x, y int) }
type J interface{ m(int, int) }
type K interface{ m(_ int, z int) }
var a = I.m
var b = J.m
var c = K.m
var d = a == b
var e func(I, int, int) = I.m
var f func(_ I, x, y int) = I.m
var g = (func(I, int, int))(J.m)`,
	`type I interface{ m() }
type T I
type U T
var t T
var u U
var a = t.m
var b = u.m
var c = T.m
var d = U.m
var e func(U) = U.m
var f func(T) = U.m`,
	`type S struct{ f int }
type T S
type U *S
var t T
var u U
var a = t.f
var b = u.f
var c = T.f
var d = U.f`,
	`type I interface{ m() }
var a struct{ i I; p *I; s []I }
var b = a.i.m
var c = a.p.m
var d = a.s.m
var e = a.i.i`,
	`type S struct{ x, X int }
var s S
var a = s.x
var b = s.X
type I interface{ m(); M() }
var i I
var c = i.m
var d = i.M`,
	`type S struct{ f int }
var s S
var a = s.f.f
var b = s.s
var c = S.S
var d = s.S
var e = a.s`,
	`type S struct{ f int "t" }
var s S
var a = s.f
var b = struct{ f int }(s).f
var c = (*struct{ f int })(&s).f`,
	`type S struct{ f, f int; g int; g string }
var s S
var a = s.f
var b = s.g`,
	`type S struct{ T; T; U }
type T struct{ f int }
type U struct{ f string }
var s S
var a = s.f
var b = s.T
var c = s.U.f`,
	`type S struct{ f int }
var s *S
var a = s.f
var b = (*s).f
var c = &s.f
var d = s.g
var e = (**S)(nil).f
var f = (***S)(nil).f`,
	`type S struct{ T }
type T = struct{ f int }
var s S
var a = s.f
var b = s.T
var c = s.T.f`,
	`type I interface{ m() }
type S struct{ I }
type R struct{ *S }
var r R
var a = r.m
var b = R.m
var c = (*R).m
var d = r.S.I.m
var e = r.I`,
	`type E interface{ error }
type S struct{ E }
var s S
var a = s.Error
var b = S.Error
var c = E.Error
var d = s.E.Error
var e func(S) string = S.Error
var f func() string = s.Error`,
	`type I interface{ m() }
var a [2]I
var b = a.m
var c map[int]I
var d = c.m
var e chan I
var f = e.m
var g = (<-e).m
var h func() I
var i = h.m`,
	`type S struct{ a struct{ b struct{ c int } } }
var s S
var a = s.a.b.c
var b = s.a.b
var c = s.a.c
var d = &s.a.b.c
var e = s.a.b.c.d`,
	`type S struct{ p *struct{ q *struct{ r int } } }
var s S
var a = s.p.q.r
var b = &s.p.q.r
var c = S(s).p.q.r
var d = &S(s).p.q.r
var e = &S(s).p`,
	`const c = 1
type T int
var t T
var a = c.x
var b = t.x
var d = T.x
var e = (*T).x
var f = int.x
var g = float64(1).x
var h = "a".len`,
	`type S struct{ f int }
var a = S{}.f
var b = &S{}.f`,
	`type S struct{ f int }
var s S
var a = s.f.(int)
var b = s.f[0]
var c = s.f[:]`,
	`type T struct{ f int }
type S struct {
	T
	g [3]int
}
var s S
var a T = s.T
var b = s.T == s.T
var c = s.T.f == s.f
var d *T = &s.T
var e = T(s.T).f`,
	`type I interface{ m(I) }
type S struct{ I }
var s S
var a = s.m
var b = S.m
var c = (*S).m
var d func(S, I) = S.m
var e func(*S, I) = (*S).m
var f func(I) = s.m`,
	`type I interface {
	m()
	n(i I, x [I.m]int)
}`,
	`type I interface{ m() }
type S struct {
	I
	x [S.m]int
}`,
	`type S struct{ f int }
type F func(S) int
var f F
var a = f.x
var b = F.x
var c func(s S, x [S.f]int)
var d func() (s S, t [s.f]int)`,
	`type T struct{ f T.x }
type U [1]U.x
type V *V.x
type W interface{ m(W.m) }
type X func(X.x)`,
	`type T struct {
	f int
	g [(*T)(nil).f]int
}`,
	`type U struct {
	f int
	g [Q(nil).f]int
}
type Q *U
var q Q
var a = q.f`,
	`const (
	a = (*struct{ f [iota + 1]int })(nil).f
	b
	c
)`,
	// The two structs of composites that embed each other: Go never
	// ends on a name or a method that they do not have, and without T
	// it reports the cycle.
	`type T struct{ y U }
type A struct{ B }
type U = struct{ A; *B }
type B = struct{ U }
var u U
var b = u.x`,
	`type T struct{ y U }
type A struct{ B }
type U = struct{ A; *B }
type B = struct{ U }
var u U
var i interface{ m() } = u`,
	`type A struct{ B }
type U = struct{ A; *B }
type B = struct{ U }
var u U
var b = u.x`,
}

// selectedPackages are packages of several files that select fields
// and methods, and one that the random packages of selectors found:
// Go's stack overflows on it.
var selectedPackages = [][]string{
	{"package p\n\ntype T = interface{ U }\ntype U = struct{ y V; T }\ntype W struct{ U }\ntype V struct{ x *T }\n"},
	{"package p\n\ntype S struct{ f int; T }\nvar a = s.g\n", "package p\n\ntype T struct{ g string }\nvar s S\nvar b = s.f\n"},
	{"package p\n\nvar a = s.g\nvar b = s.f\n", "package p\n\ntype T struct{ g string }\nvar s S\n", "package p\n\ntype S struct{ f int; T }\n"},
	{"//go:build go1.13\n\npackage p\n\ntype I interface{ m() }\ntype J interface{ m() }\ntype K interface{ I; J }\n",
		"package p\n\nvar k K\nvar a = k.m\n"},
	{"package p\n\ntype I interface{ m() }\ntype J interface{ m() }\ntype K interface{ I; J }\n",
		"//go:build go1.13\n\npackage p\n\nvar k K\nvar a = k.m\n"},
	{"//go:build go1.13\n\npackage p\n\nvar k K\nvar a = k.m\n",
		"package p\n\ntype I interface{ m() }\ntype J interface{ m() }\ntype K interface{ I; J }\n"},
	{"//go:build go1.17\n\npackage p\n\ntype K interface{ int; m() }\n", "package p\n\nvar a = K.m\nvar b = K.n\n"},
	{"package p\n\ntype K interface{ int; m() }\n", "//go:build go1.17\n\npackage p\n\nvar a = K.m\nvar b = K.n\n"},
	{"package p\n\ntype K interface{ m(); m() }\nvar a = b == (K.m == nil)\n", "//go:build go1.21\n\npackage p\n\nvar b = true\n"},
	{"package p\n\ntype K interface{ m(); m() }\nvar a = (K.m == nil) == b\n", "//go:build go1.21\n\npackage p\n\nvar b = true\n"},
	{"package q\n\ntype S struct{ f int }\nvar s S\nvar a = q.s\nvar b = q.S\nvar c q.S\n"},
	{"package main\n\ntype S struct{ main, init int }\nvar s S\nvar a = s.main + s.init\n"},
	{"package p\n\ntype S struct{ f int }\nvar s S\n//line x.go:7\nvar a = s.g\n"},
	{"package p\n\ntype S struct{ f int }\nvar s S\nvar a = s.\n", "package p\n\nvar b = s.f\n"},
	{"package p\n\nimport \"fmt\"\n\nvar a = fmt.Println\n"},
	{"package p\n\ntype S struct{ f int }\nvar s S\nfunc g() int { return s.f }\n"},
	{"package p\n\ntype S struct{ f int }\nvar s = S{f: 1}\nvar a = s.f\n"},
	{"package p\n\ntype S[P any] struct{ f P }\nvar s S[int]\nvar a = s.f\n"},
}
