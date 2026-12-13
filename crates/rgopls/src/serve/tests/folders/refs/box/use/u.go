// Package use reads the box.
package use

import "example.com/refs/box"

// N reads the field of two instances.
var N = box.B.V + len(box.Box[string]{V: "u"}.V)
