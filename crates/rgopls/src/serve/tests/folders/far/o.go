// Package out is outside the workspace.
package out

import "example.com/refs/lib"

// V is a value.
var V = lib.Count + lib.Limit

// W uses V.
var W = V + V
