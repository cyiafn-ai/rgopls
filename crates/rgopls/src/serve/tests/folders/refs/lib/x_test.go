package lib_test

import (
	"example.com/refs/lib"
	"example.com/refs/mid"
)

// Named is a name of the test.
var Named = lib.New("x").Name + mid.Middle.Name

var count = lib.Count + lib.Limit + lib.TestNew().Age
