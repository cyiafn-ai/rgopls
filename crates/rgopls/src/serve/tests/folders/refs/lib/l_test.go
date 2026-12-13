package lib

var testOnly = helper() + Count

// TestNew is no test.
func TestNew() *Named { return New("t") }

var again = testOnly + TestNew().Age
