package main

// calls are declarations of one file of package p that call built-in
// functions.
var calls = []string{
	// len and cap: constants of strings and arrays, values otherwise.
	`const a = len("abc")
const b = len([3]int{})
const c = cap([2]string{})
var s []int
var m map[string]int
var ch chan int
var p *[4]int
var d = len(s)
var e = cap(s)
var f = len(m)
var g = len(ch)
var h = cap(ch)
const i = len(p)
const j = cap(p)
var k = len("x" + "y")
var str string
var l = len(str)
const n = len(str)
var o = len((s))
var q = (len)(s)`,
	// What len and cap refuse.
	`var m map[string]int
var a = cap(m)
var b = len(1)
var c = cap("abc")
var d = len(nil)
var e = len(true)
var i interface{ m() }
var f = len(i)
var g = len(1.5)
type T struct{}
var h = len(T{})
var p **[2]int
var j = len(p)
var k = len(undefined)`,
	// A call or a receive inside makes len of an array no constant.
	`var ch chan [3]int
const a = len(<-ch)
var b = len(<-ch)
var arr [5]int
var p *[5]int
const c = len(*p)
const d = len([2]int{len(arr), 0})
var e [len([1]int{len(<-ch)})]int
var f = len([2]int{len(<-ch)})
var g = cap(new([4]int))
const h = cap(new([4]int))
var i = len([3]int{<-make(chan int)})
const j = len([3]int{cap(arr)})
var k [len([3]chan int{make(chan int)})]int
const l = len([1]int{y})
var y = recover().(int)
const m = len([1]int{z})
var z = <-ch`,
	// The number of arguments and the dots.
	`var s []int
var a = len()
var b = len(s, s)
var c = cap(s...)
var d = len(s, s...)
var e = recover(1)
var f = complex(1)
var g = complex(1, 2, 3)
var h = copy(s)
var i = delete(nil)
var j = real()
var k = min()
var l = max()
var m = new()
var n = make()
var o = new(int, 2)
var p = panic()
var q = clear(s, s)
var r = close()`,
	// What has no value used as a value.
	`var s []int
var m map[int]int
var ch chan int
var a = clear(s)
var b = close(ch)
var c = delete(m, 1)
var d = panic(1)
var e = print()
var f = println(1, 2)
var g int = panic("x")
var h, i = print(), 1
var j = (print())
const k = clear(m)
var l = [2]int{print()}
var n = len(print())`,
	// A built-in function that is not called.
	`var a = len
var b = (len)
var c = len.x
const d = cap
var e func() = recover
var f = [2]any{print, 1}
var g = new == nil
type T [len]int
var h len`,
	// complex, real and imag.
	`const a = complex(1, 2)
const b = complex(1.5, -2)
const c = complex(1i, 2)
const d = complex(1, 2i)
var f32 float32
var f64 float64
var e = complex(f32, 1)
var f = complex(1, f64)
var g = complex(f32, f64)
var h = complex(f32, f32)
var i = complex("a", 1)
var j = complex(1, "a")
var n int
var k = complex(n, n)
const l = real(1 + 2i)
const m = imag(3)
const o = real(1.5)
var p = real(complex(f32, f32))
var q = imag(complex(f64, 0))
var r = real(f64)
var s = imag("a")
const t = real('a')
var c64 complex64
var u = real(c64)
var v = imag(c64) + 1
var w = complex(1<<70, 2)
const x = imag(1 << 70)
var y = real(1)
var z = complex(f64, 1i)`,
	// min and max.
	`const a = min(1, 2)
const b = max(1, 2.5)
const c = min("b", "a")
const d = max(1)
const e = min(1, 2, -3)
var n int
var f = min(n, 2)
var g = max(1, n)
var h = min(n, 1.5)
var x float64
var i = max(n, x)
var j = min(true, false)
var k = max(1, "a")
var l = min([]int{})
var m = max(nil)
var o = min(n)
var p = max(1<<70, n)
const q = min(1<<70, 1)
var r = min(1i, 2)
var s = max('a', 1.5)
type T int
var t T
var u = min(t, 1, 2)
var v = max(t, n)
var w = min(x, 1, n)
var y = min(1, 2.5, 'a')
var z = max(x)`,
	// make.
	`var a = make([]int, 2)
var b = make([]int, 2, 3)
var c = make([]int, 3, 2)
var d = make(map[string]int)
var e = make(map[string]int, 10)
var f = make(chan int)
var g = make(chan<- int, 1)
var h = make([]int)
var i = make(map[int]int, 1, 2)
var j = make(chan int, 1, 2)
var k = make(int)
var l = make([2]int, 1)
type S []string
var m = make(S, 1)
var n = make(1, 2)
var o = make(undefined, 2)
var p = make([]int, -1)
var q = make([]int, 1.5)
var r = make([]int, "a")
var s = make([]int, 1<<70)
var x int
var t = make([]int, x, 2)
var u = make([]int, 2, x)
var v = make([]int, 2.0, 1)
var w = make(map[[]int]int)
var y = make([]int, nil)
var z = make(*[]int, 1)`,
	// new.
	`var a = new(int)
var b = new(string)
var c = new([]int)
var d = new(1)
var e = new(1.5)
var f = new("a")
var g = new(nil)
var h = new(a)
var i = new(*a)
var j = new(undefined)
var k = new(len)
var l = new(print())
var m = new(1 << 70)
var n = new([]int{1})
var o = *new(int) + 1
var p = new(new(int))
type T struct{ x int }
var q = new(T).x
var r = new(T{})
var s = new([...]int)
var t = new(T{}.x)
var u = new(true)
var v = new('a')
var w = new(int8(1))`,
	// copy.
	`var dst []int
var src []int
var a = copy(dst, src)
var bs []byte
var b = copy(bs, "abc")
var str string
var c = copy(bs, str)
var d = copy(bs, bs)
var e = copy(dst, "abc")
var f = copy(nil, src)
var g = copy(dst, nil)
var h = copy(1, src)
var i = copy(dst, 1)
var fs []float64
var j = copy(dst, fs)
type B []byte
var bb B
var k = copy(bb, "x")
var l = copy(bb, bs)
type S string
var s S
var m = copy(bs, s)
var n = copy("abc", bs)
var arr [2]int
var o = copy(arr, src)
var p = copy(dst[1:], src)
var q = copy(fs, "x")
var r = copy([]rune{}, "x")
var t = copy(bs, nil)`,
	// delete, clear and close.
	`var m map[string]int
var s []int
var ch chan int
var r <-chan int
var w chan<- int
var a = delete(m, "a")
var b = delete(m, 1)
var c = delete(s, 0)
var d = delete(nil, 1)
var e = delete(m, nil)
var f = clear(m)
var g = clear(s)
var h = clear(ch)
var i = clear(1)
var j = clear(nil)
var k = close(ch)
var l = close(r)
var n = close(w)
var o = close(m)
var p = close(nil)
var arr [2]int
var q = clear(arr)
var t = clear(&arr)
type M map[int]int
var mm M
var u = delete(mm, 1.5)
var v = delete(mm, 1)`,
	// panic, print, println and recover.
	`var a = panic(1)
var b = panic(nil)
var c = panic("a" + "b")
var d = print(1, "a", 1.5, nil)
var e = println(nil)
var f = print(1 << 70)
var g = recover()
var h int = recover()
var i = recover().(int)
var j = println()
var k = recover() == nil
var l = print(1i, 'a', true)
var m = panic(1 << 70)
var n = panic(len)`,
	// Calls inside other expressions and types.
	`var s = []int{1, 2, 3}
var a [len("ab")]int
var b [cap([3]int{})]string
var c [len(s)]int
var d [min(1, 2)]int
var e [max(2, 3)]int
var f [real(2)]int
var g [complex(1, 0)]int
var h [len(new([2]int))]int
type T [len([4]int{})]int
type V [len(make([]V, 1))]int
type W [unsafe.Sizeof(1)]int
var i = s[len(s)-1]
var j = s[:cap(s)]
var k = len(s) + cap(s)
var l = map[int]int{len("a"): 1, len("b"): 2}
var m = [...]int{len("abc"): 1}
var n = len(s) == len("x")`,
	// Calls whose operands are untyped and get their types from
	// the call.
	`var a = min(1, 2.0)
var b int8 = min(1, 2)
var c float32 = max(1, 2.5)
var d = complex(1, 2) + 1
var e complex64 = complex(1, 2)
var f float32 = real(1i)
var g = 1 << len("abc")
var h = 1.5 << len("abc")
var x int
var i = 1 << min(x, 2)
var j = max(1, 2) << x
var k int64 = 1 << min(x, 2)
var l = min(1 << x, 2)`,
	// The built-in functions as names that are declared again.
	`var len = 1
var a = len("abc")
const min = 2
var b = min(1, 2)
type new int
var c = new(1)
var d = cap([]int{})`,
	// What the deliberate breaks asked for.
	`var s []int
var a = []any{recover(), [len([3]int{})]int{}}
const b = len([1]int{len(make(chan int), 1)})
const c = len([0]int{})
var arr0 [0]int
const d = cap(arr0)
var e = make([]int, 2, 2)
var bs []byte
var arr [2]byte
var f = copy(bs, 1)
var g = copy(bs, arr)
var sh uint
var h = complex(1<<sh, 2)
var i = complex(1<<sh, 1<<sh)
const j = complex(0i, 1)
const k = complex(1i*1i, 2.5)
var l = real(1 << sh)
var m = imag(1.0 << sh)
var n = min(1.0 << sh)
var o = max(1 << sh)
var q = clear(s).f
var r = print()[0]
var t = clear(s)()
var u = new(undefined)
var v = new(nil)
var w = delete(map[int]int{}, nil)
var y = panic(nil)
var z = len(print())
const ri = imag(nil)
var rr = real(nil)`,
	`var x T
type T [len(x)]int`,
	"type U [len(make(U, 1))]int",
	"type V [cap(*new(V))]int",
	// append is declined.
	`var s []int
var a = append(s, 1)`,
	`var a = len("abc")
var b = append`,
}

// calledPackages are packages of several files that call built-in
// functions.
var calledPackages = [][]string{
	// The functions of go1.21 and of go1.26 in older files.
	{"//go:build go1.20\n\npackage p\n\nvar s []int\nvar a = min(1, 2)\nvar b = max(1.5)\nvar c = clear(s)\nvar d = new(1)\nvar e = new(int)\n"},
	{"//go:build go1.25\n\npackage p\n\nvar a = new(1)\nvar b = new(\"x\")\nvar c = new(int)\nvar d = new(nil)\nvar e = new(1 << 70)\nvar f = min(1, 2)\n"},
	{"package p\n\nvar a = len(x)\n", "//go:build go1.20\n\npackage p\n\nvar x = [min(1, 2)]int{}\n"},
	{"package p\n\nconst c = len(T{})\n", "package p\n\ntype T [len(new(T))]int\n"},
	{"package p\n\nvar a = len(b)\n//line z.go:7\nvar b = make([]int, 2, 1)\n"},
	{"package p\n\nconst (\n\ta = len([2]int{}) + iota\n\tb\n\tc\n)\n"},
	{"package p\n\nconst (\n\ta = min(1, iota)\n\tb\n\tc = complex(iota, 1)\n\td\n)\n"},
	{"package p\n\nvar (\n\ta = new(1)\n\tb = new(c)\n\tc = *b\n)\n"},
	{"package p\n\ntype T struct{ f [len(T{}.g)]int; g [2]int }\n"},
}
