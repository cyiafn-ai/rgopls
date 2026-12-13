package main

// aliased are declarations of one file of package p that give
// generic aliases their type arguments: Go puts the arguments into
// the right-hand side of the alias at once.
var aliased = []string{
	// An instance of a generic alias is what the alias stands for with
	// the type arguments in it.
	`type A[P any] = []P
var x A[int] = []int{1}
var y []string = A[string]{"a"}`,
	// A type argument that does not satisfy the constraint of an alias.
	`type A[P comparable] = map[P]int
var x A[[]int]`,
	`type A[P any] = struct{ f P }
var x = A[int]{f: 1}.f
var y = A[string]{f: 1}`,
	// Too few and too many type arguments: Go counts them at once for
	// an alias.
	`type A[P any, Q any] = map[*P]Q
var x A[int]
var y A[int, int, int]`,
	// Aliases of instances of aliases, also before their declarations.
	`type A[P any] = B[P]
type B[P any] = []P
var x A[int]`,
	`var x A[int]
type A[P any] = B[[]P]
type B[P any] = struct{ f P; next *A[P] }`,
	// Generic aliases that stand for instances of themselves.
	`type A[P any] = *A[P]`,
	`type A[P any] = P
var x A[int] = 1`,
	// Instances of aliases inside generic defined types.
	`type T[P any] struct{ f A[P] }
type A[P any] = *T[P]
var x T[int]
var y = x.f.f`,
	`type A[P interface{ ~int | ~string }] = []P
var x A[bool]
type B[P any] = A[P]`,
	`type A[P any] = []P
func f(a A[int]) A[string] { return nil }
var _ = f(A[int]{})
type S struct{ A[int] }`,
	`type A[P any] = interface{ m(P) }
type I interface{ A[int]; A[string] }`,
	// An instance of an alias as a receiver, which is declined.
	`type G[P any] struct{ p P }
type A[P any] = G[P]
func (A[int]) m() {}`,
	`type A[P any] = [2]A[P]`,
	`type A[P any] = struct{ a A[P] }`,
	`type A[P any] = func(P) A[P]`,
	// An alias of a generic alias, a generic alias in parentheses and
	// without type arguments.
	`type A[P any] = []P
type B = A
var x B[int]`,
	`type A[P any] = []P
var x (A)[int]
var y A`,
	`type A[P any] = G[P]
type G[P any] struct{ a A[*P] }
var x A[int]`,
	`type A[P any] = G[A[P]]
type G[P any] struct{}`,
	// An alias whose own constraint is an instance of it: Go panics
	// where it writes the hash.
	`type A[P A[int]] = int`,
	`type A[P any] = int
var x A[int] = 1
var y A[string] = x`,
	`type A[P any, Q C[P]] = []Q
type C[P any] interface{ m() P }
type T int
func (T) m() int { return 0 }
var x A[int, T]
var y A[string, T]`,
	`type A[P any] = []P
var x = A[A[A[int]]]{}
var _ [][][]int = x`,
	// Types that hold themselves through an instance of an alias.
	`type T struct{ a A[T] }
type A[P any] = [1]P`,
	`type T struct{ a A[T] }
type A[P any] = []P
var x = T{}.a[0].a`,
	// Instantiation cycles through an alias.
	`type A[P any] = G[P]
type G[P any] struct{ f *A[*P] }`,
	`type G[P any] struct{ f *A[*P] }
type A[P any] = G[P]
var x G[int]`,
	// An instance of an alias as a constraint.
	`type A[P comparable] = interface{ comparable; m(P) }
type C[P A[int]] int
type T int
func (T) m(int) {}
var x C[T]
var y C[int]`,
	// Embedded instances of aliases.
	`type T struct{}
type A[P any] = *T
type S struct{ A[int] }
var _ = S{}.T`,
	`type A[P any] = int
type S struct{ A[int]; A[string] }`,
	`type A[P any] = struct{ P }
var x A[int]
type I interface{ m() }
var y A[I]
var _ = y.m`,
	`type A[P any] = struct{ P }
var x A[*int]
var y A[[]int]`,
	// Local generic aliases.
	`type A[P any] = []P
func f() { type L[Q any] = A[Q]; var x L[int]; _ = x; var y A[L[int]]; _ = y[0][0] }`,
	`type A[P any, Q any] = map[P]Q
var x A[[]int, int]
type B[P comparable] = A[P, P]
var y B[func()]`,
	// Instances of aliases in expressions and constants.
	`type A[P any] = []P
var x = A[int]{1, 2}[0]
var y = len(A[string]{})
const c = len(A2[int]{})
type A2[P any] = [3]P`,
	`type A[P ~int] = P
const c A[int] = 1
type M int
const d A[M] = c
var e A[string]`,
	`type A[P any] = B[P, int]
type B[P, Q any] = C[Q, P]
type C[P, Q any] = struct{ p P; q Q }
var x A[string]
var _ int = x.p
var _ int = x.q`,
	`type I[P any] = interface{ m() P }
type T struct{}
func (T) m() int { return 0 }
var _ I[int] = T{}
var _ I[string] = T{}`,
	// Aliases that stand for each other.
	`type A[P any] = *B[P]
type B[P any] = *A[P]`,
	`type A[P any] = B[P]
type B[P any] = A[P]
var x A[int]`,
	// What is no type as a type argument of an alias, and type
	// arguments for an instance.
	`type A[P any] = []P
var x A[A]
var y A[x]
var z A[int][string]`,
	`type N[P any] struct{ next A[N[P]] }
type A[P any] = *P
var n N[int]
var _ = n.next.next.next`,
	`type A[P any] = func(P) P
var f A[int] = func(x int) int { return x }
var _ = f(1)
var _ A[string] = f`,
	`type A[P interface{ m() }] = []P
type T struct{}
func (*T) m() {}
var x A[T]
var y A[*T]`,
	`type A[P any] = []P
type B[P any] A[P]
var x B[int]
var _ = x[0] + 1
type C[P any] struct{ A[P] }`,
	`type A[_ any] = int
var x A[string] = 1
type B[P any, _ any] = P
var y B[int, string] = x`,
	`type A[P any] = []P
var _ = A[int].x
var _ = A[int](nil)
var _ = (A[int])(nil)[0]
var _ = new(A[int])
var _ = make(A[int], 1)`,
	// What the hash of an instance does before the type arguments are
	// counted: the type set of an interface in the alias is computed.
	`type A struct{ z A }
type V[P, Q any] = interface{ A }
var _ V[int]`,
	`type A struct{ z A }
type V[P, Q any] = interface{ A }
var _ V[int, int]`,
	// Instantiation cycles through an alias of an interface.
	`type I[P any] = interface{ m() P }
type G[P any] struct{ f *G[interface{ I[*P] }] }
var x G[int]`,
	`type I[P any] = interface{ m() P }
type G[P any] struct{ f *G[I[*P]] }
var x G[int]`,
	// A type argument that is an alias whose right-hand side is not
	// read yet: Go panics where it writes the hash, before it counts
	// the type arguments.
	`type A[P, Q any] = int
type U T
type T = []V
type V []A[T]`,
	`type A[P any] = []P
type U T
type T = []V
type V []A[T, int]`,
}

// aliasDep is a package q with generic aliases.
const aliasDep = "package q\n\ntype A[P any] = []P\n\ntype M[K comparable, V any] = map[K]V\n\ntype T[P any] struct{ F P }\n\ntype B[P any] = T[P]\n\ntype C[P interface{ ~int }] = P\n\ntype u struct{}\n\ntype H[P any] = struct {\n\tu\n\tX P\n}\n"

// aliasPackages are packages that give generic aliases their type
// arguments in several files and across packages.
var aliasPackages = [][]string{
	// Generic aliases of another package with their type arguments:
	// what they stand for, a wrong count, and a constraint that is
	// not satisfied.
	{"package p\n\nimport \"q\"\n\nvar a q.A[int] = []int{1}\n\nvar m q.M[string, q.A[bool]]\n\nvar _ bool = m[\"a\"][0]\n\nvar b q.B[int]\n\nvar _ string = b.F\n\nvar _ q.T[int] = b\n\nvar _ q.A[int, int]\n\nvar _ q.M[[]int, int]\n\nvar _ q.C[string]\n\ntype L[P any] = q.A[q.B[P]]\n\nvar _ = L[int]{}[0].F + 1\n\nvar h q.H[int]\n\nvar _ = h.X\n\nvar _ = h.u\n", ":q", aliasDep},
	// An instance of an alias in a file with a build line, in one
	// without, and the alias declared in a third.
	{"package p\n\ntype A[P comparable] = map[P]int\n",
		"//go:build go1.22\n\npackage p\n\nvar x A[int]\n\nvar _ A[[]int]\n\nvar _ A[interface{}]\n",
		"package p\n\nvar y A[string] = x\n\nvar _ A[interface{}]\n\ntype B[P any] = A[*P]\n\nvar _ B[int] = y\n"},
	// Two files that make the same instance of an alias, and one
	// that makes it through a second alias.
	{"package p\n\ntype A[P any] = struct{ f P }\n\nvar x A[int]\n",
		"package p\n\nvar y A[int] = x\n\ntype B[P any] = A[P]\n\nvar z B[int] = y\n\nvar _ B[string] = y\n"},
}
