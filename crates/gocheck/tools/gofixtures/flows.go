package main

// flows are declarations of one file of package p with control flow
// that has no labels: if, expression switches, for without range,
// break, continue and fallthrough in and out of place, duplicate
// cases, switches on values that cannot be compared, and functions
// that end or do not end in a terminating statement. A break with a
// label and a goto are declined.
var flows = []string{
	`func f(x int) int {
	if x > 0 {
		return 1
	} else if x < 0 {
		return -1
	} else {
		return 0
	}
}`,
	`func f(x int) int {
	if x > 0 {
		return 1
	} else if x < 0 {
		return -1
	}
}`,
	`func f(x int) {
	if x {
	}
	if 1 {
	}
	if nil {
	}
	if y := x; y == 1 {
		_ = y
	}
	if z := 2; true {
	}
}`,
	`func f() int {
	for {
	}
}
func g() int {
	for {
		break
	}
}
func h() int {
	for true {
	}
}
func k() int {
	for {
		switch {
		case true:
			break
		}
	}
}
func l() int {
	for {
		for {
			break
		}
	}
}`,
	`func f(x int) int {
	switch x {
	case 1:
		return 1
	default:
		return 2
	}
}
func g(x int) int {
	switch x {
	case 1:
		return 1
	}
}
func h(x int) int {
	switch x {
	case 1:
		fallthrough
	default:
		panic(1)
	}
}
func k(x int) int {
	switch x {
	case 1:
		break
	default:
		return 1
	}
}`,
	`func f(x int, s string, b bool, r rune, y float64) {
	switch x {
	case 1, 2, 1:
	case 2:
	case 1 + 1:
	}
	switch s {
	case "a", "b":
	case "a":
	}
	switch b {
	case true, false, true:
	}
	switch y {
	case 1.5, 1.5, 1:
	case 1.0:
	}
	switch r {
	case 'a', 97:
	}
	switch {
	case true:
	case true:
	case x == 1:
	}
}`,
	`func f(x int) {
	switch x {
	default:
	case 1:
	default:
	default:
	}
}`,
	`func f(x int, m map[int]int, s []int, g func()) {
	switch m {
	}
	switch s {
	case nil:
	}
	switch g {
	case nil, g:
	}
	switch x {
	case "a", 1.5, nil, true:
	}
	switch nil {
	}
	switch 1 << 70 {
	}
	switch f {
	}
	switch any(x) {
	case 1, "a", s, nil:
	}
	switch 1 {
	case 1.5, x:
	}
}`,
	`func f(x int) {
	break
	continue
	fallthrough
	for {
		break
		continue
		fallthrough
		func() {
			break
			continue
		}()
	}
	switch x {
	case 1:
		continue
		fallthrough
	case 2:
		if true {
			fallthrough
		}
		{
			fallthrough
		}
		fallthrough;
		;
	case 3:
		fallthrough
	}
	switch {
	default:
		fallthrough
	}
}`,
	`func f() {
	for i := 0; i < 3; i++ {
		_ = i
	}
	for i := 0; ; i := 1 {
	}
	for x := 0; x; x++ {
	}
	for i, j := 0, 1; i < j; i, j = i+1, j-1 {
	}
	for ; ; {
	}
	var k int
	for k = 0; k < 2; k++ {
	}
	for unused := 0; ; {
	}
}`,
	`func f(x int) {
	if a := x; a > 0 {
	} else if b := a; b > 0 {
		_ = a + b
	} else {
		c := b
	}
	switch y := x; y {
	case 1:
		z := 1
	case 2:
		var y string
		_ = y
	}
	for {
		v := 1
		if v > 0 {
			w := v
		}
	}
}`,
	`const c = 3
var v = func() int {
	if c > 2 {
		return c
	}
	for i := 0; i < c; i++ {
		switch i {
		case c, c - 1:
			continue
		}
	}
	return 0
}()
type T [func() int { for { return 1 } }()]int`,
	`type S struct{ a, b int }
func f(s S, p *S, a [2]int, i interface{ m() }, c chan int) {
	switch s {
	case S{1, 2}, S{}:
	}
	switch p {
	case nil, &s:
	}
	switch a {
	case [2]int{}, a:
	}
	switch i {
	case nil, s:
	}
	switch c {
	case nil, make(chan int):
	}
	switch struct{ f []int }{} {
	}
}`,
	`func f() int {
	{
		return 1
	}
}
func g() int {
	if true {
		return 1
	} else {
		for {
		}
	}
}
func h() int {
	switch {
	}
}
func k() int {
	switch {
	default:
		for {
		}
	}
}
func l() int {
	panic("x");
	;
}
func m(x int) int {
	if x > 0 {
		return 1
	} else if x < 0 {
		return -1
	} else if x == 0 {
		return 0
	}
}`,
	`func f(x int) {
	if x := "a"; x == "a" {
	}
	if x == 1 {
		x := 2
		x++
	}
	switch x := x; x {
	case 1:
		x := "s"
		_ = x
	}
	switch x {
	case 1:
		y := 1
	case 2:
		y := 2
		_ = y
	}
}`,
	`var x = 1
func f() {
	switch x {
	case 1:
	case int64(1):
	case 1 << 64:
	}
	switch uint8(x) {
	case 255, 256:
	}
	switch 1 {
	case 1, 1:
	}
	switch "a" {
	case "a" + "", "a":
	}
	switch 1i {
	case 1i, 1i:
	}
}`,
	`func f(x int) {
	if x == 1 {
	} else if x {
	} else if y := x; y {
	}
	for x = 0; x < 1; {
		x++
	}
	for x {
	}
	for "a" {
	}
	for f {
	}
}`,
	`func f(x int, y float64, u uint64, z any) {
	switch x {
	case -1, -1:
	case "a", "a":
	case int8(1), int8(1):
	case 1.0, 1:
	}
	switch u {
	case 1 << 63, 1<<63, 1<<64 - 1, 1<<64 - 1:
	}
	switch y {
	case 1.5, 1.7, 2.5, 2, -1.25, -1.5, 1e300, 1e300:
	}
	switch struct{ f []int }{} {
	case 1, struct{ f []int }{}:
	}
	switch z {
	case 1, 1, int8(1), "a", "a":
	}
}`,
	`func f(x int) int {
	switch {
	case x > 0:
		if x > 1 {
			break
		}
		return 1
	default:
		return 2
	}
}
func g(x int) int {
	for {
		if x > 0 {
		} else {
			break
		}
	}
}
func k(x int) int {
	for {
		if x > 0 {
		}
	}
}
func h(x int) int {
	for {
		if x > 0 {
			{
				break
			}
		}
		switch {
		default:
			break
		}
		for {
			break
		}
	}
}`,
	`func f(x int) {
	switch x {
	case 1:
		if true {
			fallthrough
		}
	default:
		if true {
			fallthrough
		}
		{
			fallthrough
		}
		for {
			fallthrough
		}
		switch {
		case true:
			fallthrough
		default:
		}
	}
}`,
	`func f() {
	for {
		break L
	}
}`,
	`func f() {
	goto L
}`,
	`func f() {
	for {
		continue L
	}
}`,
}
