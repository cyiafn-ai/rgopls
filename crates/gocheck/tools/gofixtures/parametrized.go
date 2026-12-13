package main

// generics are declarations of one file of package p that declare
// generic types: type parameters and their constraints, what Go says
// of a generic type without type arguments in every place, and what
// the Rust checker declines.
var generics = []string{
	// A method of a generic type whose receiver names no type parameters.
	`type T[P any] struct{ x P }
func (T) m() {}`,
	// A generic type where a value is expected, and as the type of one.
	`type T[P any] struct{ x P }
var _ = T{}
var _ = T(1)
var _ = []T{}
var _ = new(T)
var _ = make(T)
var a T
var b interface{}
var _ = b.(T)`,
	// A generic type inside the types that a declaration can have.
	`type T[P any] struct{ x P }
type X = T
type Y T
type Z struct{ T }
type W struct{ f *T }
type V func(T) T
type U interface{ T }
type S interface{ m(T) }
type R [2]T
type Q map[T]T
type O chan T`,
	// A generic type as a constraint and in the elements of one.
	`type T[P any] struct{ x P }
type C1[P T] int
type C2[P interface{ T }] int
type C3[P ~T] int
type C4[P T | int] int`,
	// Constraints of every kind: interfaces, types that are none, type
	// parameters inside them.
	`type C1[P interface{ comparable; m() }] int
type C2[P error] int
type C3[P chan int] int
type C4[P []P] int
type C5[P interface{ ~[]P }] int
type C6[P *int,] int
type C7[P interface{ *int }] int
type C8[P, Q interface{ ~[]P }] int
type C9[P ~struct{ f P }] int`,
	// A generic type that holds a pointer to itself without type
	// arguments.
	`type T[P any] struct{ f *T }`,
	// A generic alias and an alias of it that name each other.
	`type A[P any] = B
type B = A`,
	// A constraint that leads back to its generic type through another
	// declaration.
	`type T[P U] int
type U interface{ m() T }`,
	// A constraint whose method names its generic type.
	`type T[P interface{ m() T }] int`,
	// Type parameters with the names of the types that declare them.
	`type T[T any] struct{ x T }
type S[P any] struct{ P int }
type P[P any] P
type Q[Q any] = Q`,
	// Type parameters declared twice, blank ones, and ones that hide
	// what the universe declares.
	`type T[P any, P any] int
type U[_ any] int
type V[int any] struct{ x int }
type W[any any] int
type X[P any, any P] int
type Y[comparable any] map[comparable]int
type Z[P any] [P]int`,
	// The members of a generic type, and the type as a statement.
	`type T[P any] struct{ m int }
var _ = T.m
var _ = T.x
func f() { _ = T }
func g() { T }`,
	// Type sets of constraints: empty ones, overlapping terms, unions
	// with interfaces that have methods.
	`type C1[P interface{ ~int; m() }] int
type C2[P interface{ int; string }] int
type C3[P interface{ int | ~int }] int
type C4[P interface{ comparable | int }] int
type C5[P interface{ any | int }] int
type I interface{ m() }
type C6[P I | int] int
type C7[P interface{ I | int }] int
type C8[P I] int
type C9[P interface{ I; ~int }] int`,
	// Type parameters as the keys of maps: comparable ones and others.
	`type M[K comparable, V any] map[K]V
type M2[K any] map[K]int
type M3[K interface{ ~int }] map[K]int
type M4[K interface{ ~[]int }] map[K]int
type M5[K interface{ m() }] map[K]int
type M6[K interface{ comparable; m() }] map[K]int
type M7[K interface{ ~int | ~[]int }] map[K]int
type M8[K interface{ ~int | ~string }] map[K]int
type M9[K interface{ int; m() }] map[K]int
type M10[K interface{ any }] map[K]int
type M11[K interface{ ~func() }] map[*K]map[K]int
type M12[K interface{ ~struct{ f []int } }] map[K]int
type M13[K interface{ ~struct{ f int } | ~[2]int }] map[K]int
type M14[K interface{ ~interface{} }] map[K]int
type M15[K ~interface{ m() }] map[K]int`,
	// Type parameters inside every kind of type.
	`type F[P any] func(P) P
type S[P any] struct{ f func(...P) }
type I[P any] interface{ m(P) P; ~[]P }
type J[P any] interface{ ~[]P | ~map[string]P }
type C[P any] chan<- P
type D[P any] <-chan *P
type E[P any] [3]P
type G[P any] []struct{ a, b P }`,
	// Type parameters as embedded fields and as elements of
	// interfaces.
	`type S1[P any] struct{ *P }
type S2[P any] struct{ P }
type I1[P any] interface{ P }
type I2[P any] interface{ ~P }
type I3[P any] interface{ P | int }
type I4[P any] interface{ []P }
type I5[P any] interface{ ~int | P }
type I6[P any] interface{ int | ~P }`,
	// A generic type that holds itself.
	`type T[P any] struct{ f T }
type N[P any] struct{ next *N }
type E[P any] [2]P`,
	// Generic types in the cases of a type switch, in an assertion,
	// and generic types that a body declares.
	`type T[P any] int
var b interface{}
func f() {
	switch b.(type) {
	case T:
	}
	_ = b.(T)
	var x T
	_ = x
	type L[Q any] []Q
	var y L
	_ = y
	type M[Q any] = map[string]Q
	type N[Q T] int
	type O[Q interface{ ~int }] struct{ q Q; l L }
}`,
	// Generic aliases.
	`type A[P any] = int
type B[P any] = struct{ x P }
type C[P any] = *P
type D[P any] = interface{ m() P }
type E[P D] = int
type F[P, Q any] = map[string]Q
var _ A
var _ = A(1)`,
	// Lengths of arrays inside generic types that name no type
	// parameter.
	`import "unsafe"
type T[P any] struct{ a [unsafe.Sizeof(0)]P }
type U[P any] struct{ a [len("abc")]P; b [N]P }
const N = 3
type V[P any] [N + 1]P`,
	// A length that names a type parameter, which the Rust checker
	// declines.
	`type T[P any] struct{ a [unsafe.Sizeof(0) + P]P }`,
	// The same inside a literal.
	`type T[P any] struct{ a [len([2]P{})]int }`,
	// A generic interface as a constraint and as an embedded element.
	`type T[P any] interface{ m() }
type U[P T] int
type V[P interface{ T }] int
type W interface{ T }
var _ interface{ T }`,
	// Constraints that name later type parameters and a generic type
	// declared later.
	`type T[P interface{ m(P) }, Q interface{ n(P, Q) R }] struct{}
type R[X any] int`,
	// Type parameters whose constraints name each other.
	`type T[P Q, Q R, R any] int
type U[P Q, Q P] int
type V[P interface{ Q }, Q interface{ P }] int
type W[P interface{ ~[]Q }, Q interface{ ~[]P }] int`,
	// Methods of a generic type with a pointer receiver.
	`type T[P any] int
func (t *T) m() {}
func (T) n() {}
var _ = (*T).m`,
	// Constraints that are no types.
	`type T[P fmt.Stringer] int
type U[P undefined] int
type V[P 1] int
type W[P x] int
var x int
type X[P f()] int
func f() {}`,
	// A generic type as an embedded field, selected.
	`type T[P any] struct{}
type U struct{ T }
var u U
var _ = u.T`,
	// A generic type as the type of constants, variables, parameters
	// and results.
	`type T[P any] int
const c T = 1
var v, w T = 1, 2
func f(T) (T, error) { return 0, nil }
func g() { var _ T; _ = func(T) {}; _ = struct{ T }{}; _ = [1]T{}; _ = map[T]T{} }`,
	// A generic type in every place of a body where an expression
	// stands.
	`type T[P any] struct{ x P }
type M map[interface{}]int
var m M
var ch chan interface{}
func f(...interface{}) {}
func g() interface{} {
	f(T)
	f(T, T)
	_ = []interface{}{T}
	_ = map[interface{}]interface{}{T: T}
	_ = struct{ a interface{} }{T}
	_ = struct{ a interface{} }{a: T}
	_ = m[T]
	ch <- T
	_ = T.x
	_ = int(T)
	_ = &T
	_ = *T
	_ = T == T
	_ = (T)
	_ = -T
	_ = <-T
	var a interface{} = T
	a = T
	a, b := T, 1
	_, _ = a, b
	for range T {
	}
	go T()
	defer T()
	_ = len(T)
	_ = cap(T, T)
	_ = append(T, T)
	_ = new(T)
	_ = make(T)
	T++
	T += 1
	if T {
	}
	switch T {
	case T:
	}
	switch a.(type) {
	case T, *T:
	}
	_ = a.(T)
	_ = T{}
	_ = T{x: 1}
	_ = &T{}
	_ = []T{{}}
	_ = [...]T{}
	_ = func(T) {}
	_ = func() T { return T{} }
	panic(T)
	print(T)
	T
	return T
}`,
	// Type arguments that are no types: Go makes no instance, and
	// the Rust checker declines only where Go makes one.
	`type T[P any] struct{ x P }
var _ = T[0]`,
	// Type arguments for a generic type, which the Rust checker
	// declines: in the type of a variable.
	`type T[P any] struct{ x P }
var _ T[int]`,
	// The same in a literal.
	`type T[P any] struct{ x P }
var _ = T[int]{}`,
	// The same in a generic declaration.
	`type T[P any] struct{ x P }
type U[Q any] T[Q]`,
	// Type arguments for a type that is not generic and for a generic
	// alias.
	`type T int
var _ T[int]
var _ = T[int](1)
type A[P any] = T
var _ A[int]`,
	// Subscript digits, which Go strips from a message unless that
	// makes it longer: each byte that is no UTF-8 grows by two.
	"var x int = \"a\xe2\x82\x81b\"\nvar y int = \"\xe2\x82\x80\xe2\x82\x89\xe2\x82\x8a\"\nvar z int = \"\xff\xe2\x82\x81\"\nvar u int = \"\xff\xff\xe2\x82\x81\"\nvar v int = \"\xff\xff\xff\xe2\x82\x81\xe2\x82\x82\"\nvar w int = \"\xff\xfe\xe2\x82\x81\xe2\x82\x82\"\nvar s\xe2\x82\x81 int = \"a\"\nvar _ = s\xe2\x82\x81.x",
	// Aliases of generic types.
	`type T[P any] int
type A = T
type B A
var _ A
type C[P any] = T
var _ C`,
	// Methods of a generic type, as a method expression and through an
	// interface.
	`type T[P any] int
func (T) m() {}
func (*T) n() {}
func (t T) o() T { return t }
var _ = T.m
var _ interface{ m() } = T(0)`,
	// The fields of an embedded generic type.
	`type T[P any] struct{ x P }
type S struct{ T }
type S2 struct{ *T }
var s S
var _ = s.T
var _ = s.x`,
	// Generic interfaces embedded and as constraints.
	`type I[P any] interface{ m() P }
type J interface{ I }
type K interface{ I; n() }
type L[P I] int
type N[P interface{ I }] int
var _ I
var _ interface{ I } = nil`,
	// Type parameters in every kind of type, and constraints with
	// methods that name each other's type parameters.
	`type T[P any, Q comparable] map[Q]P
type U[P any] struct {
	f func(P) P
	g chan<- P
	h [3]P
	i []P
	j *P
	k map[string]P
	l interface{ m() P }
	n struct{ o P }
}
type V[P interface{ m() Q }, Q interface{ n() P }] struct{ p P; q Q }`,
	// Constraints whose type sets depend on other type parameters, and
	// comparable and empty ones as the keys of maps.
	`type T[P ~int | ~string, Q interface{ ~[]P }] struct{}
type U[P interface{ comparable; ~int }] map[P]struct{}
type V[P interface{ ~int; ~string }] map[P]struct{}
type W[P interface{ int | string; ~int }] [2]P`,
	// A conversion to a generic type among the arguments of a call:
	// Go leaves the operand at the type, where the error about the
	// number of arguments then is, and without a type.
	`type T[P any] int
var a int
func f(x int) {}
func g() int {
	f(1, T(2))
	f(T(1), 2)
	f(1, *T(a))
	func(x, y int) {}(*T(a))
	func() {}(T(1))
	return T(1), 2
}`,
	// Type arguments for a generic alias of the invalid type, which
	// Go does not read.
	`type A[P any] = P
type B[P interface{ *Q }] = P
var _ A[int]
type C[P any, Q A[c]] int
var _ B[int, string]
var _ = A[int](1)`,
	// Type arguments of which one is invalid, where Go makes no
	// instance, and a generic alias with another number of type
	// arguments than type parameters, which is an error.
	`type A[P any] = []P
type T[P any] struct{ x P }
var _ A[undefined]
var _ T[undefined]
var _ A[int, string]
var _ A[]
var _ T[A]
var _ A[T]
type B[P, Q any] = map[string]Q
var _ B[int]
var _ B[int, undefined, string]
var _ = B[x](1)`,
	// A generic alias with its type arguments: declined.
	`type A[P any] = []P
var _ A[int]`,
	// A generic defined type with too many type arguments: Go makes
	// the instance first, so it is declined.
	`type T[P any] struct{ x P }
var _ T[int, string]`,
	// A generic alias that gets type arguments before its right-hand
	// side is read: Go panics.
	`type T[P any, Q T[int]] = P`,
	// The same with a type argument that is invalid: no instance, no
	// panic.
	`type T[P any, Q T[T]] = P`,
	// The same with too many type arguments: Go panics before it
	// counts.
	`type T[P any, Q T[int, int, int]] = P`,
	// The same with the right number.
	`type T[P any, Q T[int, int]] = []P`,
	// A generic defined type that gets type arguments in its own
	// type parameter list: declined.
	`type T[P any, Q T[int]] struct{}`,
	// Invalid type arguments in a type parameter list, and an alias
	// with too many type arguments.
	`type T[P any, Q T[undefined]] struct{}
type U[P U[P, P]] = int
type V[P any] = int
var _ V[int, int]
var _ V[V]`,
	// A generic alias with the wrong number of type arguments, whose
	// interface embeds a struct that holds itself: Go computes the
	// type set for the hash of the instance before it counts, so the
	// struct stays one. Declined.
	`type A struct{ z A }
type V[Q, R any] = interface{ A }
var _ V[int]
var _ interface{ A }`,
	// A length of an array in a generic type with more than
	// expressions in it, none of them a type parameter.
	`type T[P any] [len([2]struct{ x int }{})]P
type U[P any] struct{ f [len(struct{ a, b int }{}.a)]P }`,
	// The character U+FDD0, which is no error in a text, in the
	// messages of errors, also beside a subscript.
	"var x int = \"\xef\xb7\x90\"\nvar y int = \"\xef\xb7\x90\xe2\x82\x81\"\nvar z\xef\xb7\x90 int = \"\"",
	// A constraint with comparable beside a struct whose field has
	// the type of the constrained type parameter, or of one whose
	// constraint leads back: the type set asks for itself.
	`type V[P interface{ comparable; struct{ x P } | int }] struct{}
type W[P interface{ comparable; struct{ x Q } }, Q interface{ comparable; struct{ y P } }] struct{}`,
}

// genericPackages are packages with generic types and constraints
// where the version of Go matters or that span packages. A package
// written by hand is recorded without a version and at go1.12, and
// there a file without a build line has the old version, while a
// build line gives its file go1.21 at least. Another package
// declares its constraints in a file with a build line.
var genericPackages = [][]string{
	// What a type parameter list and each kind of constraint ask of
	// the version, file by file. A build line below go1.21 counts as
	// go1.21.
	{"//go:build go1.21\n\npackage p\n\ntype T[P int] struct{}\n\ntype U[P interface{ ~int }] struct{}\n\ntype V[P int] map[P]int\n\ntype C interface{ ~int }\n\ntype W[P C, Q ~int, R int | string] struct{}\n",
		"package p\n\ntype X1[P int] struct{}\ntype X2[P ~int] struct{}\ntype X3[P int | string] struct{}\ntype X4[P interface{ int }] struct{}\ntype X5[P C] struct{}\ntype X6[P any, Q comparable] map[Q]P\ntype X7[P interface{ C }] struct{}\ntype X8 interface{ C }\ntype X9 C\ntype X10 comparable\ntype X11 = comparable\n",
		"package p\n\ntype Z1[P any] = []P\ntype Z2 = []int\ntype Z3[P any] int\n",
		"//go:build go1.22\n\npackage p\n\ntype Y1[P any] = []P\ntype Y2 = []int\ntype Y3[P ~int] = P\n",
		"//go:build go1.17\n\npackage p\n\ntype O1[P any] = []P\ntype O2[P any] int\ntype O3 comparable\n",
		"//go:build go1.23\n\npackage p\n\ntype Z4[P any] = []P\ntype Z5[P Z4] = int\n"},
	// Constraints of another package, declared at go1.21, in files
	// of the version of the package: as the type of a declaration,
	// as an embedded element, and as the constraint of a type
	// parameter, also where the declaration has a version error of
	// its own. The last file has a build line.
	{"package p\n\nimport \"q\"\n\ntype T q.C\n\ntype U = q.C\n\ntype V q.D\n\ntype W q.F\n\ntype X q.E\n\ntype Y = q.N\n\nvar _ q.D\n",
		"package p\n\nimport \"q\"\n\ntype I interface{ q.C }\n\ntype J interface {\n\tq.D\n\tm()\n}\n\nvar x interface{ q.E }\n\ntype K interface{ q.F }\n\ntype L interface{ q.N }\n\ntype M interface{ U }\n",
		"package p\n\nimport \"q\"\n\ntype G1[P q.C] int\n\ntype G2[P interface{ q.C }] int\n\ntype G3[P q.C | q.N] int\n\ntype G4[P q.F] int\n\ntype G5[P any] q.C\n\ntype G6[P any] = q.C\n\ntype G7[P any] q.F\n",
		"//go:build go1.21\n\npackage p\n\nimport \"q\"\n\ntype H1 q.C\n\ntype H2 interface{ q.C }\n\ntype H3[P q.C] map[P]q.F\n\nvar _ q.C\n\nvar _ q.F\n",
		":q", genericDep},
	// Generic types of another package: without type arguments, with
	// them, their fields and methods, and an alias of one.
	{"package p\n\nimport \"q\"\n\nvar a q.T\n\nvar _ = q.T{}\n\ntype A = q.T\n\ntype B q.T\n\ntype S struct{ q.T }\n\nvar _ = S{}.A\n\nvar _ = q.T.M\n\nvar _ q.A\n\ntype G[P q.T] int\n\nfunc (q.T) m() {}\n\nvar _ = q.V.A\n",
		":q", genericDep},
	// Generic types of another package among arguments that are only
	// noted: no error for them.
	{"package p\n\nimport \"q\"\n\nvar _ = undefined(q.T, (q.T), q.A, []q.T{})\n\nvar _ = new(q).m(q.T, q.A)\n", ":q", genericDep},
	{"package p\n\nimport \"q\"\n\nvar a q.T[int]\n", ":q", genericDep},
	{"package p\n\nimport \"q\"\n\nvar a q.A[int]\n", ":q", genericDep},
	{"package p\n\nimport \"q\"\n\nvar a = q.T[int]{}\n", ":q", genericDep},
	// Two packages with a constraint of one name, and a dot import of
	// generic types.
	{"package p\n\nimport (\n\t\"q\"\n\tother \"x/q\"\n)\n\ntype I interface {\n\tq.C\n\tother.C\n}\n\ntype T other.C\n\nvar _ map[q.T]other.T\n",
		"package p\n\nimport . \"q\"\n\nvar _ T\n\ntype D2 D\n\ntype G[P C] struct{ f P }\n",
		":q", genericDep, ":x/q", "//go:build go1.18\n\npackage q\n\ntype C interface{ ~string }\n\ntype T[P any] []P\n"},
	// Interfaces without names that are embedded, in a file older
	// than go1.18: only a constraint of another package is named as
	// one.
	{"package p\n\ntype T comparable\ntype U = comparable\ntype V error\ntype I interface{ comparable }\ntype J interface{ interface{ ~int } }\ntype K interface{ interface{ comparable } }\ntype L interface {\n\terror\n\tinterface{ m() }\n}\n"},
	// A type set that asks whether a struct with a field of a type
	// parameter's type is comparable, where the constraint of the
	// type parameter is no interface.
	{"package p\n\ntype T[A []int, B interface {\n\tm()\n\tm()\n}] interface {\n\tcomparable\n\tstruct {\n\t\tX A\n\t\tY B\n\t} | [2]A\n}\ntype U[A func()] struct {\n\tf interface {\n\t\tcomparable\n\t\tstruct{ X A }\n\t}\n\tg map[struct{ x A }]int\n}\ntype V[A int] interface {\n\to(interface {\n\t\tcomparable\n\t\tint | struct{ X A }\n\t})\n}\n"},
	// Constraints that are written again for the next type parameter:
	// only one type that is named is written once for both.
	{"package p\n\ntype T[Q interface{}, T interface{}] struct{ m error }\n\nvar _ T\n\ntype U[A, B interface{}, C (interface{}), D (interface{}), E any, F any, G interface{ m() }, H interface{ m() }] int\n\nvar _ U\n\ntype V[A struct{}, B struct{}, C func(), D func(), E []int, F []int, G int, H int, I *int, J *int, K error, L error, M comparable, N comparable] int\n\nvar _ V\n\ntype W[A undefined, B undefined, C [2]int, D [2]int, E map[int]int, F map[int]int, G chan int, H chan int, I ~int, J ~int, K int | string, L int | string] int\n\nvar _ W\n\ntype X[A E, B E, C F, D F, G ((interface{})), H ((interface{}))] int\n\nvar _ X\n\ntype E = interface{}\ntype F interface{}\n"},
	// An alias of a constraint that a file older than go1.18 embeds:
	// it is no constraint of another package.
	{"package p\n\ntype J interface{ A }\n\nvar _ J\n\ntype K interface{ B }\n", "//go:build go1.18\n\npackage p\n\ntype A = interface{ ~int }\n\ntype B interface{ ~int }\n"},
	// Interfaces with comparable that a file with a build line
	// declares and an older file converts first: the type sets are
	// computed at the version of the older file, where neither the
	// type of the universe nor one of this package is a constraint
	// of another package.
	{"//go:build go1.18\n\npackage p\n\nvar a interface{ comparable }\n\ntype C interface{ comparable }\n\nvar c interface{ C }\n", "package p\n\nvar _ = interface{ m() }(a)\nvar _ = interface{ m() }(c)\n"},
	// Methods with a generic alias as the receiver's type: none is
	// collected for what the alias stands for.
	{"package p\n\ntype T struct{}\ntype A[P any] = T\n\nfunc (A) m()  {}\nfunc (*A) n() {}\n\nvar _ = T{}.m\nvar _ = (&T{}).n\n"},
}

// genericDep is a package q of a file with a build line, so at
// go1.21 at least, with constraints and generic types.
const genericDep = `//go:build go1.18

package q

type C interface{ ~int }

type D interface{ comparable }

type E = C

type F interface{ m() }

type N int

type T[P any] struct {
	A P
	b string
}

func (T) M() {}

type A[P any] = []P

var V struct{ A int }
`
