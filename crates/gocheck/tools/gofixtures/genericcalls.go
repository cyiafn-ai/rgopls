package main

// genericCalls are declarations of one file of package p that call or
// instantiate generic functions: explicit type arguments, inference
// from arguments, from an assignment's target and from generic
// arguments, and the instances Go verifies later.
var genericCalls = []string{
	// Calls with type arguments inferred, given, given in part, and too many.
	`func Id[T any](x T) T { return x }
var a = Id(3)
var b = Id[string]("x")
var c = Id[int, int]
var d = Id[int]
var e = Id
var f = Id[int](1.5)
var g = Id[]`,
	`func Map[T, U any](s []T, f func(T) U) []U {
	var r []U
	for _, x := range s {
		r = append(r, f(x))
	}
	return r
}
func Id[T any](x T) T { return x }
var a = Map([]int{1, 2}, func(i int) string { return "" })
var b = Map([]int{1}, Id)
var c = Map[int]([]int{1}, Id[int])
var d = Map[int, string]([]int{1}, Id)
var e = Map([]string{}, 1)`,
	`func Pair[K comparable, V any](k K, v V) map[K]V { return map[K]V{k: v} }
var a = Pair[string](1, 2)
var b = Pair(1, "a")
var c = Pair([]int{}, 1)
var d = Pair[[]int, int]`,
	`func Sum[T ~int | ~float64](xs ...T) T {
	var s T
	for _, x := range xs {
		s += x
	}
	return s
}
var a = Sum(1, 2.5)
var b = Sum("a")
var c = Sum[int]()
var d = Sum()
var e = Sum([]int{1}...)
var f = Sum(1, 2, 3)`,
	`func f[P any](x P) { f(x); f[*P](&x) }
func g[P any](x P) { g(&x) }
func h[P any]() { type L []P; h[L]() }
func k[P any](x P) { type M struct{ p P }; k(M{}) }`,
	`func k[P any]() { var x func(P); x = k[P]; _ = x }
func m[P any]() { var x func(); x = m[P]; x = m; _ = x }`,
	// Reverse inference: from a variable's type, an assignment, a return, a conversion, a call argument.
	`func Id[T any](x T) T { return x }
var a func(int) int = Id
var b func(string) string = Id[int]
var c = (func(int) int)(Id)
var d func(int) string = Id
var e func() = Id
var f interface{} = Id
func g() func(float64) float64 { return Id }
func h() (r func(bool) bool) { r = Id; return }
func i() { var x func(int8) int8; x = Id; _ = x }`,
	`func Apply[T any](f func(T) T, x T) T { return f(x) }
func Id[T any](x T) T { return x }
var a = Apply(Id, 1)
var b = Apply(Id[int], 1)
var c = Apply[string](Id, 1)
var d = Apply(Apply[int], 1)`,
	`func Two[T, U any](x T) U { var u U; return u }
var a func(int) string = Two
var b func(int) string = Two[int]
var c = Two(1)
var d = Two[int, string](1)
func f() { var x func(int) = Two; _ = x }`,
	// Errors of inference: cannot infer, mismatched types, untyped constants that do not fit.
	`func New[T any]() T { var t T; return t }
var a = New()
var b = New[int]()
func f[P, Q any](x P) {}
var c = f(1)
func g[P any](x, y P) {}
var d = g(1, "a")
var e = g(1, 2.5)
var h = g(1.5, 'a')
var i = g(nil, nil)
var j = g([]int{}, nil)`,
	`func g[P any](x, y P) {}
type N int
var a = g(N(1), 2)
var b = g(2, N(1))
var c = g(int8(1), int16(2))
var d = g[uint](1, -1)
func h[P ~int](x P) {}
var e = h(1.5)
var f = h("a")`,
	// What the break round asked for: given type arguments that conflict with a target, inference that cannot end, invalid arguments.
	`func Two[T, U any](x T) U { var u U; return u }
func N[T, U any](x T) {}
var a func(int) string = Two[string]
var b func(int) = N
var c func(int) = N[int]
var d = Two[int, string, bool]
var e = Two[int, string, bool, int](1)
func Id[T any](x T) T { return x }
var f = Id(undefined)
var g = Two(undefined)
var h = Id[int, int, int](1)`,
	`func Id[T any](x T) T { return x }
func r() func(int) string { return Id }
func s() (q func(int) string) { return Id }
func t() { var x func(int8) string; x = Id; _ = x }
func u[P ~func(int) int]() { var x P = Id; _ = x; x = Id }
func v[P ~func(int) int | ~func(string) string]() { var x P = Id; _ = x }`,
	`func Make[T, U any](u U) T { var t T; return t }
func Use(f func(int) string) {}
func f() { Use(Make[bool]); Use(Make[string]); Use(Make[string, int]) }
func Apply[A, B any](f func(A) B, a A) B { return f(a) }
var a = Apply(Make[bool], 1)
var b = Apply[int](Make[bool], 1)
var c = Apply[int, bool](Make[bool], 1)
func Id[T any](x T) T { return x }
func Pair2[A, B any](f func(A) A, g func(B) B, a A, b B) {}
func g() { Pair2(Id, Id, 1, "s"); Pair2(Id[int], Id, 1, "s") }
func h[P ~int, Q any](x Q) {}
func i() { h[string](1); h[int, string]("a"); h[string, int](1) }`,
	`func Id[T any](x T) T { return x }
func f() { x := 1; Id[int, int](x); y := 2; Id[undefined](y) }
var c = (func(int) string)(Id)
func g[P any]() { type L []P; g[L](); g[*L]() }
func h[P any]() { type L []P; type M struct{ l L }; h[M](); h[[]L]() }`,
	// Constraints that the inferred or given type arguments do not satisfy.
	`func f[P ~int](x P) {}
var a = f[string]
var b = f("a")
func g[P comparable](x P) {}
var c = g([]int{})
var d = g[func()]
func h[P interface{ m() }](x P) {}
var e = h(1)
type T struct{}
func (T) m() {}
var f = h(T{})
var i = h(&T{})`,
	`func f[P any, Q ~[]P](x Q) P { return x[0] }
var a = f([]int{1})
var b = f[int]([]string{})
type S []float64
var c = f(S{})
func g[P ~[]E, E comparable](x P, e E) {}
var d = g([]func(){}, nil)`,
	// Core types: a function argument whose type is a type parameter.
	`func f[P any](x P) {}
func g[Q interface{ ~func(int) }](q Q) { f(q) }
func h[R any](r R) { var s func(R) = f; _ = s; f[R](r) }`,
	`func Id[T any](x T) T { return x }
func f[P interface{ ~int | ~int8 }](x P) P { return Id(x) }
func g[P any](x P) { _ = Id[P]; var y = Id(x); _ = y }`,
	// Parenthesized and nested callees, method values and instances as values.
	`func Id[T any](x T) T { return x }
var a = (Id)(1)
var b = (Id[int])(1)
var c = Id(Id)(1)
var d = Id(Id[int])(1)
var e = Id[func(int) int](Id)(1)`,
	`func Id[T any](x T) T { return x }
type T struct{ f func(int) int }
var a = T{Id}
var b = []func(int) int{Id, Id[int]}
var c = map[int]func(int) int{1: Id}
var d = [...]func(string) string{Id}`,
	`func Id[T any](x T) T { return x }
var ch chan func(int) int
func f() { ch <- Id }
func g() { var x, y func(int) int = Id, Id; _, _ = x, y }
func h() { var x [1]func(int) int; x[0] = Id; _ = x }`,
	// Generic functions where no value or call fits.
	`func Id[T any](x T) T { return x }
var a = Id == nil
var b = []any{Id}
var c, d = Id, Id
func f() { Id; go Id(1); defer Id[int](1) }
var e = Id.x
var g = &Id`,
	`func f[P any]() {}
type T f[int]
var a f
var b []f[int]
func g() { f() }
func h() { f[int]() }`,
	// Instantiation cycles through generic functions.
	`func f[P any]() { f[[]P]() }
func g[P any]() { g[P]() }
func h[P any](x P) { h([]P{x}) }
func i[P any]() { type L struct{ x P }; i[*L]() }`,
	`func a[P any]() { b[*P]() }
func b[Q any]() { a[[]Q]() }`,
	`func f[P any]() { type L []P; type M L; f[M]() }
func g[P any]() { func() { type L []P; g[L]() }() }`,
	// Type parameters of nested scopes and local types in generic functions.
	`func f[P any](x P) func() P { return func() P { return x } }
var a = f(1)()
func g[P any]() P { type L int; var l L; _ = l; var p P; return p }
var b = g[string]()`,
	// Calls whose result type still has type parameters.
	`func f[P any]() P { var p P; return p }
var a = f
var b = f()
var c = f[int]() + 1
func g[P any](x P) []P { return nil }
var d = len(g(1))
var e = g[string]`,
	// Generic functions with variadic parameters and multiple results.
	`func f[P any](x ...P) []P { return x }
var a = f[int]
var b = f(1, 2)
var c = f[int]()
var d = f[string]([]string{}...)
var e = f(nil)
func g[P any](x P) (P, error) { return x, nil }
var h, i = g(1)
var j = g(g(1))`,
	`func two() (int, string) { return 0, "" }
func f[P, Q any](x P, y Q) Q { return y }
var a = f(two())
func g[P any](x ...P) {}
var b = g(two())`,
	// Arguments that are generic functions with type arguments in
	// part, after an argument that is none or beside another, and a
	// callee with a type argument in part that does not satisfy.
	`func f[A, B any](A, func(B)) {}
func g[P any, Q ~[]P](P) {}
func _() { f(1, g[int]) }
func h[A, B any](func(A), func(B)) {}
func _() { h(g[int], g[string]) }
func k[P ~int, Q any](Q) {}
func _() { k[string](1) }
type S interface{ M() }
func m[P S, Q any](Q) {}
func _() { m[int](1) }`,
}

// genericCallPackages are packages of their own for generic calls:
// several files, and functions of another package.
var genericCallPackages = [][]string{
	{`package p

import "q"

var a = q.G(1)
var b = q.G[string]
var c func(int) int = q.G
var d = q.H(1, 2)
var e = q.G[int, int]
var f q.G
`, ":q", `package q

func G[P any](x P) P { return x }
func H[P ~int](x ...P) P { return x[0] }
`},
	{"package p\n\nvar a = f(1)\n", "package p\n\nfunc f[P any](x P) P { return x }\n"},
	{"package p\n\nfunc Id[T any](x T) T { return x }\n\nvar a func(int) int = Id\n", "//go:build go1.21\n\npackage p\n\nvar b func(int) int = Id\n\nfunc g(f func(int) int) {}\n\nvar c = g(Id)\n"},
}

// genericCallVersions are packages that call generic functions in a
// language version before inference from targets and arguments.
const genericCallVersions = `package p

func Id[T any](x T) T { return x }

func Apply[T any](f func(T) T, x T) T { return f(x) }

var a func(int) int = Id

var b = Apply(Id, 1)

var c = Apply(Id[int], 1)

var d = Id(1)

var e = Id[int]

func f() { var x func(string) string; x = Id; _ = x }

func g() func(int) int { return Id }

func Two[T, U any](x T) U { var u U; return u }

var h func(int) string = Two[int]

func Both[T any](f, g func(T) T, x T) T { return x }

var i = Both(Id, Id, 1)

var j = Apply(Two[int], 1)

func Meth[T any](x interface{ m() T }) T { return x.m() }

type S struct{}

func (S) m() int { return 0 }

var k = Meth(S{})
`
