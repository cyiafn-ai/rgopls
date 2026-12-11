package main

// closures are declarations of one file of package p with function
// literals: in values of the package and of bodies, called, deferred,
// in the length of an array, in a constant declaration with iota, and
// what their bodies refer to before it is declared.
var closures = []string{
	`var f = func(x int) int { return x + g() }
var g = func() int { return 1 }
var h = func() { y := 1 }
var k = func() int {}
const c = len([2]int{})
var l = func() (r int) { r = c; return }
func m() int {
	n := 1
	q := func(a int) int {
		n++
		return a + n
	}
	_ = q(2)
	w := func() { panic(1) }
	w()
	func() { z := 2 }()
	return func() int { return n }()
}
var v = func() int { return v }()
var (
	a1 = func() int { return b1 }()
	b1 = 2
)
var bad = func(x int) { x = "s" }
type T struct{ f func() int }
var t = T{f: func() int { return 3 }}
var iotaf = [...]func() int{func() int { return 1 }}`,
	`const (
	c0 = iota
	c1 = len([2]func() int{func() int { return iota }})
	c2
)
type T [len([1]func(){func() {}})]int
type U [func() int { return 1 }()]int
func f() {
	x := func() int { return y }
	y := 1
	_ = x
	var z = func() int { return z }
	const k = iota
	defer func() { recover() }()
	go func(a int) {}(1)
	defer func() int { return 1 }()
	func() {}
	var g func(int) = func(s string) {}
	_ = g
	var h = func(p int) (q int) { p := 1; return }
	_ = h
}
var m = map[string]func(){"a": func() { _ = m }}
var n = func() func() int { return func() int { return 1 } }()
func r() (int, int) { return func() (int, int) { return 1, 2 }() }`,
	// A literal in a type, and one with results that does not end.
	`type T [func() int { return 1 }]int
var f = func() (int, string) { return 1 }
var g = func() int { if true {}; return 1 }`,
}
