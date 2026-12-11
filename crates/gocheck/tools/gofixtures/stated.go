package main

// statements are declarations of one file of package p whose
// functions have bodies of statements that go straight on.
var statements = []string{
	`var g int

func f(x int) int {
	y := x + 1
	var z, w = 1, "a"
	_ = w
	y++
	y += 2
	g = y
	const c = 3
	{
		q := c
		_ = q
	}
	unused := 1
	return y
}

func h() (r int) {
	r = 1
	{
		r := 2
		_ = r
		return
	}
}

func k() int {
	panic(1)
}

func m() int {
	x := 1
	x = 2
}

func n(ch chan int) {
	ch <- 1
	go n(ch)
	defer len("a")
	1 + 2
	len
	int
	a, b := 1
	a, b := 1, 2
	a.x = 3
	_ = b
	return 1
}`,
	`type S struct{ f int }

var m map[string]S
var ms map[string]*S

func g() (int, string) { return 1, "a" }
func v() {}

func f1(x int) (int, error) {
	x := x
	var y = y
	s := "a"
	s++
	s += 1
	s -= "b"
	const c int8 = 127
	c++
	c += 1
	m["a"].f = 1
	ms["a"].f = 2
	(m["a"]) = S{}
	g() = 1
	var ro <-chan int
	ro <- 1
	var i interface{}
	i <- 1
	a, b := g()
	_, _ = a, b
	a, b = g(), 1
	var v1, v2 = g()
	_ = v1
	x, ok := m["a"]
	_ = ok
	return g()
}

func f2() int {
	return
}

func f3() (a, b int) {
	return 1
}

func f4() (int, int) {
	return 1, 2, 3
}

func f5() {
	return v()
}

func f6() int {
	x := 1
	{
		x := 2
		x = 3
	}
	_ = x
	return 1
}

func f7() int {
	var t S
	t.f = 1
	var u S
	u = S{}
	var w int
	w, w2 := 1, 2
	{
		panic("x")
	}
}

func f8() string {
	(panic)("x")
}

func f9(p *int) {
	*p = 1
	p = nil
	var q *int
	*q = 1
	var r []int
	r[0] = 1
	var z int
	z, _ = 1, 2
	var nn = nil
	_ = nn
	_ = nil
	go int(1)
	defer v()
	go println()
	defer recover()
	defer f9
	1 = 2
	v() = 3
}`,
	`var a = f()
var b = 1
func f() int { return b }
var c = g()
func g() int { x := d; return x }
var d = 2
var e = h()
func h() int { return e }
type T struct{}
func (T) m() int { return k }
var k = T{}.m()
var l = n()
func n() int { var z = o; _ = z; return 0 }
var o = 3`,
	`func f(p int) (r int) {
	var a, b int
	a = 1
	b++
	c := 0
	c += 1
	d := 0
	d = d
	e := 0
	_ = e
	var g int
	{
		g := 1
		{
			h, g := 2, 3
			_ = h
		}
	}
	i, j := 1, 2
	i, j = j, i
	k := []int{}
	k[0] = 1
	l := map[int]int{}
	l[1]++
	var m struct{ f int }
	m.f = 1
	n := &m
	n.f = 2
	return
}
func g(x int) int {
	{
		x := 1
		_ = x
	}
	var y int
	return y
}`,
	`func g() (int, string)
func h() (a, b int) { return g() }
func k() (int, error) { return h() }
func l() int { return g() }
func m() (int, string) { x, y := g(); return x, y }
func n() (bool) { var i any; _, ok := i.(int); return ok }
func o() (int, bool) { var c chan int; v, ok := <-c; return v, ok }
func p() (int, bool) { var mm map[string]int; return mm["a"] }
func q() { var mm map[string]int; v, ok := mm["a"]; v, ok = mm["b"]; _, _ = v, ok }
func r() { var a, b = 1; var c, d int = g(); var e, f = g(); _, _, _, _, _ = a, b, c, d, f }
func s() { a, b, c := g(); _ = a }
func t() { var x int; x, y := g(); _ = y }
func u() (x int) { x, y := 1, 2; _ = y; return }
func v() (x, y int) { return 1, "a" }
func w() (error) { return nil }
func x() (int) { return nil }`,
	`type S struct{ f int }
var m map[string]S
func f() {
	m["a"].f = 1
	S{}.f = 1
	1 = 1
	len = 2
	int = 3
	"a"[0] = 'b'
	var s string
	s[0] = 'b'
	f = nil
	var p *S
	p.f = 1
	(*p).f = 2
	var a [2]int
	a[5] = 1
	_ = 1, 2
	a, b = 1
	x := 1, 2
	y, z := g()
	1, 2 := 3, 4
	m["b"], m["c"] := S{}, S{}
	q, q := 1, 2
	_ := 1
	_, _ := 1, 2
}
func g() {}`,
	`func g() int
func h()
type T struct{}
func (T) m() {}
func f(ch chan int, i any) {
	g()
	h()
	(g())
	(h())
	<-ch
	(<-ch)
	ch
	1
	"s" + "t"
	len("a")
	len
	append([]int{}, 1)
	copy([]int{}, []int{})
	print()
	recover()
	panic(1)
	T{}.m()
	T{}.m
	T.m(T{})
	T
	i.(int)
	[]int{}
	undefined
	undefined()
	go g()
	go h()
	go len("a")
	go T{}.m()
	defer g()
	defer close(ch)
	defer int(1)
	defer T.m(T{})
	defer panic(2)
	go undefined()
	defer (g())
}`,
	`func a() int { return 1; ; }
func b() int { panic(1) }
func c() int { (panic(1)) }
func d() int { { return 1 } }
func e() int { { { panic("x") } } ; }
func f() int { panic }
func g() int { x := 1; _ = x }
func h() int { }
func i() (r int) { r = 1 }
func j() int { print(); }
func k() int { var panic int; panic(1) }
func l() int { panic(1); x := 2 }`,
	`func f() {
	const a = iota
	const (
		b = iota
		c
		d, e = iota, 2 * iota
		g
	)
	const h int8 = 300
	const i = h
	const k, l = 1
	const m = len("abc")
	var n = m
	var o, p = 1, 2, 3
	var q, r, s = 1, 2
	var t int = "a"
	var u, v int = 1, "b"
	var w = w
	var x = nil
	var y []int = nil
	var z map[[]int]int
	_, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _ = a, b, c, d, e, g, i, n, o, q, t, u, w, x, y, z
	_, _, _ = k, s, v
}`,
	`type I int
type F float64
type U uint8
func f() {
	var a I
	a++
	a += 1
	a += 1.5
	a <<= 2
	a <<= 1.5
	a /= 0
	a %= 0
	var b F
	b++
	b %= 2
	b /= 0
	var c U = 255
	c++
	c += 256
	var d bool
	d++
	var e string
	e += "a"
	e += 'b'
	var p *int
	p++
	*p++
	var s []int
	s[0]++
	s += s
	var m map[string]int
	m["a"]++
	m["a"] += 1
	var x, y int
	x, y += 1, 2
	const k = 1
	k++
	k += 1
	1++
	var u any
	u++
	_ = u
	var cpx complex64
	cpx++
	cpx /= 0
}`,
	`type C chan int
func f() {
	var c C
	c <- 1
	c <- "a"
	var r <-chan int
	r <- 1
	var s chan<- string
	s <- "a"
	s <- 1
	var i int
	i <- 1
	undefined <- 1
	c <- undefined
	var cc chan [2]int
	cc <- [2]int{}
	cc <- nil
	var ci chan interface{ m() }
	ci <- 1
	ci <- nil
}`,
	`func f() (a int, b string) {
	{
		a := 1
		_ = a
		return
	}
}
func g() (a int, _ string) {
	{
		var a int
		_ = a
		return
	}
	return
}
func h() (x int) {
	const x2 = 1
	{
		const x = 2
		return
	}
}
func i() (int, string) {
	return
}
func j(v int) (r int) {
	{
		r, s := 1, 2
		_ = s
		r++
		return
	}
}`,
	`var x = 1
func f() int {
	return y
}
var y = g()
func g() int { return f() }
func h() {
	var a T
	_ = a
}
type T struct{ f int }
func (t T) m() int { return t.f + z }
var z = T{}.m()`,
	// Assignments that fail and what they leave unused, operators
	// that overflow a constant, and arguments of calls that fail.
	`const c uint8 = 0
const d int8 = 127
var bad undefinedT
var arr [3]int
func f() {
	var x int
	x = "a"
	x += "b"
	_ = x
	c--
	d++
	y := 1
	bad = y
	arr[5]++
	a := 1
	undefined(a)
	b := 1
	_ = len(b...)
	e := 1
	_ = int(e, e)
	var g, h int
	g, h = "a", 1.5
	var k int
	k = 1, 2
	var l int
	(l) := 1
	const m = 1
	m, n := 2, 3
	_ = n
}`,
	// A constant that inherits its value reports its errors at its
	// name, and only its own.
	`func f() {
	const (
		a uint8 = 256 + iota
		b
	)
	var x int = "s"
	_ = x
}`,
	// What a declaration puts off is checked before the names it
	// declares are: errors in that order.
	`func f(y int) {
	y := make(map[[]int]int)
}
func g() {
	var x int
	var x map[[]int]int
}
func h() {
	const c = 1
	const c = len(map[[]int]int{})
}`,
	// A call of what is invalid with no error before is a statement
	// all the same.
	`func (w *1.5) Uint(x uint) { w.Uint64(uint64(x)) }`,
	// A shift in x <<= y that overflows has no place: Go reports at
	// the operator of an expression, and there is none.
	`const b = 1074
var v = 1
func f() {
	b <<= b
	v <<= 1 << 100
}`,
	// Go checks a method that differs again before it writes it into
	// the cause of an assertion: a cycle is reported twice.
	`var iota error
type T struct{ x int }
func (T) Error(x [iota.(T)]T) {
}`,
	// Control flow and local types are not checked yet.
	`func f() { if true {} }`,
	`func f() { for {} }`,
	`func f() { type T int }`,
}

// statedPackages are packages of several files with bodies. A call
// of panic ends only the body it is in, though another file has a
// call at the same place in its tree. The last two are no bodies.
var statedPackages = [][]string{
	{"package p\n\nfunc f() int {\n\tpanic(1)\n}\n", "package p\n\nfunc g() int {\n\tprint(1)\n}\n"},
	{"package p\n\nfunc f() int {\n\tprint(1)\n}\n", "package p\n\nfunc g() int {\n\tpanic(1)\n}\n"},
	// The names T and B of a broken file are left holding each other:
	// Go's isComplete walks the ring until its stack overflows.
	// Checks put off in one file are run while another is checked.
	{"package p\n\ntype T map[[]int]int\ntype U struct{ *E }\ntype E *int\ntype V *int\n", "package p\n\nvar x T\nvar y U\nfunc (V) m() {}\n"},
	{"package p", "package _\ntype(=[\"\"func()\n\tT", "package p\n\ntype T B\ntype B(T\nvar g=B("},
}
