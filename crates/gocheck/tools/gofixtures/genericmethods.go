package main

// genericMethods are declarations of one file of package p with methods
// that have type parameters of their own, which Go 1.27 allows: calls
// with type arguments given and inferred, method values and
// expressions, bounds that name the receiver's type parameters, and
// what such a method does not satisfy.
var genericMethods = []string{
	// Calls, values and expressions of a generic method.
	`type T struct{}
func (T) m[P any](x P) P { return x }
var a = T{}.m(1)
var b = T{}.m[string]("x")
var c = T.m[int]
var d = T{}.m[bool]
var e func(int) int = T{}.m
var f = T{}.m
var g = T.m
var h = T{}.m[int, int](1)
var i = T{}.m[]`,
	// A generic method of a generic type.
	`type L[T any] []T
func (l L[T]) Map[U any](f func(T) U) []U {
	var r []U
	for _, x := range l {
		r = append(r, f(x))
	}
	return r
}
var r = L[int]{1}.Map(func(i int) string { return "" })
var s = L[string]{}.Map[int](func(string) int { return 0 })
var t []bool = L[int]{}.Map(func(int) string { return "" })`,
	// A bound that names a type parameter of the receiver.
	`type G[T any] struct{}
func (G[T]) M[P interface{ ~*T }](p P) T { return *p }
var _ = G[int]{}.M[*int]
var _ = G[int]{}.M[*string]
func f() {
	var x int
	_ = G[int]{}.M(&x)
	var y string
	_ = G[int]{}.M(&y)
}`,
	// What a generic method does not satisfy.
	`type I interface{ m(int) int }
type T struct{}
func (T) m[P any](P) P { var p P; return p }
var _ I = T{}
var _ = I(T{})
func g[X I](x X) {}
func h() { g(T{}); g[T](T{}) }
var _ = T{}.(I)
var x any = T{}
var _ = x.(I)`,
	// A generic method without a body, and names with rules of their own.
	`type T struct{}
func (T) m[P any]()
func (T) init[P any]() {}
func (T) main[P any]() {}
func (T) _[P any]() {}`,
	// Pointer receivers, embedding and addressability.
	`type T struct{}
func (*T) n[P any](P) {}
var _ = (*T).n[int]
var _ = T.n[int]
var _ = T{}.n[int]
var v T
func f() { v.n(1); v.n[string]("") }
type E struct{}
func (E) m[P any]() P { var p P; return p }
type S struct{ E }
var _ = S{}.m[int]() + 1
var _ = (&S{}).m[string]`,
	// Type parameters of the receiver and of the method with one name.
	`type G[T any] struct{}
func (G[T]) N[T any]() {}
func (g G[T]) O[U any](u U) (T, U) { var t T; return t, u }
func (G[T]) P[T2 any, T3 ~[]T2](T3) {}
var a, b = G[int]{}.O("s")
var _ = G[int]{}.P[int, []int]
var _ = G[int]{}.P[string]`,
	// Constraints, too many arguments, and a cycle of instances.
	`type T struct{}
func (T) c[P comparable](P) {}
func (T) r[P any]() { T{}.r[*P]() }
var _ = T{}.c[[]int]
var _ = T{}.c[int, int]
func f() { T{}.c([]int{}); T{}.c(1) }`,
	// Generic methods that call each other.
	`type L[T any] []T
func (l L[T]) A[U any](u U) U { return l.B[U](u) }
func (l L[T]) B[U any](u U) U { return l.C(u) }
func (L[T]) C[V any](v V) V { return v }
var _ = L[int]{}.A("x")
var _ int = L[string]{}.B(1)`,
	// Method sets and method expressions of instances.
	`type K[T comparable] map[T]int
func (k K[T]) Has[U ~struct{ x T }](u U) bool { _, ok := k[u.x]; return ok }
type S struct{ x string }
var _ = K[string]{}.Has(S{})
var _ = K[string].Has[S]
var _ = K[int]{}.Has(S{})
var _ func(K[string], S) bool = K[string].Has`,
	// Instantiation cycles through the methods of instances.
	`type G[T any] struct{}
func (G[T]) M[P any]() { var g G[int]; g.M[*P]() }
type H[T any] struct{}
func (H[T]) M[P any]() { var h H[*P]; h.M[int]() }
type K[T any] struct{}
func (k K[T]) M[P any](p P) { K[P]{}.M[*T](nil) }
func F[Q any]() { var g G[Q]; g.M[[]Q]() }`,
	`type K[T any] struct{}
func (K[T]) M[P any]() { K[P]{}.M[T]() }
type N[T any] struct{}
func (N[T]) M[P any]() { N[[]P]{}.M[T]() }`,
	// A generic method of an instance as an argument and in bounds.
	`type I interface{ m(int) }
type T struct{}
func (T) m[P any](int) {}
var _ I = T{}
var _ = interface{ m(int) }(T{})
type J[X any] interface{ m(X) }
func f[X J[int]]() {}
var _ = f[T]
func g[X interface{ m[P any](int) }]() {}
type U[A any] struct{}
func (U[A]) m[P interface{ ~[]A }](p P) A { return p[0] }
var _ = U[string]{}.m([]string{})
var _ = U[string]{}.m[[]int]
var u U[int]
var _ func([]int) int = u.m
func h[F any](f F) F { return f }
var _ = h(u.m[[]int])
func k[F func([]int) int](f F) {}
func _() { k(u.m) }`,
	// Inference does not unify a generic method with an interface's.
	`type T struct{}
func (T) m[Q any](int) {}
type R struct{}
func (R) m(int) {}
func g[P any](x interface{ m(P) }) {}
var _ = func() int { g(T{}); g(R{}); return 0 }()`,
}
