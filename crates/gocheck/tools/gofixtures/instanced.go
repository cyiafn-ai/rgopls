package main

// instanced are declarations of one file of package p that give
// generic types their type arguments: what an instance is under its
// name, what Go checks of the arguments, and when.
var instanced = []string{
	// An instance as the type of a variable, a field, a parameter and
	// a result, and its members.
	`type T[P any] struct{ a P; b []P }
var x T[int]
var y = x.a
var z = x.b[0]
var _ string = x.a
type S struct{ f T[string]; g *T[*int] }
var s S
var _ = s.f.a + "a"
var _ = *s.g.a + 1
func f(t T[bool]) (r T[[]int]) { _ = t.a && true; return r }`,
	// Composite literals and conversions of instances.
	`type T[P any] struct{ a P; b []P }
var x = T[int]{a: 1, b: []int{2}}
var y = T[string]{"a", nil}
var _ = T[int]{a: "a"}
var _ = T[int]{1}
var _ = []T[int]{{a: 1}, {2, nil}}
var _ = map[string]T[bool]{"a": {a: true}}
var _ = &T[int]{}
var _ = T[int](x)
var _ = T[string](x)
type U[P any] T[P]
var _ = U[int](x)
var _ = U[string](x)`,
	// The same instance written twice is one type, and other type
	// arguments are another.
	`type T[P any] struct{ a P }
var x T[int]
var y T[int] = x
var z T[string] = x
type I = int
var w T[I] = x
var v T[(int)] = x
var _ = x == y
var _ = x == z
var u *T[int] = &y
var _ []T[int] = []T[string]{}`,
	// Instances of types of every kind, and what each allows.
	`type N[P any] int
type S[P any] []P
type A[P any] [3]P
type M[K comparable, V any] map[K]V
type C[P any] chan P
type F[P, Q any] func(P) Q
type Ptr[P any] *P
var n N[string]
var _ = n + 1
var _ = n << 2
var _ = n == 3
var _ = -n
var s S[int]
var _ = s[0] + len(s)
var _ = s[1:2]
var _ = append(s, 1, 2)
var _ = append(s, "a")
var a A[string]
var _ = a[2] + a[3]
var _ = len(a)
const _ = len(a)
var m M[string, bool]
var _ = m["a"] && m[1]
var c C[int]
var _ = <-c + 1
var f F[int, string]
var _ = f(1) + "a"
var _ = f("a")
var p Ptr[int]
var _ = *p + 1
func g() {
	for i, v := range s { _, _ = i, v + 1 }
	for k, v := range m { _, _ = k + "a", !v }
	for v := range c { _ = v + 1 }
	for i := range n { _ = i + 1 }
	for i, v := range a { _, _ = i, v + "a" }
	c <- 1
	c <- "a"
	delete(m, "a")
	delete(m, 1)
	close(c)
	n++
	s[0] += 1
	m["a"] = true
	_ = make(S[int], 1)
	_ = make(M[string, int])
	_ = make(C[int], 1)
	_ = make(N[int])
	_ = new(N[int])
	_ = cap(s) + cap(a)
	clear(m)
	clear(s)
	_ = min(n, 1)
	copy(s, s)
}`,
	// Too few and too many type arguments, and a generic type that
	// is written in parentheses, which is no instance.
	`type V[P interface{ m() }, Q any] [2]P
var _ V[int, string]
var _ V[int]
var _ V[int, int, int]`,
	`type V[P, Q any] [2]P
var _ (V)[int, int]`,
	`type V[P any] [2]P
var _ = (V)[int]{}`,
	// Type arguments that do not satisfy their constraints: each
	// kind of constraint and what Go says.
	`type M interface{ m() }
type T1[P M] struct{}
type T2[P ~int] struct{}
type T3[P int | string] struct{}
type T4[P comparable] struct{}
type T5[P interface{ ~int; m() }] struct{}
type T6[P interface{ comparable; m() }] struct{}
type T7[P error] struct{}
type T8[P interface{ int; string }] struct{}
type T9[P any] struct{}
type I int
func (I) m() {}
type J int
func (*J) m() {}
var _ T1[int]
var _ T1[I]
var _ T1[J]
var _ T1[*J]
var _ T1[M]
var _ T1[any]
var _ T2[int]
var _ T2[I]
var _ T2[string]
var _ T2[any]
var _ T3[int]
var _ T3[I]
var _ T3[string]
var _ T3[bool]
var _ T4[int]
var _ T4[[]int]
var _ T4[any]
var _ T4[struct{ f func() }]
var _ T4[M]
var _ T5[I]
var _ T5[int]
var _ T5[J]
var _ T6[I]
var _ T6[M]
var _ T6[*J]
var _ T7[error]
var _ T7[int]
var _ T8[int]
var _ T9[int]
var _ T9[M]
var _ T9[T9[int]]`,
	// The second argument fails, the error is at it, and only the
	// first failure is reported.
	`type T[P ~int, Q ~string, R any] struct{}
var _ T[int, int, int]
var _ T[string, int, int]
var _ T[
	int,
	bool,
	string,
]`,
	// Constraints that name other type parameters of the list.
	`type T[P any, Q interface{ ~[]P }] struct{}
var _ T[int, []int]
var _ T[int, []string]
type S []int
var _ T[int, S]
var _ T[string, S]
type U[P interface{ m() Q }, Q any] struct{}
type X int
func (X) m() string { return "" }
var _ U[X, string]
var _ U[X, int]
type V[P Q, Q any] struct{}
type W[P interface{ *Q }, Q any] struct{}
var _ W[*int, int]
var _ W[*int, string]
var _ W[int, int]`,
	// A constraint that names its own type parameter and the generic
	// type.
	`type T[P interface{ m(P) }] struct{}
type X int
func (X) m(X) {}
type Y int
func (Y) m(int) {}
var _ T[X]
var _ T[Y]
type U[P interface{ m() U[P] }] struct{}
type Z int
func (Z) m() U[Z] { return U[Z]{} }
var _ U[Z]
var _ U[X]`,
	// Type arguments that are interfaces with type sets, and type
	// parameters as arguments inside a generic type.
	`type C interface{ ~int | ~string }
type T[P C] struct{ f P }
type U[Q C] struct{ t T[Q] }
type V[Q any] struct{ t T[Q] }
type W[Q ~int] struct{ t T[Q] }
type X[Q ~int | ~bool] struct{ t T[Q] }
type Y[Q interface{ ~int; m() }] struct{ t T[Q] }
var _ T[C]
var _ T[interface{ ~int }]
var _ T[interface{ m() }]`,
	// comparable as a constraint for types that are comparable only
	// by the specification, which a file of go1.20 allows.
	`type T[P comparable] struct{}
type I interface{ m() }
var _ T[any]
var _ T[I]
var _ T[interface{ I }]
var _ T[struct{ a any }]
var _ T[[2]I]
var _ T[error]
var _ T[func()]
var _ T[struct{ a []int }]
type U[P interface{ comparable; m() }] struct{}
var _ U[I]`,
	// A value of a generic type that holds a value of itself, directly
	// and through type arguments.
	`type T[P any] T[P]
var x T[int]
type U[P any] struct{ u U[P] }
type V[P any] struct{ v [2]V[int] }
type W[P any] struct{ w *W[P]; s []W[P]; m map[string]W[P] }
type G[P any] struct{ f P }
type A struct{ g G[A] }
type B struct{ g G[*B] }
type C struct{ g G[G[C]] }
type D struct{ g G[[1]D] }
type E[P any] struct{ g G[E[P]] }
type F[P any] struct{ g G[P] }
type H struct{ f F[H] }`,
	// Go's own example: the type argument is looked at where the
	// instance was written.
	`var _ A[A[string]]
type A[P any] struct{ _ B[P] }
type B[P any] struct{ _ P }`,
	// Rings of generic types.
	`type A[P any] struct{ b B[P] }
type B[Q any] struct{ a A[Q] }
type C[P any] struct{ d D[[]P] }
type D[Q any] struct{ c *C[Q] }
type E[P any] F[*P]
type F[Q any] E[*Q]
type I[P any] interface{ J[P] }
type J[P any] interface{ I[P] }
type K[P any] interface{ m() K[P] }
type L[P any] [2]L[*P]`,
	// A ring that goes through a type that is not generic.
	`type G[P any] struct{ f P }
type S struct{ g G[T] }
type T struct{ s S }
type U struct{ g G[int]; u *U }
type V struct{ g G[W] }
type W struct{ g G[*V] }
type X struct{ g G[struct{ x X }] }`,
	// An instance that is asked for before the generic type is
	// declared to its end.
	`var x T[int]
var y = x.f
type T[P any] struct{ f P; g *U[P] }
type U[Q any] struct{ t T[Q]; h T[string] }
var _ = x.g.t.f + 1
var _ = x.g.h.f + "a"
var _ = x.g.h.g.t.f + 1`,
	// An instance in the declaration of its generic type: as the
	// operand of a conversion, in a length, and as a constraint.
	`type T[P any] struct{ f *T[int]; g [len(T[string]{}.h)]int; h [2]P }
type U[P U[int]] struct{}
type V[P interface{ m() V[P] }] struct{}
type W[P any] struct{ f func(W[P]) W[*P] }`,
	`import "unsafe"
type T[P any] struct{ a [unsafe.Sizeof(T[int]{})]int }`,
	`import "unsafe"
type T[P any] struct{ a [unsafe.Sizeof(U[int]{})]int }
type U[P any] struct{ b P }
var _ = unsafe.Sizeof(T[string]{})
const c = unsafe.Sizeof(U[int64]{}) + unsafe.Alignof(U[int8]{}) + unsafe.Offsetof(U[int]{}.b)
var _ [c]int = [10]int{}`,
	// Generic types that hand each other larger types without end,
	// reported only in a package without another error.
	`type T[P any] struct{ f *T[*P] }`,
	`type A[P any] struct{ b *B[[]P] }
type B[Q any] struct{ a *A[Q] }
type C[P any] struct{ c *C[P] }
type D[P, Q any] struct{ d *D[Q, P] }`,
	`type A[P any] struct{ b *B[P] }
type B[Q any] struct{ a *A[func(Q) interface{ m(map[Q]chan Q) }] }`,
	`type T[P any] struct{ f *T[*P] }
var x int = ""`,
	`type T[P, Q any] struct{ f *T[Q, struct{ a [2]P }] }`,
	`type T[P any] struct{ f *U[T[P]] }
type U[Q any] struct{ g *T[Q] }`,
	`type T[P any] interface{ m() T[[]P] }
type U[P any] interface{ m(interface{ n() U[*P] }) }`,
	`type T[P any] struct{ f *T[*P] }
var x T[int]
var _ = x.f.f.f.f.f
var _ int = x.f.f.f`,
	// Two rings, and a ring that starts late.
	`type A[P any] struct{ a *A[P]; b *B[P] }
type B[Q any] struct{ c *C[*Q] }
type C[R any] struct{ b *B[R] }
type D[P any] struct{ d *D[*P] }`,
	// A larger type of each kind, one to a package: the key and the
	// value of a map, a parameter and a result, a method and an
	// embedded instance of an interface, a field. An interface that
	// does not name the type parameter is no larger type.
	`type T[P comparable] struct{ f *T[*map[P]int] }`,
	`type T[P any] struct{ f *T[map[int]P] }`,
	`type T[P any] struct{ f *T[func(P)] }`,
	`type T[P any] struct{ f *T[func() P] }`,
	`type T[P any] struct{ f *T[interface{ m(P) }] }`,
	`type T[P any] struct{ f *T[interface{ m() }] }`,
	`type T[P any] struct{ f *T[struct{ a int; b P }] }`,
	`type T[P any] struct{ f *T[interface{ I[P] }] }
type I[Q any] interface{ m(Q) }`,
	`type T[P any] struct{ f *T[interface{ m() P; n(P) }] }`,
	// Two type parameters in one type argument and across two: the
	// ring that Go reports is the one its walk meets first.
	`type T[P, Q any] struct{ f *T[func(P) Q, func(Q) P] }`,
	`type T[P comparable, Q any] struct{ f *T[P, map[P]Q] }`,
	`type T[P any, Q comparable] struct{ f *T[map[Q]P, Q] }`,
	`type T[P any] struct{ f *T[struct{ a P; b *P }] }`,
	`type T[P, Q any] struct{ f *T[struct{ a Q; b P }, struct{ a P; b Q }] }`,
	// A field of the type of a type parameter before the field that
	// holds the generic type or an instance of it: the walk goes on
	// behind the type parameter, in the nest it had before.
	`type T[P any] struct{ a P; b T[P] }`,
	`type T[P any] struct{ a P; b *T[P]; c [1]T[int] }
type U[P, Q any] struct{ a Q; b P; c U[Q, P] }`,
	`type T[P any] struct{ a P; b S }
type S struct{ t T[int] }`,
	`type T[P any] struct{ a P; b P }
type S struct{ t T[S] }
type R struct{ t T[int]; u T[R] }`,
	// An interface whose type set is computed inside the one of
	// another, which then needs an instance that is not expanded:
	// what Go finds in the inner one, methods of one name, is
	// reported once.
	`var o Out
var _ = o.n
type G[P any] interface{ n() }
type In interface{ A; B }
type A interface{ m() }
type B interface{ m(int) }
type Out interface{ In; G[int] }`,
	`var o2 Out2
var _ = o2.m
var o Out
var _ = o.n
type G[P any] interface{ n() }
type In interface{ A; B }
type A interface{ m() }
type B interface{ m(int) }
type Out2 interface{ In }
type Out interface{ Out2; G[int] }`,
	`var o Out
var _ = o.n
type G[P any] interface{ n(); In }
type In interface{ A; B }
type A interface{ m() }
type B interface{ m(int) }
type Out interface{ interface{ In; G[string] }; G[int] }
var _ interface{ In; G[bool] }`,
	`type G[P any] interface{ n() P }
type S struct{ Out }
var s S
var _ = s.n() + s.k
type In interface{ A; B; int }
type A interface{ m(); k() }
type B interface{ m(int); k() int }
type Out interface{ In; G[int] }`,
	`var o2 Out2
var _ = o2.m
var o Out
var _ = o.n
type G[P any] interface{ n() }
type In interface{ A; B }
type A interface{ m() }
type B interface{ m(int) }
type New interface{ k() }
type Out2 interface{ In }
type Out interface{ Out2; New; G[int] }`,
	// A generic interface with two methods of one name: Go reports
	// them for the interface of each instance again, which it makes
	// with the instance as the receiver of the methods.
	`type U[P any] interface{ n(); n() }
var _ U[int]
var _ U[string]`,
	`type U[P any] interface{ y() int; y(int) }
type A U[int]
var _ interface{ U[string]; m() }`,
	// An element that an old file may not have: reported for the
	// generic interface, and not again for the interface of an
	// instance, which has no places for its elements.
	`type T struct{ n int }
type U[Q any] interface{ ~T | int; n() }
type A[P U[string]] int
var _ interface{ U[bool] }`,
	// A constraint that is an instance of a generic interface: its
	// type set is computed where the type under the type parameter
	// is first asked for, here for an embedded field, and what is
	// wrong with it is reported there.
	`type T[Q any] interface{ x(int); x() }
type B[P T[P]] struct{ P }
type C[P T[P]] struct{ *P }
var _ interface{ int } = nil`,
	`type B[P T[P]] struct{ P }
var _ interface{ int } = nil
type T[Q any] interface{ x(int); x() }`,
	// A type argument that is an alias on the way to its own
	// declaration: Go cannot write it for the hash of the instance
	// and panics.
	`type U T
type T = []V
type V []A[T]
type A[P any] struct{}`,
	// The receiver of a method is an alias of an instance of the
	// generic type that is declared as that alias: Go does not come
	// back.
	`type A[P any] V
type V = A[int]
func (*V) x() {}`,
	// A defined type on the way to a name that is declared as
	// itself in parentheses: the walk that finds what is under a
	// type, the same for instances, meets the name twice.
	`type V U
const h = <-chan func(x, y T) (z U)(U(b))
type U (U)`,
	`type V U
type U (U)
var _ = V(1)`,
	// A conversion to an instance of a generic type that is declared
	// as a larger instance of itself: Go never finds what is under
	// it.
	`type T[P any] T[[]P]
var _ = T[*int](nil)`,
	// An alias of an instance that holds the type that holds the
	// alias: Go looks at the instance for the alias too.
	`type T[P any] struct{ a P }
type A = T[S]
type S struct{ a A }`,
	`type T[P any] struct{ a P }
type S struct{ a A }
type A = T[S]`,
	`type A = T[A]
type T[P any] struct{ a P }`,
	`type T[P any] struct{ a P }
type A = [2]T[S]
type S struct{ a A; b T[S] }`,
	// A type that holds itself behind a field whose type holds
	// itself too: the walk for the type ends at the first, and only
	// the walk for an alias of the type, or of an instance of it,
	// comes to the second.
	`type U struct{ b B; U }
type B struct{ y T }
type T struct{ b B }
type V = U`,
	`type U struct{ b B; U }
type B struct{ y T }
type T struct{ b B }`,
	`type G[P any] struct{ b B; g G[P] }
type B struct{ y T }
type T struct{ b B }
type V = G[int]
type W = []G[string]`,
	// Generic interfaces: their methods on an instance, and values
	// that implement an instance.
	`type I[P any] interface{ m(P) P }
type X int
func (X) m(int) int { return 0 }
type Y int
func (Y) m(string) string { return "" }
var a I[int] = X(0)
var b I[int] = Y(0)
var c I[string] = Y(0)
var _ = a.m(1) + 1
var _ = c.m(1)
var _ = a.n
var _ I[int] = c
var _ = a == a
var _ = a == c
var _, _ = a.(X)
var _, _ = a.(Y)
var _ = a.(I[string])
var _ any = a
func f() {
	switch a.(type) {
	case X, I[int], I[int]:
	case Y:
	case I[string]:
	}
}`,
	// The type sets of instances of a generic interface, computed
	// when the instance is asked and when the package is cleaned up.
	`type E interface{ m() int }
type I[P any] interface {
	m(P)
	E
}
var x I[int]
var y = x.m
var z I[string]`,
	`type E interface{ m() int }
type I[P any] interface {
	m(P)
	E
}
var z I[string]
var x I[int]
type J[P any] interface {
	I[P]
	n()
}
var _ J[bool]
var w J[int]
var _ = w.n`,
	`type I[P any] interface{ m(); n(P) }
type J[P any] interface{ I[P]; m(); n(P) }
type K[P any] interface{ I[P]; n(int) }
var _ J[int]
var _ K[int]
var k K[string]
var _ = k.n
var _ K[string]`,
	// An interface with a type set as an instance outside a
	// constraint, and as a constraint.
	`type C[P any] interface{ ~[]P }
var x C[int]
type T[Q C[int]] struct{}
var _ T[[]int]
var _ T[[]string]
type U[E any, S C[E]] struct{}
var _ U[int, []int]
var _ U[int, []bool]
type V interface{ C[int] }
type W struct{ C[int] }
var _ = []C[string]{}`,
	// A type parameter as an embedded element of a generic interface
	// and as a term.
	`type I[P any] interface{ P }
type J[P any] interface{ ~int | P }
type K[P any] interface{ []P | map[P]int }
var _ I[int]
var _ K[int]
type T[Q K[string]] struct{}
var _ T[[]string]
var _ T[map[string]int]
var _ T[[]int]`,
	// Methods of a generic type whose receiver names no type
	// parameter, through an instance.
	`type T[P any] struct{ a P }
func (T) m() {}
func (*T) n() int { return 0 }
var x T[int]
var _ = x.m
var _ = x.n()
var _ = T[int].m
var _ interface{ m() } = x`,
	// An embedded instance and the members it brings.
	`type T[P any] struct{ a P; b int }
type S struct {
	T[string]
	c int
}
type R struct{ *T[int] }
type Q struct { T[int]; T[string] }
var s S
var _ = s.a + "a"
var _ = s.T.b
var _ = S{T: T[string]{a: "a"}}
var _ = S{T[string]{}, 1}
var r R
var _ = r.a + 1
var q Q
var _ = q.a
type E[P any] struct{ T[P]; U[P] }
type U[P any] struct{ a, c P }
var e E[int]
var _ = e.a
var _ = e.c + e.b`,
	// Instances as keys of maps and as cases: comparable or not by
	// what is under them.
	`type T[P any] struct{ a P }
var _ map[T[int]]int
var _ map[T[[]int]]int
var _ map[T[func()]]int
type S[P any] []P
var _ map[S[int]]int
var a, b T[[]int]
var _ = a == b
var c, d T[string]
var _ = c == d
var _ = c < d
func f(x any) {
	switch x {
	case c, a:
	}
	switch x.(type) {
	case T[int], T[string]:
	case T[int]:
	}
}`,
	// Type assertions with instances of defined types.
	`type T[P any] struct{ a P }
func (T) m() {}
type I interface{ m() }
type J interface{ n() }
var i I
var j J
var _ = i.(T[int])
var _ = j.(T[int])
var _, _ = i.(*T[int])
var x any
var _ = x.(T[string]).a + "a"`,
	// Type arguments that are no types or invalid, and type arguments
	// for what is no generic type.
	`type T[P any] struct{ a P }
var _ T[undefined]
var _ T[1]
var _ T[x]
var x int
var _ T[T]
var _ T[[]T]
var _ T[int][string]
var _ = T[int]{}[0]
var _ int[int]
type N int
var _ N[int]
var _ T[N[int]]
var _ T[T[int]]
var _ T[*T[T[string]]]`,
	// Instances in every place of a body.
	`type T[P any] struct{ a P }
type S[P any] []P
func f(x T[int], y ...S[string]) (T[bool], error) {
	var a T[int] = x
	b := T[string]{a: "a"}
	var c S[int]
	c = append(c, x.a)
	for _, v := range y {
		_ = v[0] + b.a
	}
	if (T[int]{}) == a {
	}
	type L[Q any] struct{ t T[Q] }
	var l L[int]
	_ = l.t.a + 1
	var _ L[string] = l
	_ = func(t T[int]) S[int] { return S[int]{t.a} }(a)
	return T[bool]{true}, nil
}`,
	// Generic types that a body declares, and their instances.
	`func f() {
	type T[P any] struct{ a P; next *T[P] }
	var x T[int]
	_ = x.next.next.a + 1
	type U[P ~int] []P
	var _ U[string]
	var _ U[int, int]
	type V[P any] struct{ v V[P] }
	type W[P any] struct{ w *W[*P] }
	var _ W[int]
}`,
	// An instance as the type of a constant and in constant
	// expressions.
	`type N[P any] int
const c N[string] = 1
const d = c + 2
var _ [d]int
const e N[int] = c
type S[P any] string
const s S[int] = "a" + "b"
var _ = len(s)
const _ = len(s)
type B[P any] struct{}
const b B[int] = B[int]{}`,
	// What is under an instance in messages and conversions.
	`type N[P any] int
type S[P any] []P
var n N[int]
var s S[int]
var _ = n + "a"
var _ = n + s
var _ = n(1)
var _ = s.x
var _ = s[n]
var _ = s["a"]
var _ int = n
var _ N[string] = n
var _ = N[string](n)
var _ = S[string](s)
var _ = []int(s)
var _ = S[int]([]int{})
var _ S[int] = []int{}
var _ = float64(n)
var _ = string(n)
var _ = *n
var _ = &n
var _ = !n
var _ = <-s
var _ = n.(int)`,
	// Pointers to instances and methods through them.
	`type T[P any] struct{ a P }
var p *T[int]
var _ = p.a + 1
var _ = (*p).a
var q **T[int]
var _ = q.a
var _ = (*q).a
var _ = new(T[string]).a + "a"`,
	// Instances of instances of every depth in one type.
	`type T[P any] struct{ a P }
type U[P, Q any] struct{ a T[P]; b T[T[Q]] }
var u U[int, string]
var _ = u.a.a + 1
var _ = u.b.a.a + "a"
var _ U[T[int], U[int, int]]
var v U[U[int, bool], []U[string, string]]
var _ = v.a.a.a.a + 1
var _ = v.b.a.a[0].b.a.a + "a"`,
	// The same instance through an alias of the generic type and
	// through aliases of the arguments.
	`type T[P any] struct{ a P }
type A = T
type I = int
type S = string
var x A[int]
var y T[I] = x
var _ T[S] = x
var _ A[S] = T[string]{}
type B = T[int]
var _ B = x
var _ = B{a: 1}
var _ B[int]`,
	// A blank type parameter, and type parameters that hide the type.
	`type T[_ any] struct{ a int }
var _ T[string]
type U[_, _ any] int
var _ U[int, int]
var _ U[int]
type V[V any] struct{ a V }
var _ V[int]
type W[int any] struct{ a int }
var w W[string]
var _ = w.a + "a"`,
	// An instance whose generic type is invalid or leads to an error.
	`type T[P any] undefined
var x T[int]
var _ = x.a
type U[P any] struct{ a undefined; b P }
var u U[int]
var _ = u.b + 1
var _ = u.a
type V[P undefined] struct{ a P }
var _ V[int]
type W[P any] [undefined]P
var _ W[int]`,
	// A generic type with a type parameter as its declared type.
	`type T[P any] P
var x T[int]
var _ = x + 1
type U[P any] *P
var u U[int]
var _ = *u + 1`,
	// An instance of a generic type in a constraint position of
	// another, checked late.
	`type C[P any] interface{ m() P }
type T[P C[int]] struct{}
type X int
func (X) m() int { return 0 }
type Y int
func (Y) m() string { return "" }
var _ T[X]
var _ T[Y]
type U[P C[P]] struct{}
var _ U[X]
type Z int
func (Z) m() Z { return 0 }
var _ U[Z]
type V[P interface{ C[string]; ~int }] struct{}
var _ V[Y]
var _ V[X]`,
	// Type arguments with a trailing comma and in parentheses.
	`type T[P, Q any] struct{ a P; b Q }
var x T[int, string,]
var _ = x.a + 1
var y T[(int), ((string))]
var _ T[int, string] = y
var _ T[int,]`,
	// Variables that wait for an instance and its generic type.
	`var a = b.f
var b T[int]
type T[P any] struct{ f P }
var c = d.g.f
var d U[string]
type U[P any] struct{ g T[P] }
var e = len(f)
var f S[int]
type S[P any] [4]P
const g = len(f)`,
	// Instances in a struct that sizes need.
	`import "unsafe"
type T[P any] struct{ a int8; b P }
const a = unsafe.Sizeof(T[int8]{})
const b = unsafe.Sizeof(T[int64]{})
const c = unsafe.Offsetof(T[int32]{}.b)
const d = unsafe.Alignof(T[[2]int16]{})
var _ [a]int = [2]int{}
var _ [b]int = [16]int{}
var _ [c]int = [4]int{}
var _ [d]int = [2]int{}
type U[P any] struct{ u U[P] }
const e = unsafe.Sizeof(U[int]{})`,
	// Channels, functions and maps of instances, sent, called and
	// indexed.
	`type T[P any] struct{ a P }
var c chan T[int]
var _ = (<-c).a + 1
var f func(T[string]) T[bool]
var _ = f(T[string]{}).a && true
var _ = f(T[int]{})
var m map[T[int]]T[string]
var _ = m[T[int]{}].a + "a"
var _ = m[T[string]{}]
func g() {
	c <- T[int]{}
	c <- T[string]{}
	select {
	case x := <-c:
		_ = x.a + 1
	case c <- T[int]{1}:
	}
	go f(T[string]{})
	defer f(T[string]{"a"})
}`,
	// An instance where a value is expected, and a value where a
	// type argument is.
	`type T[P any] struct{ a P }
var _ = T[int]
var _ = T[int].a
var _ = T[int] + 1
var x []int
var _ = x[int]
var _ = T[x[0]]
func f() { T[int]; _ = T[int] }`,
	// Assignments between instances and what is under them.
	`type T[P any] struct{ a P }
type S[P any] []P
var x T[int]
var _ struct{ a int } = x
var _ T[int] = struct{ a int }{}
var _ T[int] = struct{ a string }{}
var s S[int]
var _ []int = s
var _ S[string] = s
var _ S[int] = nil
var _ T[int] = nil
var _ *T[int] = nil
var _ any = x
var _ interface{ m() } = x
var _ interface{ m() } = &x`,
	// A generic type whose constraint is an instance of itself or of
	// a later type.
	`type T[P U[int]] struct{}
type U[Q any] interface{ m() Q }
type X int
func (X) m() int { return 0 }
var _ T[X]
var _ T[int]
type V[P interface{ V[P] }] interface{ m() }
type W[P W[P]] interface{ m() }`,
	// Arguments of an instance that is never used again: still
	// verified.
	`type T[P ~int] struct{}
type S struct{ f T[string]; g []T[bool]; h func(T[float64]) }
var _ = T[string]{}
var _ = []T[bool]{}
func f(T[complex64]) (_ T[rune]) { var _ T[any]; return }
type A = T[string]
type B T[error]
type I interface{ m(T[[]int]) }`,
	// Instances as type arguments of built-in functions and in
	// conversions among arguments.
	`type S[P any] []P
type M[K comparable, V any] map[K]V
var _ = make(S[int], 1, 2)[0] + 1
var _ = make(M[string, int])["a"] + 1
var _ = make(M[[]int, int])
var _ = new(S[int])
var _ = *new(S[string])
var _ = len(S[int]{1, 2})
var _ = cap(S[int](nil))
var _ = append(S[int]{}, S[int]{1}...)
var _ = append(S[int]{}, S[string]{}...)
var _ = append([]int{}, S[int]{}...)`,
	// The names that Go keeps for instances: with a selector and with
	// several instances in one expression.
	`type T[P any] struct{ a P }
type U[P, Q any] map[P]Q
var _ = T[U[int, T[string]]]{}
var _ U[T[int], T[int]]
var _ = [](T[int]){}
var _ = [...]T[int]{{1}, {2}}`,
	// Labels of type arguments that are not valid: no instance.
	`type T[P, Q any] struct{}
var _ T[int, undefined]
var _ T[undefined, int]
var _ T[T, int]
var _ T[int, T[int, undefined]]`,
	// An instance of a generic type whose declaration has a cycle
	// through a constant.
	`type T[P any] [c]P
const c = len(T[int]{})
type U[P any] [d]P
const d = 2
var u U[int]
var _ = u[2]`,
	// A ring of values and instances.
	`type T[P any] struct{ a [len(x.a)]P }
var x T[int]`,
	`var x = T[int]{}.f
type T[P any] struct{ f [len(x)]P }`,
	// Type sets of constraints with instances, which need them
	// expanded.
	`type S[P any] []P
type C interface{ S[int] | S[string] }
type D interface{ ~int | S[int] }
type T[P C] struct{}
var _ T[S[int]]
var _ T[S[bool]]
var _ T[[]int]
type E interface{ S[int]; S[string] }
type U[P E] struct{}
var _ U[S[int]]
type F interface{ S[int] | S[int] }
type G interface{ ~[]int | S[int] }`,
	// Instances of an interface with methods as constraints and
	// embedded, with overlapping methods.
	`type I[P any] interface{ m() P }
type J interface{ I[int]; I[int] }
type K interface{ I[int]; I[string] }
type L interface{ I[int]; m() int }
type M interface{ I[int]; m() string }
var j J
var _ = j.m() + 1
var k K
var _ = k.m
var _ L = j
var _ J = L(nil)`,
	// A generic struct that embeds its type parameter or a pointer
	// to an instance.
	`type T[P any] struct{ P }
type U[P any] struct{ *U[P]; a P }
var u U[int]
var _ = u.U.U.a + 1
var _ = u.a
type V[P any] struct{ *P }
type W[P any] struct{ S[P] }
type S[P any] struct{ b P }
var w W[string]
var _ = w.b + "a"
var _ = w.S.b`,
	// What Go writes for an instance in each kind of message.
	`type T[P, Q any] struct{ a P; b Q }
var x T[int, string]
var _ int = x
var _ = x + 1
var _ = x.c
var _ = x()
var _ = x[0]
var _ = T[int, string]{c: 1}
var _ = T[int, string]{1}
var _ T[string, int] = x
var _ = len(x)
var y *T[[]int, map[string]bool]
var _ int = y
func f() { x = 1; x.a = "a"; for range x {} }`,
	// A conversion to an instance that has too few type arguments,
	// and a value of one in every place.
	`type A[P, U any] [2]U
var _ = A[uint8](1.5)
var _ = A[uint8]("a")
var x int
var _ = A[uint8](x)
var y A[int]
var _ = y + 1
var _ int = y
var _ A[string] = y
var _ = y[0]
var _ = y.f
var _ = len(y)`,
	// The sizes of instances that hold the type that asks for them,
	// by value and behind a pointer.
	`import "unsafe"
type S struct{ a [unsafe.Sizeof(G[S]{})]int }
type G[P any] struct{ f P }
type H[P any] struct{ f G[P]; g *P }
type R struct{ a [unsafe.Sizeof(H[R]{})]int }
var _ = unsafe.Sizeof(H[int]{})
type Q struct{ a [unsafe.Sizeof(G[*Q]{})]int }`,
	// A variable of an instance that gets a literal or a variable of
	// it: what is under the instance is asked where the value is
	// assigned.
	`type T[P any] struct{ a P }
var x T[int]
var y T[int] = x
var z T[int] = T[int]{}
var _ T[string] = T[int]{}
func f() { var v T[bool] = T[bool]{true}; v = T[bool]{}; _ = v }`,
	// Methods on an instance through aliases, through a pointer and
	// in parentheses.
	`type T[P any] struct{ a P }
type A = T[int]
type B = A
type C = *T[string]
type D = *A
func (A) m() {}
func (B) n() {}
func (*B) o() {}
func (C) p() {}
func (D) q() {}
func ((A)) r() {}
func (**A) v() {}
type E = **T[bool]
func (E) w() {}
type F = *B
func (*F) x() {}
type N T[int]
func (N) u() {}
var _ = T[int]{}.m`,
	// Two generic types that each stand for an instance of the other
	// with type arguments twice as large: Go never finds what is
	// under one.
	`type B[Q, P any] C[B[Q, Q], P]
type C[Q, P any] B[Q, *P]
var a B[int, int]
var b = a.f`,
	// An instance that substitution made as a term of an interface
	// and that nothing asked about before the checker let it go:
	// unpacking it computes the type set of an interface with the
	// instance itself as a term, and Go waits for its own lock.
	`type U[P, Q any] func(interface{ ~func() | U[Q, int]; m(P) })
type B U[string, bool]`,
	// Methods of a generic type that instances are asked for before
	// the declarations of the methods are read: Go reads each
	// declaration where the instance makes its method, and the
	// method of the instance has the instance for a receiver.
	`type U[P any] struct{ f P }
var d U[int]
var g = d.n
var h = (*U[string]).r
func (U) n(s string, t int) bool { return false }
func (*U) r() {}
type E struct{ U[bool] }
var e E
var k = e.n
var l = (&e).r`,
	// The same where the methods are needed for an interface, for
	// an assertion, for a name in other letters and for the key of
	// a literal.
	`type U[P any] struct{ f P }
var d U[int]
type I interface{ n(string) }
var _ I = d
var _ = I(d).(U[int])
var j interface{} = d
var _ = j.(interface{ n(int) })
func (U) n(s string) {}
func (U) N() {}
var _ = d.N2
var _ = U[int]{n: 1}`,
	// Two embedded instances that both have the method: Go reads the
	// declarations in the order of the fields.
	`type U[P any] struct{ f P }
type E struct {
	U[int]
	*V[string]
}
type V[P any] struct{ g P }
var e E
var a = e.n
var b = e.f
var c interface{ n(); m() } = e
var d = interface{}(nil).(interface{ k() })
func (V) n() {}
func (U) n() {}
func (U) m() {}
func (*V) k() {}`,
	// Variables and methods of instances that wait for each other.
	`type U[P any] struct{ f P }
var d U[int]
var a = d.n
var b = d.n()
func (U) n() int { return b }
func (x U) m() int { return a() }`,
	`type U[P any] struct{ f P }
var d U[int]
var a = d.n
func (U) n(x int) (r [len(a)]int) { return }
type W[P any] int
var w W[int]
var z = w.m
var y = w.q
func (W) m() int { return z() }
func (*W) q() { y() }`,
	// A method whose parameters ask an instance for that method: the
	// method has no receiver yet, and Go panics.
	`import "unsafe"
type U[P any] struct{ f P }
var d U[int]
func (U) n(x [unsafe.Sizeof(d.n)]int, y string) {}
var g = d.n`,
	// A conversion to a defined type whose instances never end, and
	// after it a literal of a type that leads back to itself: Go
	// hangs at the first.
	`type V[_ x, int chan Q,] T
type T V[struct{}, func(...int)]
var h = <-T(c)
var g, h = e << d != <-e == [T(2)](*int)(e)`,
	// A constraint that names an instance of its own generic type
	// with a larger type argument: once the checker has let the
	// first instance go, each expansion makes the next inside
	// itself, and Go goes on for longer than anyone waits.
	`type B[T any] interface{ m(interface{ ~B[struct{ T }] }) }`,
	`func f() {
	type B[T ~[]T[P]] interface{ Error(_ interface{ T; ~B[struct{ T }] | ~B[*P,] }) }
}`,
}

// instancePackages are packages with instances where the version of
// Go matters or that span files and packages.
var instancePackages = [][]string{
	// comparable for a type that is comparable only by the
	// specification: allowed from go1.20 on, by the version of the
	// file that writes the instance.
	{"//go:build go1.21\n\npackage p\n\ntype T[P comparable] struct{}\n\ntype I interface{ m() }\n\nvar _ T[any]\n\nvar _ T[I]\n\nvar _ T[struct{ a any }]\n",
		"package p\n\nvar _ T[any]\n\nvar _ T[I]\n\nvar _ T[[1]I]\n\nvar _ T[int]\n\nvar _ T[[]int]\n"},
	// Instances of generic types of another package: fields, methods,
	// constraints and what Go says of the arguments.
	{"package p\n\nimport \"q\"\n\nvar a q.T[int]\n\nvar _ = a.A + 1\n\nvar _ = a.b\n\nvar b = q.T[string]{A: \"a\"}\n\nvar _ q.T[int] = b\n\nvar _ q.U[int, bool]\n\nvar _ q.U[bool, int]\n\nvar _ q.U[q.N, q.T[q.N]]\n\nvar _ q.Pub[q.N]\n\nvar _ q.Pub[int]\n\nvar f q.Fn[string]\n\nvar _ = f(\"a\") + \"b\"\n\nvar _ q.T[int, int]\n\nvar _ (q.T)[int]\n",
		":q", depGeneric},
	{"package p\n\nimport \"q\"\n\ntype S struct{ q.T[int] }\n\nvar s S\n\nvar _ = s.A + 1\n\nvar _ = s.v\n\ntype R struct{ t q.T[R] }\n\ntype G[P any] struct{ t q.T[G[P]] }\n\ntype H[P any] struct{ t *q.T[H[*P]] }\n\nvar _ map[q.T[int]]int\n\nvar _ map[q.T[[]int]]int\n\nvar _ = q.T[int]{} == q.T[int]{}\n",
		":q", depGeneric},
	// Instances that another package made, held against the ones of
	// this package.
	{"package p\n\nimport \"q\"\n\nvar a q.T[int] = q.X\n\nvar _ q.T[string] = q.X\n\nvar _ = q.X.A + 1\n\nvar _ = q.Y.A.A + \"a\"\n\nvar _ q.T[q.T[string]] = q.Y\n\nvar _ = q.Z.M(1) + 1\n\nvar _ q.I[int] = q.Z\n\nvar _ q.I[string] = q.Z\n\ntype X int\n\nfunc (X) M(int) int { return 0 }\n\nvar _ q.I[int] = X(0)\n\nvar _ q.I[bool] = X(0)\n\nvar _ = q.F(a)\n\nvar _ = q.F(q.T[string]{})\n",
		":q", "//go:build go1.18\n\npackage q\n\ntype T[P any] struct{ A P }\n\ntype I[P any] interface{ M(P) P }\n\nvar X T[int]\n\nvar Y T[T[string]]\n\nvar Z I[int]\n\nfunc F(T[int]) T[bool] { return T[bool]{} }\n"},
	// A package whose generic types hand larger types on without end
	// through the types of another: only its own type parameters
	// count.
	{"package p\n\nimport \"q\"\n\ntype A[P any] struct{ f *A[q.T[P]] }\n\ntype B[P any] struct{ f q.T[*B[P]] }\n\ntype C[P any] struct{ f *q.L[C[P]] }\n",
		":q", "//go:build go1.18\n\npackage q\n\ntype T[P any] struct{ A P }\n\ntype L[P any] struct{ next *L[*P] }\n"},
	// An instance written in two files of different versions, and a
	// generic type declared in an old file.
	{"package p\n\ntype T[P any] struct{ a P }\n\nvar x T[int]\n\ntype C[P comparable] struct{}\n\nvar _ C[any]\n",
		"//go:build go1.21\n\npackage p\n\nvar y T[int] = x\n\nvar _ = y.a + 1\n\nvar _ C[any]\n\nvar _ C[func()]\n"},
	// Two packages with generic types of one name: the instances are
	// told apart in messages.
	{"package p\n\nimport (\n\t\"q\"\n\tother \"x/q\"\n)\n\nvar a q.T[int]\n\nvar b other.T[int] = a\n\nvar _ q.T[other.T[int]] = a\n",
		":q", "//go:build go1.18\n\npackage q\n\ntype T[P any] struct{ A P }\n", ":x/q", "//go:build go1.18\n\npackage q\n\ntype T[P any] []P\n"},
}

// versioned is a package written by hand that is recorded at one Go
// version of its own: what it shows lies between go1.12 and the
// newest version, where the others are recorded.
type versioned struct {
	version string
	files   []string
}

// comparableByTheSpec gives a type parameter with the constraint
// comparable types that are comparable only by the specification,
// which satisfy it from go1.20 on.
const comparableByTheSpec = "package p\n\ntype T[P comparable] struct{}\n\ntype I interface{ m() }\n\nvar _ T[any]\n\nvar _ T[I]\n\nvar _ T[struct{ a any }]\n\nvar _ T[int]\n\nvar _ T[[]int]\n"

// versionedPackages are the packages of a version of their own.
var versionedPackages = []versioned{
	{"go1.18", []string{comparableByTheSpec}},
	{"go1.19", []string{comparableByTheSpec}},
	{"go1.20", []string{comparableByTheSpec}},
	{"go1.19", []string{genericCallVersions}},
	{"go1.20", []string{genericCallVersions}},
	{"go1.21", []string{genericCallVersions}},
	{"go1.20", []string{"package p\n\nfunc f[P comparable]() {}\n\nvar _ = g\n", "//go:build go1.21\n\npackage p\n\nfunc g() { f[any](); var _ func() = f[any] }\n"}},
	{"go1.20", []string{"//go:build go1.21\n\npackage p\n\nfunc f[P comparable]() {}\n\nvar _ = g\n", "package p\n\nfunc g() { f[any](); var _ func() = f[any] }\n"}},
	{"go1.17", []string{genericCallVersions}},
	{"go1.26", []string{"package p\n\ntype T struct{}\n\nfunc (T) m[P any](x P) P { return x }\n\nvar _ = T{}.m(1)\n"}},
	{"go1.26", []string{"package p\n\ntype T struct{}\n\nvar _ = T{}.m(1)\n", "//go:build go1.27\n\npackage p\n\nfunc (T) m[P any](x P) P { return x }\n"}},
}
