package main

// labeled are declarations of one file of package p with labels and
// branches to them: labels used, unused, declared twice or blank,
// goto forward and back, over declarations and into blocks, break and
// continue with labels that fit or do not, labels in function
// literals, and functions that end in a statement with a label.
var labeled = []string{
	`func f() {
L:
M:
N:
	_ = 1
_:
	for {
	}
}`,
	`func f() {
L:
	goto L
L:
	goto M
M:
	{
	L:
	}
}`,
	`func f(x int) {
	goto L
	var y int
	z := 2
L:
	_, _ = y, z
	goto M
	{
	M:
	}
	goto N
	if x > 0 {
	N:
	}
	goto O
}`,
	`func f(x int) {
	goto L
	{
		var y int
		_ = y
	}
L:
	goto M
	x, w := 1, 2
	_ = w
	{
	M:
	}
}`,
	`func f(x int) {
L:
	for {
		break L
		continue L
	}
M:
	switch x {
	case 1:
		break M
		continue M
	}
N:
	if x > 0 {
		break N
	}
O:
	{
		continue O
	}
	break P
	continue Q
	for {
		break M
	}
}`,
	`func f(x int) {
L:
	for {
		func() {
			break L
			goto L
		M:
		}()
		_ = func() int {
		L:
			for {
				break L
			}
			return 1
		}
	}
}`,
	`func f() int {
L:
	for {
		break L
	}
}
func g() int {
L:
	for {
		for {
			break L
		}
	}
}
func h() int {
L:
	for {
		for {
			break
		}
	}
}
func k(x int) int {
L:
	switch x {
	default:
		for {
			break L
		}
	}
}
func m(x int) int {
L:
	switch x {
	default:
		for {
			break
		}
		return 1
	}
	goto L
}
func n() int {
L:
	goto L
}
func o(x int) int {
L:
	if x > 0 {
		break L
	}
	for {
	}
}`,
	`func f() {
	goto L
//line other.go:40
	var x int
	_ = x
L:
}`,
	`func f() {
	goto L
L:
}
func g() {
	goto L
}
func h() {
L:
}`,
	`func f(x int) {
L:
	for x := 0; x < 3; x++ {
		switch {
		case x == 1:
			continue L
		case x == 2:
			break L
		default:
			goto L
		}
	}
M:
	for {
		if x > 0 {
			break M
		} else {
			continue M
		}
	}
}`,
	`var v = func() int {
L:
	for {
		break L
	}
	goto M
	return 1
M:
	return 2
}`,
	`func f() {
	goto L
	goto L
	{
	L:
	}
}`,
	`func f() int {
	for {
	L:
		break
	}
}
func g() int {
	for {
	L:
		{
			break L
		}
	}
}`,
}
