package main

// typed are declarations of one file of package p that declare types
// or write types that are no names and no pointers.
var typed = []string{
	`type T int
var a T = 1
var b = a + 1
const c T = 2
var d int = a
var e T = d
var f = T(d) + c`,
	`type A = int
var a A = 1
var b int = a
const c A = 2
var d A = "x"
var e string = a`,
	`type T int
type U T
type V = U
var a V
var b T = T(a)
var c U = a
var d T = a
var e = a == c
var f = a == b`,
	`type T *T
var a T
var b = *a
var c T = b
var d = a == b
var e = *b`,
	`type T []T
var a T
var b = a == nil
var c []T = a
var d T = c
var e = a == a`,
	`type T map[int]T
var a T
type U chan U
var b U
var c = <-b
var d, ok = <-c`,
	`type T [2]T
var a T`,
	`type T [2]T
var a T
var b = a == a
var c [2]T = a`,
	`type T [2]*T
var a T
var b = a == a
var c = *a
var d *T = &a`,
	`type T map[T]int
var a T`,
	`type T T`,
	`type T T
var a T
var b = a == a`,
	`type T = T`,
	`type T = T
var a T = 1`,
	`type A = B
type B = A
var a A
var b B`,
	`type A B
type B A
var a A
var b B = a`,
	`type A B
type B = A
var a A
var b B = a`,
	`type A = B
type B A
var a A
var b B = a`,
	`type A = *A`,
	`type A = []A
var a A`,
	`type A = [2]A
var a A`,
	`type A = *B
type B = *A
var a A = nil`,
	`type A = *B
type B *A
var a A
var b B = a
var c = *b
var d = *a`,
	`type B *A
type A = *B
var a A
var b B = a`,
	`type A [2]B
type B [2]A
var a A`,
	`type A [2]B
type B = A
var a A`,
	`type A [2]B
type B = [2]A
var a A
var b B
var c = b == b`,
	`type A = [2]B
type B [2]A
var b B`,
	`type A B
type B C
type C A
var a A`,
	`type A B
type B C
type C = A
type D = C
var d D = 1`,
	`type A = B
type B = C
type C = D
type D = A
type E = D`,
	`type A = B
type B = C
type C = int
var a A = 1
var b int = a`,
	`type C = B
type B = A
type A int
var c C = 1.5`,
	`type A (B)
type B (A)`,
	`type A (B)
type B = A`,
	`type A (B)
type B = A
var x A
var y = x == x`,
	`type A = (A)`,
	`type A (A)
var a A`,
	`type A (B)
type B int
var a A = 1`,
	`type T [c]int
const c = 2
var a T
var b [2]int = a
var d [3]int = a`,
	`const c T = 1
type T [c]int`,
	`type T [c]int
const c T = 1`,
	`type T [c]int
const c = T(1)`,
	`type T int
const c T = 2
type U [c]T
var u U
var v [2]T = u`,
	`var x T
type T [x]int`,
	`var x int
type T [x]int
var y [x]string
var z [x + 1]int`,
	`const b = a
var a [b]int`,
	`const c [c]int = 1`,
	`const c = 1
var a [c]int
var b [c + 1]int
var d [c - 1]int
var e [c - 2]int
var f [c / 2.0]int
var g [c << 70]int`,
	`var a [1.0]int
var b [1.5]int
var c [-1]int
var d ["a"]int
var e [1 << 62]int
var f [1 << 64]int
var g [x]int
var h [int]int`,
	`var a [nil]int
var b [true]int
var c ['a']int
var d [1i]int
var e [0]int
var f [...]int
var g [(2)]int
var h [0i]int`,
	`const c float64 = 2
const d int8 = -1
const e uint8 = 3
const f string = "s"
var a [c]int
var b [d]int
var g [e]int
var h [f]int`,
	`var s uint
var a [1 << s]int
var b [uint8(3)]int
var c [9223372036854775807]int
var d [9223372036854775808]int
var e [1e2]int
var f [1 << 100 >> 98]int
var g [2.5 * 2]int`,
	`type T int
var a [T(2)]int
var b [2]int = a
const c = 1.0
var d [c]int
const e = 'b'
var f [e]bool
var g [len]int
var h [iota]int`,
	`const (
	a = iota
	b [iota]int = 1
	c [iota + 1]int = nil
)
var d [_]int
var e [1 == 1]int
var f [1 +]int`,
	`var a [2][3]int
var b [3][2]int = a
var c [2][3]int = a
var d = a == c
var e [][]int
var f [][2]int
var g [2][]int
var h = g == g`,
	`var a map[[]int]int
var b map[map[int]int]int
var c map[[2][]int]int
var d map[*int]int
var e map[any]int
var f map[chan int]int
var g map[comparable]int
var h map[error]string`,
	`type T []int
var a map[T]int
var b map[x]int
var c map[int]x
var d map[[2]T]int
var e map[[2]int]T
var f map[int]int = e
var g map[1]int
var h map[int]2`,
	`var a map[K]int
type K []K
type L map[L]int
type M map[int]M
type N [2]map[N]int
var n N
var o = n == n`,
	`var a map[int]string
var b map[int]string = a
var c map[string]int = a
var d = a == nil
var e = a == b
var f = a != nil
var g map[int]string = nil
var h = nil == a`,
	`var a chan int
var b <-chan int = a
var c chan<- int = a
var d chan int = b
var e chan int = c
var f <-chan int = c
var g = a == b
var h = b == c`,
	`type C chan int
type D chan int
var c C
var d D = c
var e <-chan int = c
var f chan int = c
var g C = f
var h = c == d`,
	`type R <-chan int
type S chan<- int
var c chan int
var r R = c
var s S = c
var t R = s
var u chan int = r
type C chan int
var v C
var w R = v`,
	`var a chan (<-chan int)
var b chan<- chan int
var c chan<- (chan int)
var d <-chan <-chan int
var e chan (chan<- int) = a
var f = <-a
var g = <-<-a
var h = <-d`,
	`var ch chan int
var a = <-ch
var b, ok = <-ch
var c, d = (<-ch)
var e, f int = <-ch
var g, h bool = <-ch
var i, j, k = <-ch
var _, _ = <-ch`,
	`var s chan<- int
var a = <-s
var b = <-1
var n int
var c = <-n
var d, e = <-s
var f, g = <-undefined
var h = <-nil
var i, j = <-nil`,
	`type B bool
type T [2]T
var ch chan T
var a = <-ch
var b, c = <-ch
var r <-chan string
var d, e B = <-r
var f string, g B
var h, i any = <-r
var j, k = ((<-r))`,
	`var ch chan int
var a, b = <-ch, 1
var c = <-ch + 1
var d = <-ch == 2
var e = -<-ch
var f, g = 1, <-ch
var ok, v = <-ch
var h bool = ok
var p = &<-ch`,
	`var b []byte
var s = string(b)
var r []rune
var t = string(r)
var u = []rune(s)
var v = []byte(s)
var w = []int(s)
var x = string(w)`,
	`type B []byte
type S string
var b B
var s = S(b)
var c = B(s)
type MyByte byte
var m []MyByte
var t = string(m)
var n = []MyByte(t)
type R []rune
var u = R(s)`,
	`var a = []byte("abc")
const c = []byte("a")
var d = []rune("abc")
var e = []byte(1)
var f = []byte('a')
var g = []string("a")
var h = [1]byte("a")
var i = []uint8("")`,
	`var s []int
var a = [2]int(s)
var p = (*[2]int)(s)
var q = [2]string(s)
var r = (*[2]string)(s)
var t = [0]int(s)
var u = (**[2]int)(s)
var v = []int(a)
var w = []int(p)`,
	`type S []int
type A [2]int
type P *A
var s S
var a = A(s)
var p = (*A)(s)
var q = P(s)
var r = [2]int(s)
type E int
var t = [2]E(s)`,
	`type A [2]int
type B [2]int
var a A
var b = B(a)
var c B = a
var d [2]int = a
var e A = d
var f = a == b
var g = a == d
var h = [3]int(a)`,
	`type T int
var p *T
var q = (*int)(p)
var r *int = p
var s = (*T)(q)
var t = (*string)(p)
var u = (**int)(&p)
var v = p == q`,
	`type P *int
var p P
var q = (*int)(p)
var r *int = p
var s P = r
type Q *int
var t Q = p
var u = Q(p)
var v = *p`,
	`type T int
type P *T
type Q *T
var p P
var q Q = p
var r = Q(p)
var s *T = p
var t = (*int)(p)
var u = p == q
var v = p == s`,
	`var c chan int
var d = (<-chan int)(c)
var e = (chan int)(d)
var f = (chan<- int)(c)
var g = (chan string)(c)
type C chan int
var h = C(c)
var i = (<-chan int)(h)
var j = C(d)`,
	`var a = []int(nil)
var b = map[int]int(nil)
var c = chan int(nil)
var d = [2]int(nil)
var e = (*int)(nil)
var f = []int(1)
var g = map[int]int(a)
var h = (chan int)(b)`,
	`type T int
const a = T(1)
const b T = 1.0
const c = T(1.5)
const d = a + 1
const e = a + b
const f = a + int(1)
const g = T("a")
const h T = 1 << 70`,
	`type S string
const a = S(65)
const b S = "x" + "y"
const c = b + "z"
const d = b + 'z'
const e string = b
const f = string(b)
const g = len
type B bool
const h B = 1 < 2
const i = !h`,
	`type S string
var n int
var s = S(n)
type R rune
var r R
var t = string(r)
var u = S(r)
type F float64
var f F
var v = string(f)
var w = int(f)
var x = F(n)`,
	`type T int8
const a T = 127
const b = a + 1
const c = a * 2
const d = -a - 2
const e = a << 1
const f = a >> 1
const g = T(128)
const h = ^a`,
	`var s []int
var a = s == s
var b = s == nil
var c = nil == s
var m map[int]int
var d = m == m
var ch chan int
var f = ch == ch
var g = ch < ch
var h = s < s`,
	`var arr [2]int
var h = arr == arr
var i = arr < arr
var bad [2][]int
var j = bad == bad
var k = arr == nil
var l [3]int
var m = arr == l
var n = bad != bad`,
	`type T int
type U int
var t T
var u U
var a = t == u
var b = t == 1
var c = t == T(u)
var d = t < 1.5
var e = t < 2
var f = t == "s"
var g = t != t`,
	`var c chan int
var r <-chan int
var w chan<- int
var a = c == r
var b = r == w
var s []int
var t []string
var d = s == t
var x any
var e = x == s
var f = s == x
var g = x == c`,
	`type S []int
type M map[int]int
type A [2]S
var s S
var m M
var a A
var b = s == s
var c = m == m
var d = a == a
var e = s == nil
var f = a == nil
var g = s == m`,
	`var s []int
var a = s + s
var b = -s
var c = !s
var d = s + 1
var e = s << 1
var f = 1 << s
var m map[int]int
var g = m + m
var h = ^m`,
	`var arr [2]int
var i = arr + arr
var j = +arr
var ch chan int
var k = ch + ch
var l = ch && ch
var m = arr || arr
var n = arr + 1
var o = 1 + arr
var p = "s" + ch`,
	`type T int
var t T
var a = t + 1
var b = t + t
var c = t << 1
var d = 1 << t
var e = -t
var f = t + int(1)
var g = t + 1.5
var h = t / 0`,
	`type F float64
var x F
var i = x % 2
var j = x << 1
type S string
var s S
var k = s + "a"
var l = s + s
var m = s - s
var n = s + 1`,
	`type B bool
var bb B
var n = !bb
var o = bb && true
var p = bb && (1 < 2)
var q B = 1 < 2
var r bool = bb
var s = bb == true
var t = bb && r
var u = -bb`,
	`type T int
var t T
var a = *t
var b = &t
var c **T = &b
var d = **c
var e = &d
var f *T = e
var g *int = e`,
	`type T [2]T
var p *T
var a = *p
type U [2]U
var b = U(a)
var c = T(1)
var d = (*T)(nil)
var e = *d`,
	`var a = []int
var b = [2]int
var c = map[int]int
var d = chan int
var e = (chan int)
var f = [...]int
var g = *[]int
var h = &[]int`,
	`type T int
var a = T
var b = T + 1
const c = T
var d T = T
var e = &T
var f = *T
var g = -T
var h = T == T`,
	`var a int
type T a
type U [2]a
type V = a
type W map[a]a
type X chan a
type Y *a
var y Y`,
	`const c = 1
type T c
type U nil
type V len
type W iota
type X true
var x X
type Y = nil
type Z = c`,
	`type T undefined
var a T
type U = undefined
var b U
type V *undefined
var c V
type W []undefined
var d = W(nil)`,
	`type T int
type T string
var a T = 1`,
	`type T int
var T = 1
var a T`,
	`const T = 1
type T int
var a T`,
	`type int string
var a int = "x"
var b = 1
var c int = b`,
	`type any = int
var a any = 1
type string []byte
var s string = "x"
type error bool`,
	`type _ int
type _ = int
var a _
type _ [2]undefined`,
	`type init int
type main int
var a init
var b main`,
	`type T int
type t = T
var a t
var b T = a
type U = t
var c U = b`,
	`const a T = 1
type T int
const b T = "x"
const c U = 1
type U []int
const d []int = nil
const e [1]int = 1
const f = []int(nil)`,
	`const a map[int]int = nil
type P *int
const b P = nil
const c chan int = nil
type A = []int
const d A = nil
type I = int
const e I = 1`,
	`type A = []int
var a A
var b int = a
var c A = 1
type M = map[A]int
var m M
type C = chan A
var d = <-C(nil)`,
	`type T int
type S []T
type M map[T]S
type C chan M
type P *C
var p P
var c = *p
var m = <-c
var s S = nil
var t T = 1`,
	`var a T
var b = a + 1
var c = U(a)
type T int
type U = T
var d [n]T
const n = 2`,
	`var a = T(1)
type T int
var b = (T)(2)
var c = (*T)(nil)
var d = [](T)(nil)
var e = [2]*T(nil)`,
	`type (
	A int
	B = A
	C []B
)
type ()
type (
	D = C
)
var d D = C(nil)`,
	`type T int = 1
type U
type V int, string
type = int
type W =
var w W`,
	`type T [2]U
type U [2]V
type V [2]T
var t T`,
	`type T [2]U
type U *T
var t T
var u U = &t
var v = t == t`,
	`type T [1]U
type U [1]V
type V [1]int
var t T
var a [1][1][1]int = t
var b = t == a`,
	`type T int
var a any = T(1)
var b T = a
var c error = T(1)
var d = a == T(1)
var e = T(1) == a
var f comparable = T(1)`,
	`type E error
var e E
var a error = e
var b E = a
var c = e == a
var d = e == nil
type I = any
var i I = e
var j E = i`,
	`type T int
var p *T
var a = p == nil
var b = *p + 1
var c = &*p
var d T = *p
var e int = *p
var f = (*p) << 2`,
	`type A = *int
var a A
var b = *a
var c *int = a
var d A = c
var e = a == c
type B = A
var f B = a`,
	`type S = string
type T = S
var a T = "x"
var b = a + "y"
var c string = b
const d T = "z"
const e = d + d
var f = []byte(d)`,
	`var a [2]int
var b = &a
var c *[2]int = b
var d = *c
var e [2]int = d
var f = b == c
var g = *b == a`,
	`type T [2]int
var a T
var p = &a
var q *[2]int = p
var r = (*[2]int)(p)
var s *T = r
var t = (*T)(r)`,
	`var a [2]int
var b [2.0]int = a
var c [1 + 1]int = b
const two = 2
var d [two]int = c
var e [3]int = d
var f [two + 1]int = e`,
	`var m map[string][]int
var n map[string][]int = m
var o map[string][]string = m
var c chan []int
var d chan []int = c
var e chan [2]int = c
var f = <-c == nil
var g = <-d == <-c`,
	`type T int
var a [2]T
var b [2]int = a
var c = [2]int(a)
var d []T
var e = []int(d)
var f map[T]T
var g = map[int]int(f)`,
	`type T *U
type U *T
var t T
var u U = *t
var v T = *u
var w = t == *u
var x = T(u)
var y = U(t)`,
	`type T = [2]*T
var a T`,
	`type T = *[2]T
var a T
var b = *a`,
	`type A = [n]int
const n = len
type B = [m]int
const m B = 1`,
	`type T [T]int`,
	`type T [U]int
type U int`,
	`type T = [1]T`,
	`type A = B
type B = [2]A`,
	`type T int
var a [2]T
var b = a[0]`,
	`type T struct{}`,
	`type T interface{}`,
	`type T func()`,
	`type T[P any] int`,
	`type T = []int
var a = T{}`,
	`var a ...int`,
	`var a []...int`,
	`var a [...][...]int`,
	`var a chan
var b []
var c map[int]
var d [2]`,
	`type T int
var a T = nil
var b []int = 1
var c map[int]int = "s"
var d chan int = 1.5
var e [2]int = nil
var f []int = nil
var g T = 1.5`,
	`type T uint8
var a T = 255
var b T = 256
var c T = -1
var d = T(255) + 1
var e = T(1) << 8
var s uint
var f = T(1) << s
var g T = 1 << s`,
	`type T float32
var a T = 1 << 3
var s uint
var b T = 1 << s
type I int
var c I = 1 << s
var d = I(1 << s)
var e = T(1 << s)`,
	`type T int
var a, b T = 1, 2
var c, d T
var e, f T = 1
var g, h = T(1), T(2)
var i T = g + h
var j, k U
type U V
type V []U`,
	`type U map[T]*float64
type T = [][T(2)]uintptr
var a T
var b = a == nil`,
	`type T = A
type A = [nil + (*T)(a)]V
type V int
var a []int`,
	`type A [(*A)(nil) == nil]int`,
	`type A = [x]int
var a T
var f, g, h = A(a)
type T [1]T`,
	`var a T
var b = a
type T [1]T`,
	`var a T
var b T = undefined
type T [1]T`,
	`var a T
var b = T(undefined)
type T [1]T`,
	`var a T
var b, c = a
type T [1]T`,
	`var a T
var b = &a
type T [1]T`,
	`var d U = 017 << 1074
type U A`,
	`type U undefined
var a U = 1 << 1074
var b U = 1
const c = U(1 << 1074)
var d = U(1) + 1<<1074`,
	`type A [3]U
type U = map[[int]uint8]*V
type T = U
var f, g = *U(d)
var d T
type V [T(2)][]T`,
	`var f, g T = A(a)
type T = chan<- ((string))
type A [g & 511]map[**string]x`,
	`type T = U
type U = [T(1)]int
var a T
var b U
var c = a == b`,
	`type T = U
type U = []V
type V [len]T
var a T
var b U = a`,
	`type A = undefined
var i int
var c = A(1) + i
var d = i + A(1)
var e = A(1) == i
var f = A(1) + 1
var g A = A(1)
var h int = A(1)`,
	`type T [*(*T)(nil)]int
type U [<-(chan U)(nil)]int
type V [V(1)]int`,
	`type A = undefined
var b = int(A(1))
var c = -A("x")
var d = !A(1)
var e = *A(1)
var f = <-A(1)
var g = A(1) << 1
var h = 1 << A(1)
var i [A(1)]int
var j = A(i)`,
	`type U = struct{ x T }
type T = [(*T)(nil) == (*U)(nil)]int`,
	`type U = struct{ x T }
type T = [(*U)(nil) == (*T)(nil)]int
var a = T(1) == U(2)`,
	`type U = struct{ x T }
type T = [(*T)(nil) == (*int)(nil)]int`,
	`type U = struct{ x T }
type T = [(*int)(nil) == (*U)(nil)]int`,
}

// typedPackages are packages of several files that declare types.
var typedPackages = [][]string{
	{"package p\n\ntype T int\n", "package p\n\nvar a T = 1\n"},
	{"package p\n\nvar a T = 1\n", "package p\n\ntype T int\n"},
	{"package p\n\ntype A = B\n", "package p\n\ntype B = A\n"},
	{"package p\n\ntype B = A\n", "package p\n\ntype A = B\n"},
	{"package p\n\ntype A B\ntype C = D\n", "package p\n\ntype B A\ntype D = C\n"},
	{"package p\n\ntype A [2]B\n", "package p\n\ntype B [2]C\n", "package p\n\ntype C [2]A\nvar c C\n"},
	{"package p\n\ntype A = C\n", "package p\n\ntype B = A\n", "package p\n\ntype C = B\n"},
	{"package p\n\ntype T int\n", "package p\n\ntype T string\nvar a T = 1\n"},
	{"package p\n\nconst n = 2\n", "package p\n\ntype T [n]int\n", "package p\n\nvar a T\nvar b [2]int = a\n"},
	{"package main\n\ntype main int\ntype init = int\nvar a main\n"},
	{"//go:build go1.8\n\npackage p\n\ntype A = int\n", "package p\n\ntype B = A\n"},
	{"//go:build go1.16\n\npackage p\n\nvar s []int\nvar a = [1]int(s)\nvar b = (*[1]int)(s)\n"},
	{"//go:build go1.17\n\npackage p\n\nvar s []int\nvar a = [1]int(s)\nvar b = (*[1]int)(s)\n"},
	{"//go:build go1.20\n\npackage p\n\nvar s []int\nvar a = [1]int(s)\nvar b = (*[1]int)(s)\n"},
	{"package p\n\n//line x.go:10\ntype A = B\n//line y.go:20\ntype B = A\n"},
	{"package p\n\ntype T [2]T\nvar a = \"\xff\" + T(1)\n"},
	{"package p\n\ntype A (B)\n", "package p\n\ntype B (A)\nvar b B\nvar c = b == b\n"},
}
