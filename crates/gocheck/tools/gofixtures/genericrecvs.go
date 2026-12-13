package main

// genericRecvs are declarations of one file of package p with methods
// whose receivers have type arguments: the type parameters they
// declare, their bounds, what is no generic type or no name between
// the brackets, and the methods of instances that bodies and values
// use.
var genericRecvs = []string{
	// Methods of a generic type, used through its instances.
	`type T[P any] struct{ f P }
func (t T[P]) Get() P { return t.f }
func (t *T[P]) Set(x P) { t.f = x }
var a T[int]
var b = a.Get()
func g() {
	a.Set(1)
	a.Set("x")
	var s T[string]
	s.Set("y")
	_ = s.Get() + 1
}`,
	// The type parameter hides the name of the type, and the receiver's.
	`type T[P any] int
func (T[T]) m() T { var x T; return x }
func (r T[r]) n() {}
func (T T[P]) o() {}
func (T T[T]) p() {}
func (t T[t]) q() t { return t }
var _ = T[int].m`,
	// Too few or too many type parameters.
	`type T[P, Q any] struct{}
func (T[P]) m() {}
func (*T[P, Q, R]) n() {}
func (T[P, Q]) o() {}
var _ = T[int, int].m
var _ = T[int, int]{}.o`,
	// What is no name between the brackets.
	`type T[P any] struct{}
func (T[int]) m() {}
func (T[[]P]) n() {}
func (*T[*P]) o() {}
func (T[P][Q]) r() {}
func (T[1]) s() {}
func (T[(P)]) t() {}`,
	// An index that does not parse.
	`type T[P any] struct{}
func (T[P Q]) m() {}`,
	// What is no generic type.
	`type N int
func (N[P]) m() {}
func (int[P]) n() {}
func (undefined[P]) o() {}
var a int
func (a[P]) p() {}
func (error[P]) q() {}
func (any[P]) r() {}`,
	// A generic alias, and an alias of an instance.
	`type T[P any] struct{}
type A[P any] = T[P]
func (A[P]) m() {}
type I = T[int]
func (I) n() {}
type B = T
func (B[P]) o() {}`,
	// Bounds that name the other type parameters of the type.
	`type T[P any, Q ~[]P] struct{}
func (T[X, Y]) m(y Y) X { return y[0] }
type C[P comparable] map[P]int
func (c C[K]) has(k K) bool { _, ok := c[k]; return ok }
func (c C[K]) bad(k []K) bool { return k == nil && c[k[0]] > 0 }
var _ = C[string]{}.has("a")
var _ = T[int, []int]{}.m([]int{1})`,
	// Blank type parameters and receiver names.
	`type T[P, Q any] struct{}
func (T[_, _]) m() {}
func (*T[_, Q]) n(q Q) {}
func (_ T[P, Q]) o(p P) {}
func (t T[_, Q]) p() Q { var q Q; return q }`,
	// Method values and expressions of instances.
	`type T[P any] struct{ x P }
func (t T[P]) m() P { return t.x }
func (t *T[P]) n(P) {}
var f = T[int].m
var g = (*T[string]).n
var h = T[int]{}.m
var i = T[int].n
var j func(T[bool]) bool = T[bool].m
var k = (&T[int]{}).n`,
	// Methods that call each other through the receiver.
	`type T[P any] struct{}
func (t T[P]) a() P { return t.b() }
func (t T[P]) b() P { var z P; return z }
func (t *T[P]) c() { t.a(); (*t).b(); t.d(1) }
func (t T[P]) d(P) {}`,
	// Instances that implement an interface, and those that do not.
	`type I interface{ M() int }
type T[P any] struct{}
func (T[P]) M() P { var p P; return p }
var _ I = T[int]{}
var _ I = T[string]{}
var _ I = &T[int]{}
type U[P any] struct{}
func (*U[P]) M() int { return 0 }
var _ I = U[int]{}
var _ I = &U[int]{}`,
	// A recursive type with pointer receivers.
	`type List[T any] struct {
	next *List[T]
	val  T
}
func (l *List[T]) Push(v T) *List[T] { return &List[T]{l, v} }
func (l *List[T]) Len() int {
	if l == nil {
		return 0
	}
	return 1 + l.next.Len()
}
var l = (*List[int])(nil).Push(1).Push(2).Len()`,
	// An instantiation cycle through a method.
	`type T[P any] struct{}
func (T[P]) m() { T[*P]{}.m() }
type U[P any] struct{}
func (U[P]) m() { U[P]{}.m() }
type V[P any] struct{}
func (V[P]) m() { var _ V[[]P] }`,
	// Receivers in parentheses and behind a pointer.
	`type T[P any] struct{}
func ((T[P])) m() {}
func (*(T[P])) n() {}
func (t (*T[P])) o() {}
func ((*T[P])) p() {}
func (**T[P]) q() {}`,
	// A method declared twice, and a field of the same name.
	`type T[P any] struct{ f P }
func (T[P]) m() {}
func (T[Q]) m() {}
func (*T[R]) f() {}
type U[P any] interface{ m() }
func (U[P]) n() {}`,
	// Local types, closures and statements on the receiver's type parameters.
	`type T[P any] []P
func (t T[P]) each(f func(P)) {
	type pair struct{ a, b P }
	var _ pair
	for _, x := range t {
		f(x)
	}
	g := func(p P) P { return p }
	_ = g
}
func (t T[P]) first() (P, bool) {
	if len(t) == 0 {
		var z P
		return z, false
	}
	return t[0], true
}`,
	// Promoted methods of an embedded instance.
	`type E[P any] struct{}
func (E[P]) m() P { var p P; return p }
func (*E[P]) n() {}
type S struct{ E[int] }
var _ = S{}.m() + 1
var _ = S{}.n
var _ = (&S{}).n
type G[P any] struct{ *E[P] }
func (g G[P]) o() P { return g.m() }`,
	// A bound that is a pointer to another type parameter.
	`type T[P any, Q interface {
	*P
	m()
}] struct{}
func (T[A, B]) f(b B) { b.m(); var a A; b = &a }
type N int
func (*N) m() {}
var _ = T[N, *N]{}.f
var _ = T[int, *int]{}.f`,
	// Instances that do not satisfy the constraint of the receiver's type.
	`type T[P int] struct{}
func (T[P]) m() {}
var _ T[string]
var _ = T[int]{}.m
var _ = T[string]{}.m`,
	// Method names with rules of their own.
	`type T[P any] struct{}
func (T[P]) init() {}
func (T[P]) main() {}
func (T[P]) _() {}
func (*T[P]) _() {}`,
	// Several receivers.
	`type T[P any] struct{}
func (a, b T[P]) m() {}
func (a T[P], b T[P]) n() {}
func (T[P], T[P]) o() {}`,
	// Receivers of generic types of several type parameters.
	`type M[K comparable, V any] map[K]V
func (m M[K, V]) Get(k K) (V, bool) { v, ok := m[k]; return v, ok }
func (m M[K, V]) Keys() []K {
	var r []K
	for k := range m {
		r = append(r, k)
	}
	return r
}
func (m M[K, V]) Set(k K, v V) { m[k] = v }
var m = M[string, int]{}
var v, ok = m.Get("a")
var ks = m.Keys()
func g() { m.Set("b", 2); m.Set(1, "c") }`,
	// A type parameter of the receiver that is a type parameter's type set.
	`type T[P ~int | ~string] struct{ x P }
func (t T[P]) add(y P) P { return t.x + y }
func (t T[P]) neg() P { return -t.x }
func (t T[P]) cmp(y P) bool { return t.x < y }
func (t T[P]) conv() int { return int(t.x) }`,
	// A method on a type that is declared after it, and one whose type is generic but the receiver not.
	`func (t T[P]) m() P { return t.f }
type T[P any] struct{ f P }
func (T) n() {}
func (*T) o() {}
var _ = T[int]{}.m`,
	// A generic type whose method is named in its own declaration.
	`import "unsafe"
type T[P any] [unsafe.Sizeof(T[int].m)]P
func (T[P]) m() {}
type U[P any] struct{ f [len(U[int]{}.m())]P }
func (U[P]) m() string { return "" }`,
	// A generic type in a cycle through a method of its instance.
	`import "unsafe"
type T[P any] struct{ f [unsafe.Sizeof(T[P]{}.m)]int }
func (T[P]) m() {}
type U[P interface{ m() }] struct{}
func (U[P]) m() {}
var _ U[U[int]]`,
	// Found by the large records of this slice, older than it: a
	// variable named in a cycle by the instance it has for its type,
	// a method two embedded interfaces of an instance bring before
	// go1.14, an instance hash that meets a type inside itself, and an
	// unknown constant that becomes an unsafe.Pointer.
	`type (
	T[Q interface{ B[P]; comparable }, U T[P],] struct{ x []int }
	B[P V[V[P]], P ~struct{ f P }] func(struct{ x int })
	U[Q [0]U] struct {  }
)
type V = [f | [1]func()(b)]V
var f, g U[struct{}] = !a
var a map[func(int *struct{ x T }) error]map[U[x]]uint16`,
	`type U[P interface{ m() T[P] }, int ~int, P []int] interface{ error; n(); error }
func gen[P ~[]int, R comparable, R ~[]int | ~[3]int](m interface{ m(U, B[*float64]) U[P, R, func(int) int] }) {}`,
	`type T = func((interface{ A; B })) (int32)
type A interface{ n(float32) T; a(struct{ y string }, T, simd.T); interface{ T; m() }; a(X func(x int), _, X ...interface{ error }) }
type V[P interface{ ~int; m() }] V[interface{ m() T }]`,
	`import "unsafe"
const t float64 = undefined
var x = unsafe.Add(2 >> t, 3)`,
}
