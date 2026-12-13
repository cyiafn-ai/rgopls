// Package lib is a library.
package lib

// Named has a name.
type Named struct {
	Name   string
	Age    int
	hidden int
}

// Pair holds two.
type Pair struct{ Left, Right Named }

type inner struct{ Deep int }

// Sized has a field that is named as the constant below.
type Sized struct{ Limit int }

// Count counts.
var Count, Other = 1, 2

// Wrapped has a type that has no name outside.
var Wrapped inner

// Ünique follows a character of two UTF-16 units.
var /*😀*/ Ünique = len("é")

// Limit is a constant.
const Limit = 10

// New makes one.
func New(name string) *Named { return &Named{Name: name, hidden: Limit} }

func helper() int { return Count + Wrapped.Deep + local(Other) }

func local(n int) int {
	n += n
	return n + New("l").hidden + Ünique
}
