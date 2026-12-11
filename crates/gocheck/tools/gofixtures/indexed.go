package main

// indexes are declarations of one file of package p that write index
// and slice expressions.
var indexes = []string{
	// Strings: a byte that is no constant, and the length of a
	// constant string as the bound of a constant index.
	`const c = "abc"
var s string
var a = c[0]
var b = c[2]
var d = c[3]
var e = "abc"[1]
var f = s[5]
var g byte = s[0]
var h int = s[0]
var i = ""[0]
const j = c[1]
var k = "世"[2]
var l = "世"[3]`,
	`type S string
const c S = "ab"
var a = c[1]
var b = c[2]
var s S
var d = s[1]
var e = (c)[0]
var f = ("a" + "b")[1]
var g = ("a" + "b")[2]`,
	// What an index can be.
	`var s []int
var a = s[1.0]
var b = s[1.5]
var c = s['a']
var d = s[1 << 70]
var e = s[-1]
var f = s[int8(1)]
var g = s[uint64(1)]
var h = s[nil]
var i = s["x"]
var j = s[true]
var v float64
var k = s[v]
var w uint8
var l = s[w]
var m = s[1i]
var n = s[2 + 0i]
var o = s[9223372036854775807]
var p = s[9223372036854775808]`,
	// Arrays: variables give variables, other values give values.
	`var a [3]int
var b = a[0]
var c = a[2]
var d = a[3]
var e = [3]int{}[1]
var f = [3]int{}[3]
var g = &a[1]
var h = &[3]int{}[1]
var i = [...]string{"a", "b"}[2]
var j = [0]int{}[0]
var k int8 = a[0]
var p *[3]int
var l = p[2]
var m = p[3]
var n = &p[0]
var o = (*p)[1]`,
	`type A [4]string
var a A
var b = a[3]
var c = a[4]
var d = A{}[0]
type P *A
var p P
var e = p[1]
var q *P
var f = q[0]
var g **[2]int
var h = g[0]`,
	// Slices.
	`var s []string
var a = s[0]
var b = s[100]
var c = &s[1]
var d = []int{1, 2}[5]
var e = &[]int{}[0]
var f = s[0][0]
var g = [][]int{}[0][1]
var h = []*[2]int{}[0][1]
var i = []*[2]int{}[0][2]
var t = s[0:1][0]`,
	// Maps: the key is assigned to the type of the keys, and the
	// element is no variable.
	`var m map[string]int
var a = m["a"]
var b = m[1]
var c = m[nil]
var d = &m["a"]
var e = m[x]
var f int8 = m["a"]
var n map[*int]string
var g = n[nil]
var h = map[any]int{}[1]
var i = map[any]int{}[[]int{}]
var j = map[[2]int]bool{}[[2]int{}]
var k = map[float64]int{}[1]
var l = map[float64]int{}["a"]
var o = map[string][2]int{}["a"][1]
var p = map[string][2]int{}["a"][2]`,
	// A value of a map and the second value that says whether it is
	// there.
	`var m map[string]int
var a, ok = m["a"]
var b, c = m[1]
var d, e, f = m["a"]
var g, h int = m["a"]
var i, j bool = m["a"]
var _, k = m["b"]
var l, _ = (m["c"])
var n, o = ((m))["d"]
const p, q = m["a"]
var r, s = []int{}[0]
var t, u = "a"[0]
var v, w = m`,
	`var m map[int]string
var a, b = m[1], m[2]
var c, d string = m[1]
var e, f any = m[1]
var g, h = m[1.5]
var i, j = m[nil]`,
	// More than one index.
	`var s []int
var a = s[1, 2]
var b = s[1, 2, 3]
var m map[int]int
var c = m[1, 2]
var d = m[1, "a"]
var e = s["a", 1]
var f = 1[2, 3]
var g = x[1, 2]
var h = "abc"[1, 5]`,
	// What has no elements to index.
	`var i int
var a = i[0]
var b = 1[0]
var c = nil[0]
var d = len[0]
var e = struct{}{}[0]
var f any
var g = f[0]
var h func()
var j = h[0]
var k chan int
var l = k[0]
var p *[]int
var m = p[0]
var n *string
var o = n[0]
var q = x[0]
var r = i[x]
var t = x[y]`,
	// A type with indices: no generic type is built, so each is the
	// invalid type.
	`type T int
var a T[int]
var b = T[int](1)
var c = []T[int]{}
var d T[int, string]
var e int[0]
var f = int[0]
var g = []int[0]
var h U[int]
var v int
var i v[int]
var j = T[x]
var k T[x, y]
type W T[int]
var l = map[string]int[0]
var m struct{ f T[int] }
var n = T[int]{}
var o *T[1]`,
	`type T T[int]
type U [2]U[0]
type V = V[int]
type A = B[int]
type B struct{}
type C (D)[int]
type D int
var a [2]int[0]`,
	// Slices of strings.
	`const c = "abc"
var s string
var a = c[1:2]
var b = c[:]
var d = c[1:]
var e = c[:3]
var f = c[:4]
var g = c[2:1]
var h = c[1:2:3]
var i = s[1:2:3]
var j = s[5:]
var k = s[3:2]
var l = "abc"[1:]
var m = ("a")[:]
const n = c[1:]
var o = c[0:0]
var p = ""[:]
var q = ""[1:]`,
	`type S string
var s S
var a = s[1:]
const c S = "ab"
var b = c[1:]
var d = c[3:]
var e = S("abc")[1:2]
var f = s[:1:2]`,
	// Arrays must be variables to be sliced, and pointers to arrays
	// need not be.
	`var a [3]int
var b = a[1:]
var c = a[:3]
var d = a[:4]
var e = a[:5]
var f = a[1:2:3]
var g = a[1:2:4]
var h = a[2:1]
var i = a[3:]
var j = [3]int{}[1:]
var k = [3]int{}[:5]
var p *[3]int
var l = p[1:]
var m = p[:5]
var n = (*p)[1:]
var o = map[int][2]int{}[0][1:]
var q = a[:][1]`,
	`type A [4]int
var a A
var b = a[2:]
type P *A
var p P
var c = p[1:]
var d = A{}[1:]
var s struct{ f [2]int }
var e = s.f[1:]
var f = struct{ f [2]int }{}.f[1:]`,
	// Slices of slices.
	`var s []int
var a = s[1:]
var b = s[:100]
var c = s[1:2:3]
var d = s[2:1]
var e = s[1:2:1]
var f = s[3:2:1]
var g = s[:0:0]
var h = s[-1:]
var i = s[1.5:]
var j = s[:"a"]
var v int
var k = s[v:1]
var l = s[2:v:1]
var m = s[3:v]
var n = []int{1, 2}[1:]
var o = s[:][:][1:]`,
	// What cannot be sliced.
	`var i int
var a = i[1:]
var m map[int]int
var b = m[1:]
var p *[]int
var c = p[1:]
var d = nil[1:]
var e = len[1:]
var f any
var g = f[:]
var h = x[1:]
var j = x[y:z]
var k = 1[2:3]
var l = int[1:]
var q *string
var r = q[1:]
var s = struct{}{}[:]`,
	// An index or slice of what is still being declared. The length
	// is in parentheses, or the parser reads a type parameter.
	`type T [(p[0])]int
var p *T`,
	`type T [(m[""][0])]int
var m map[string]T`,
	`type T [len]int
var s = []T{}[0]`,
	`type T [(s[1:2][0])]int
var s *T`,
	`type T [(a[0][0])]int
var a []T`,
	`type T [unsafe]int
var a = T{}[0]`,
	`type T struct{ f [s[0]]int }
var s []T`,
	`type T [(s[0])]int
var s []T`,
	// Constants and iota in indices.
	`var s [4]int
const (
	a = iota
	b
	c
)
var d = s[a]
var e = s[c]
var f = s[c+1]
var g = s[c-a:b]
const (
	h = "abcd"[iota]
	i
)
var j = [...]int{1, 2, 3}[b:c]`,
	// Indices whose expressions refer to variables: the order of the
	// values.
	`var a = s[b]
var b = 1
var s = []int{c}
var c = 2
var d = m[e]
var e = "a"
var m = map[string]int{}
var f, ok = m[g]
var g = "b"`,
	`var a = b[0]
var b = []int{a}`,
	`var a = m[a]
var m map[int]int`,
	// Parentheses.
	`var s []int
var a = (s)[0]
var b = (s[0])
var c = ((s))[1:][0]
var m map[int]int
var d, ok = (((m))[1])
var e = (m)[1]`,
	// Three indices whose last two the parser fills with bad
	// expressions.
	`var s []int
var a = s[1::3]
var b = s[1:2:]
var c = s[::]`,
	// Index and slice expressions as types and lengths.
	`var a = [s[0]]int{}
var s []int
const c = "abc"
var b = [c[0]]int{}
var d = [len(c)]int{}
var e [c[1:][0]]int`,
	`type S struct{ f []int; g map[string]S; h [2]string }
var s S
var a = s.f[0]
var b = s.g["a"].h[1]
var c = s.g["a"].h[1:]
var d = s.h[1:]
var e = S{}.h[1:]
var f = S{}.h[1]
var g = s.g["a"].f[0]
var h = &s.h[0]
var i = &s.g["a"].h[0]
var j = s.x[0]`,
	`type I interface{ m() }
var i I
var a = i[0]
var b = i[1:]
var c = I.m[0]
var d = i.m[0]
var e = i.m[1:]`,
	// What the deliberate breaks passed: what a pointer points to
	// and the elements of a map must be complete, a missing first
	// index is 0 and a missing last one the length, and a constant 0
	// is below a constant index before it.
	// From Go's own tests: what is indexed has a type that is still
	// being declared. 300,000 random packages caught a break of it.
	`type Z19 [][[]Z19{}[0][0]]int`,
	`type T [((*T)(nil)[0])]int`,
	`type T [(map[int]T(nil)[0])]int`,
	`type T [((*T)(nil)[1:][0])]int`,
	`type T [(struct{ g *T }{}.g[1:][0])]int`,
	`var a [3]int
var b = a[:2]
const c = "abc"
var d = c[:1]
var s []int
var e = s[1:0]
var f = a[2:0]
var g = c[3:0:1]
var h = a[:0]`,
	// What is no type where a type with type arguments is read: a
	// literal is checked as a value and stays an untyped constant in
	// the record. 1.3 million random packages found this.
	`var a = (1)[2]{}
var b = ('a')[1.0]{"a"}
var c struct{ f (1)[x] }
var d = (1 + 2)[0]{}
var e (1 << 70)[int]
var f ("a")[1:]`,
	// The index of a comparison and the comparison of indices.
	`var s []int
var a = s[0] == s[1]
var b = s[0] == nil
var m map[string]*int
var c = m["a"] == nil
var d = s[1:] == nil
var e = s[1:] == s
var f = "a"[0] == 'a'
var g = "a"[0] == 256
var h = "ab"[1:] + "c"
var i = "ab"[1:] == "b"`,
}

// indexedPackages are packages of several files that write index and
// slice expressions, and what the Go version of a file decides of
// them. The first is no index: a random package that an index made
// part of the slice showed that the checker went down the aliases
// that hold each other again from every level on its way up, where
// Go's stack overflows, and never ended.
var indexedPackages = [][]string{
	{"package main\n\ntype T struct{ y map[float64]bool; x map[V]A; T; x []uint64 }\ntype B struct{ f map[int]T; y [3]U; X any; X []any }\n" +
		"type V = [2]A\ntype U = struct{ B; V; x A; x complex128 }\ntype A = struct{ y struct{ f B; X float64 }; x map[string]error; U }\ntype int U\n"},
	{"package p\n\ntype T int\nvar a T[int]\n", "//go:build go1.17\n\npackage p\n\nvar b T[int]\n", "//go:build go1.18\n\npackage p\n\nvar c = T[int, string](1)\n"},
	{"package p\n\nvar a = s[1]\n", "package p\n\nvar s = []int{b}\nvar b = m[\"a\"]\n", "package p\n\nvar m map[string]int\n"},
	{"package p\n\nvar s []int\n//line x.go:7\nvar a = s[2:1]\n", "package p\n\nvar b, ok = map[int]int{}[1]\n"},
	{"package p\n\nvar a = []func(){}[0]()\n"},
	{"package p\n\nvar a = []int{}[len(\"a\")]\n"},
	{"package p\n\nvar a = [][]int{}[0][:len(\"a\")]\n"},
	{"package p\n\nvar a = []string{}[0].(string)\n"},
	{"package p\n\ntype T[P any] []P\nvar a T[int]\n"},
	// Go asks what is under the type of an indexed value before
	// anything else, and panics where B has no underlying type yet.
	{"package p\n\ntype T struct{ x [[0]B{}[0][0]]int }\ntype B T\n"},
}
