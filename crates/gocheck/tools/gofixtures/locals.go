package main

// localTypes are declarations of one file of package p with types
// declared in bodies: definitions and aliases, cycles through
// themselves and through each other, names a body declares twice,
// a type that waits for a variable of the package, one in a function
// literal, and a generic one, which is not checked yet.
var localTypes = []string{
	`var v = 3

func f() int {
	type T int
	type U = []T
	var x T = 1
	var u U
	_ = u
	type S struct{ a S }
	type P *P
	type A [len(A{})]int
	type L struct{ next *L; v T }
	type B = B
	type C = D
	type D C
	type I interface{ m() I }
	var i I
	_ = i
	type E [v]int
	{
		type T string
		var y T = "a"
		_ = y
	}
	type T float64
	type M map[[]int]int
	return int(x)
}

func g() {
	type X struct{ *X }
	type Y struct{ y int; y string }
	type Z int
	var z Z
	z.m()
	f := func() { type W int; var w W; _ = w }
	f()
}

type K int
func h() { type K K; var k K = 1; _ = k }`,
	`var a = func() int { type T [len(b)]int; var t T; return len(t) }()
var b = [2]int{}

type G int

func (G) m() {}

func f() {
	type A struct{ b B }
	type B struct{ a A }
	type I interface{ G; m() }
	type J interface{ m() }
	var j J = G(1)
	_ = j
	type S struct{ G; x int }
	s := S{G: 1, x: 2}
	s.m()
	type F func(F) F
	var fn F
	_ = fn(nil)
	type C chan C
	type N = struct{ n *N }
	type V T
	type W [2]W
	type X [len(X{})]int
	type Y = [len(Y{})]int
	type Z = *Z
	_ = Z(nil)
	type R struct{ R }
	type Q interface{ Q }
	type L = L2
	var _ L
}

func g() int {
	type T int
	return T(1)
}

func h() (x int) {
	type x = int
	return
}`,
	`func f() {
	type T int
	type T2 [unsafe.Sizeof(T2{})]int
	type P[Q any] []Q
}`,
	`func f() {
	type U int
	type (
		A = B
		B = int
	)
	var x A = 1
	_ = x
}
func g() { type T T; var t T; _ = t }
type T int
func h() { type T = struct{ T }; var t T; _ = t.T }`,
}
