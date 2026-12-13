package main

import (
	"fmt"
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
