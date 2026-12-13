package main

import (
	"fmt"
	"strconv"
	"strings"
)

// generic is a file of n declarations of generic types of eight kinds:
// a constraint interface of a union, a struct type of one type
// parameter, a map type of two, a slice type whose constraint is the
// interface, a function type, a struct type with a union and an
// interface written in the list, a generic alias, and an interface
// type that embeds the constraint. No declaration gives a generic type
// its type arguments.
func generic(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "type C%d interface{ ~int | ~string | ~[]byte }\n", at)
		case 1:
			fmt.Fprintf(&src, "type L%d[T any] struct{ items []T; n int }\n", at)
		case 2:
			fmt.Fprintf(&src, "type M%d[K comparable, V any] map[K]V\n", at)
		case 3:
			fmt.Fprintf(&src, "type N%d[T C%d] []T\n", at, at-3)
		case 4:
			fmt.Fprintf(&src, "type F%d[A, B any] func(A, ...B) (B, error)\n", at)
		case 5:
			fmt.Fprintf(&src, "type P%d[T ~int | ~string, U interface{ String() string }] struct{ t T; u *U; c chan T }\n", at)
		case 6:
			fmt.Fprintf(&src, "type A%d[T any] = map[string][]T\n", at)
		default:
			fmt.Fprintf(&src, "type I%d[T any] interface{ Get() T; Set(T); C%d }\n", at, at-7)
		}
	}
	return src.String()
}

// instances is a file of n declarations of eight kinds: a constraint
// interface, a generic struct type that holds a pointer to its own
// instance, a generic map type, a generic slice type with the
// constraint, a variable of an instance of the struct, a variable
// whose value is a literal of an instance of the map with an instance
// for its values, a struct type that embeds an instance and has a
// field of another, and a variable whose value selects through the
// embedded instance.
func instances(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "type C%d interface{ ~int | ~string }\n", at)
		case 1:
			fmt.Fprintf(&src, "type L%d[T any] struct{ items []T; next *L%d[T]; n int }\n", at, at)
		case 2:
			fmt.Fprintf(&src, "type M%d[K comparable, V any] map[K]V\n", at)
		case 3:
			fmt.Fprintf(&src, "type N%d[T C%d] []T\n", at, at-3)
		case 4:
			fmt.Fprintf(&src, "var a%d L%d[int]\n", at, at-3)
		case 5:
			fmt.Fprintf(&src, "var m%d = M%d[string, L%d[int]]{\"a\": a%d}\n", at, at-3, at-4, at-1)
		case 6:
			fmt.Fprintf(&src, "type S%d struct{ L%d[string]; ns N%d[int]; m M%d[int, *S%d] }\n", at, at-5, at-3, at-4, at)
		default:
			fmt.Fprintf(&src, "var v%d = len(S%d{}.items) + S%d{}.next.n + a%d.n\n", at, at-1, at-1, at-3)
		}
	}
	return src.String()
}

// aliases is a file of n declarations of eight kinds: a constraint
// interface, a generic alias of a struct type, one of a map type, one
// of a slice type with the constraint, a variable of an instance of
// the struct, a variable whose value is a literal of an instance of
// the map with an instance for its values, a struct type that embeds
// an instance and has a field of another, and a variable whose value
// selects through the embedded instance.
func aliases(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "type C%d interface{ ~int | ~string }\n", at)
		case 1:
			fmt.Fprintf(&src, "type L%d[T any] = struct{ items []T; n int }\n", at)
		case 2:
			fmt.Fprintf(&src, "type M%d[K comparable, V any] = map[K]V\n", at)
		case 3:
			fmt.Fprintf(&src, "type N%d[T C%d] = []T\n", at, at-3)
		case 4:
			fmt.Fprintf(&src, "var a%d L%d[int]\n", at, at-3)
		case 5:
			fmt.Fprintf(&src, "var m%d = M%d[string, L%d[int]]{\"a\": a%d}\n", at, at-3, at-4, at-1)
		case 6:
			fmt.Fprintf(&src, "type S%d struct{ L%d[string]; ns N%d[int]; m M%d[int, *S%d] }\n", at, at-5, at-3, at-4, at)
		default:
			fmt.Fprintf(&src, "var v%d = len(S%d{}.items) + S%d{}.n + a%d.n\n", at, at-1, at-1, at-3)
		}
	}
	return src.String()
}

// genericFuncs are the bodies of the eight kinds of generic functions
// of parametrized, each after the letter that its name starts with.
var genericFuncs = [8][2]string{
	{"f", "[T ~int | ~float64](a, b T) T { return a*b + T(1) }"},
	{"g", "[T comparable](xs []T, x T) int { for i, v := range xs { if v == x { return i } }; return -1 }"},
	{"h", "[S ~[]E, E any](s S) E { var zero E; if len(s) == 0 { return zero }; return s[len(s)-1] }"},
	{"k", "[K comparable, V any](m map[K]V) []K { r := make([]K, 0, len(m)); for k := range m { r = append(r, k) }; return r }"},
	{"c", "[T ~string | ~[]byte](s T) int { n := 0; for i := 0; i < len(s); i++ { if s[i] == ' ' { n++ } }; return n + len(s[1:]) }"},
	{"p", "[T any, PT interface{ *T; Set(int) }](n int) T { var t T; PT(&t).Set(n); return t }"},
	{"m", "[M ~map[K]V, K comparable, V ~int | ~int64](m M, k K) V { m[k]++; delete(m, k); return m[k] + V(len(m)) }"},
	{"n", "[F ~float32 | ~float64, I ~int](f F, i I) F { return F(i) + f/2 + min(f, 1) }"},
}

// parametrized is a file of n generic functions of eight kinds, none
// of which is called: arithmetic and a conversion of a constant, a
// comparison in a range over a slice, an index of a type parameter
// with a slice under it, make and append over the keys of a map, an
// index and a slice of a string or a slice of bytes, a method through
// a pointer to a type parameter, a map under a type parameter that is
// indexed and deleted from, and a conversion between type parameters
// with min.
func parametrized(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		kind := genericFuncs[at%8]
		fmt.Fprintf(&src, "func %s%d%s\n", kind[0], at, kind[1])
	}
	return src.String()
}

// genericCalls is a file of n declarations of calls of generic
// functions, in groups of eight: two generic functions, a call that
// infers its type arguments, one that gives them, a function value
// inferred from the type of its variable, a generic function as an
// argument, a generic function that calls one in its body, and a call
// with type arguments given in part.
func genericCalls(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		g := at - at%8
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "func Map%d[T, U any](s []T, f func(T) U) []U { r := make([]U, 0, len(s)); for _, x := range s { r = append(r, f(x)) }; return r }\n", g)
		case 1:
			fmt.Fprintf(&src, "func Id%d[T any](x T) T { return x }\n", g)
		case 2:
			fmt.Fprintf(&src, "var a%d = Map%d([]int{1, 2}, func(i int) string { return \"\" })\n", g, g)
		case 3:
			fmt.Fprintf(&src, "var b%d = Map%d[int, float64]([]int{3}, func(i int) float64 { return 0 })\n", g, g)
		case 4:
			fmt.Fprintf(&src, "var c%d func(string) string = Id%d\n", g, g)
		case 5:
			fmt.Fprintf(&src, "var d%d = Map%d([]string{\"x\"}, Id%d)\n", g, g, g)
		case 6:
			fmt.Fprintf(&src, "func s%d[K comparable, V any](m map[K]V, k K) V { return Id%d(m[k]) }\n", g, g)
		default:
			fmt.Fprintf(&src, "var e%d = s%d(map[string]int{\"a\": 1}, \"a\") + len(Map%d[int]([]int{}, Id%d[int]))\n", g, g, g, g)
		}
	}
	return src.String()
}

// genericMethods is a file of n declarations of methods of generic
// types, in groups of eight: a generic struct type, a method of a
// value and one of a pointer receiver, a method that calls the
// others, a generic map type, a method with two receiver type
// parameters, a variable that calls methods of an instance, and a
// method value of one.
func genericMethods(n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		g := at - at%8
		switch at % 8 {
		case 0:
			fmt.Fprintf(&src, "type T%d[P any] struct{ x P; n int }\n", g)
		case 1:
			fmt.Fprintf(&src, "func (t T%d[P]) Get() P { return t.x }\n", g)
		case 2:
			fmt.Fprintf(&src, "func (t *T%d[P]) Set(x P) { t.x = x; t.n++ }\n", g)
		case 3:
			fmt.Fprintf(&src, "func (t *T%d[Q]) Swap(x Q) Q { old := t.Get(); t.Set(x); return old }\n", g)
		case 4:
			fmt.Fprintf(&src, "type M%d[K comparable, V any] map[K]V\n", g)
		case 5:
			fmt.Fprintf(&src, "func (m M%d[K, V]) Keys() []K { r := make([]K, 0, len(m)); for k := range m { r = append(r, k) }; return r }\n", g)
		case 6:
			fmt.Fprintf(&src, "var v%d = len(M%d[string, int]{}.Keys()) + (&T%d[int]{}).Swap(1) + T%d[int]{}.Get()\n", g, g, g, g)
		default:
			fmt.Fprintf(&src, "var f%d = (*T%d[string]).Set\n", g, g)
		}
	}
	return src.String()
}

// ownMethods are the groups of eight declarations of check/mtparams: a
// generic struct type, three methods with type parameters of their
// own, one of them with a pointer receiver, a plain type with one
// generic method, and calls that infer the methods' type arguments and
// that give them. # stands for the number of the group.
var ownMethods = [8]string{
	"type S#[T any] struct{ x T }",
	"func (s S#[T]) Map[U any](f func(T) U) U { return f(s.x) }",
	"func (s S#[T]) Pair[U, V any](u U, v V) (T, U, V) { return s.x, u, v }",
	"func (s *S#[T]) Fold[A any](a A, f func(A, T) A) A { return f(a, s.x) }",
	"type L# struct{}",
	"func (L#) Id[P comparable](p P) P { return p }",
	"var a# = len(S#[int]{}.Map(func(i int) string { return \"\" }) + L#{}.Id(\"x\"))",
	"var b# = (&S#[string]{}).Fold[int](0, func(a int, s string) int { return a + len(s) }) + L#{}.Id[int](1)",
}

// grouped is a file of n declarations of kinds, eight to a group that
// shares the number of its first.
func grouped(kinds [8]string, n int) string {
	var src strings.Builder
	src.WriteString("package p\n\n")
	for at := range n {
		src.WriteString(strings.ReplaceAll(kinds[at%8], "#", strconv.Itoa(at-at%8)) + "\n")
	}
	return src.String()
}
