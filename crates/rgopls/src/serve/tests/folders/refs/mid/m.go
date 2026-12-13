// Package mid is between.
package mid

import (
	"example.com/refs/lib"
	"far.example"
)

// Middle is a value of the library.
var Middle = lib.Named{Name: "m", Age: lib.Limit}

// Both is a pair.
var Both lib.Pair

// Alias is the type of the library by another name.
type Alias = lib.Named

// Holder embeds.
type Holder struct {
	lib.Named
	Extra int
}

// Count is not the library's.
var Count = lib.Count + 1

// Size reads the field that is named as a constant, twice.
var Size = lib.Sized{Limit: lib.Limit}.Limit + lib.Sized{}.Limit

// Box has that field.
var Box lib.Sized

func use() int {
	return Middle.Age + Both.Left.Age + lib.Count + lib.Wrapped.Deep + out.V + /*😀*/ lib.Ünique
}
