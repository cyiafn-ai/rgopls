package main

// invocations are declarations of one file of package p that call
// functions, method values and expressions, values of function types
// and append.
var invocations = []string{
	`func f(a int, b ...string) (int, error)
func g() (int, string)
func h(x int, s string) {}
type T struct{ n int }
func (t T) M(x int) int
func (t *T) P() []int

var a, e = f(1, "x", "y")
var b = f(1)
var c = h(g())
var d = append([]byte{}, "abc"...)
var s = append([]int{1}, 2, 3)
var s2 = append(nil, 1)
var s3 = append(s, s...)
var t T
var m = t.M(2)
var mm = T.M(t, 3)
var p = (&t).P()
var x, y, z = g()
var w = g()
var q = len(g())
var r = f(1, []string{}...)
var u = h(1, 2, 3)
var v = h(1)
var k = T.M(t)
var l = m(1)
var n = println(g())
var o = f(g())
var oo = min(g())`,
	`func f(a int, b ...string) (int, error)
func g() (int, string)
func h(x int, s string)
func k(xs ...int) int
type T struct{ n int }
func (t T) M(x int) int
func (t *T) P(...int) []int
type I interface{ m(int) (string, bool) }

var i I
var a0 = f(g()...)
var a1 = h(1, "a"...)
var a2 = k(g()...)
var a3 = k([]int{1}...)
var a4 = k(1, []int{2}...)
var a5 = f(undefined, 1)
var a6 = h(nil, nil, nil)
var a7 = k("s", 1.5, nil)
var a8 = i.m(1)
var a9, a10 = i.m("x")
var b0 = T{}.P()
var b1 = (*T).P(nil, 1, 2)
var b2 = [3]int{}[0](1)
var b3 = len([2]int{k()})
const c0 = k()
var b4 [k()]int
var fv func(int, ...func()) (a, b int)
var b5, b6 = fv(1, nil, nil, fv)
var b7 = fv
var b8 = b7(2)
var b9 = h(1, "x")
var c1 = k(1, 2, 3)()
var c2 = (k)(1)
var c3 = f(1, 'a')
var c4 = append([]int{}, g())
var c5 = append(g())
var c6 = append()
var c7 = append([]byte{}, []byte("x")...)
var c8 = append([]byte(nil), 1, 2...)
var m map[string]int
var c9 = k(m["a"])
var d0 = k(m["a"], m["b"])
var d1 = h(1, g())
var d2, d3 = m["a"]
var d4, d5, d6 = g()
var d7 = new(int)
var d8 = k(*d7, len(m))`,
	`func f() T
type T [len([1]T{f()})]int
func g() (U, int)
type U [len([1]int{1})]U
var x, y = g()
func h() *V
type V struct{ a [len([1]*V{h()})]int }`,
	`func f(int, string, bool, any)
var m map[string]int
var a = f(m[undefined], "", true)
var b = f(1, 2, 3, 4, 5)
var c = f(nil, 'a', 1 < 2, 1.5)
var d = f(m["a"], "x", false, nil, [m[1]]int{})
func g(...[]int)
var e = g(nil, 1)
var e2 = g()
var e3 = g(nil...)
var e4 = g([][]int{}...)
func k(a int, b ...float64)
var k1 = k()
var k2 = k(1, 2, 3, 4.5, "x")
var k3 = k(1, nil...)
var k4 = k(1, 2, []float64{}...)`,
	`type B []byte
type S string
var bs B
var s S
var a = append(bs, s...)
var b = append(bs, "x"...)
var c = append([]byte{}, []byte{}...)
var d = append(nil...)
var e = append("s")
var f = append([]int(nil), 1.5, 'a', nil)
var g = append([]any{}, nil, 1, "a")
var h = append(bs)
var i = append(bs, 1, s...)
var j = append([]rune{}, "ab"...)
var k = append(s, "a"...)
var l = append(B{}, B{}...)
var m = append([]int{}, []int{}...)
var n = append([]int{}, 1, []int{}...)
var o = (append)([]string{}, "a")
var p = append(bs, s)
var q = append(nil, nil)
var r = append([]byte(nil), string(""))
var t = append(bs, 1<<10)`,
	`type T struct{ n int }
func (T) M(int) int
func (*T) P() (int, int)
type I interface{ m(...int); n() I }
var i I
var t T
var a = i.m(1, 2)
var b = i.n().n().m
var c = i.n()
var d = I.m(i, 1, 2, 3)
var e = T.M
var f = e(t, 1)
var g = (*T).M(&t, 1)
var h, h2 = (&t).P()
var j, j2, j3 = t.P()
var k = t.P
var l = T.P
var mm = (T{}).M(1)
var n = new(T).P
var o int = t.M(1) + f + len([1]int{t.M(2)})
const p = len([1]int{t.M(2)})
const q = len([1]int{})
var r [len([2]int{t.M(1)})]int
var s, s2 = i.n()
var u = i.n().m(g)`,
	`func f() (int, error)
func g() int
func h()
var a, b = f()
var c, d = g()
var e, ff = h()
var x, y, z = f()
var u, v int = f()
var w, q string = f()
var m map[int]int
var mm, ok = m[1]
var n, ok2 int = m[1]
var o = f()
var r = h()
var s = g(), 1
var t = (f())
var i, j = (f())
var k = g(g())
var l = g(h())
var p = len(f())
var p2 = cap(h())
var p3 = println(f())
var p4 = print(h())
var p5 = max(f())
var p6 = complex(f())
var p7 = copy(f())
var p8 = delete(f())
var p9 = new(f())
var q1 = make(f())
var q2 = []int{f()}
var q3 = f() + 1
var q4 = -f()
var q5 = f().x
var q6 = f()[0]
var q7 = int(f())`,
	`type F func(int) (int, string)
var fv F
var a, b = fv(1)
var c = fv
var d = c(1, 2)
func g(...int) int
var e = g(1, 2, 3, g(), g(1))
var x = []func() int{}[0]()
var y = map[string]func(){}["a"]()
var z = (*F)(nil)
var zz = (*z)(1)
var w = struct{ f func() int }{}.f()
func h() (a, b int)
var q = h
var r = -q
var s = println(r(), 1)
var t = println(println())
func k(func()) int
var u = k(k)
var v = k(nil)
var o = k(println)
var o2 = k(len)
var o3 = k(int)
func init()
var o4 = init()
func main()
var o5 = main()
var o6 = p()`,
	// The only argument of a call spreads, and each value keeps the
	// call as its expression: in a refusal and in too many.
	`func g() (int, string)
func h2(s string, x int)
func k(x int) int
var a = h2(g())
var b = k(g())
var c = h2(g(), 1)
func v(a ...string)
var d = v(g())`,
	// The names of the values of a call, and a selector that fails
	// as an argument, whose type is the invalid type.
	`func g3() (int, int, string)
func g4() (int, int, int, string)
func g5() (int, int, int, int, bool)
var a = min(g3())
var b = max(g4())
var c = min(g5())
func f(int)
var t struct{ n int }
var d = f(1, t.m)
var e = f(t.m, t.n, 1)`,
}
