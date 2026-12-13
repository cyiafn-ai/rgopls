// Package box holds a type with a parameter.
package box

// Box holds one value.
type Box[T any] struct{ V T }

// B is a box of a number.
var B Box[int]

var n = B.V + Box[int]{V: 1}.V + len(Box[string]{V: "s"}.V)
