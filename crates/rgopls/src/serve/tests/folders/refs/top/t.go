// Package top sees the library only through the package between.
package top

import "example.com/refs/mid"

// Sum reads fields of the library.
var Sum = mid.Middle.Age + mid.Size + len(mid.Both.Left.Name) + mid.Box.Limit
