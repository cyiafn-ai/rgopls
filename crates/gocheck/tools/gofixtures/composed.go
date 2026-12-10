package main

// composites are declarations of one file of package p that write
// composite literals.
var composites = []string{
	// Struct literals.
	`type S struct {
	f int
	g string
}
var a = S{}
var b = S{1, "a"}
var c = S{f: 1, g: "a"}
var d = S{g: "a"}
var e = &S{f: 2}
var f S = S{1, "b"}
var g = S{f: 1,}
var h *S = &S{}
var i = (S{})
var j = &(S{})`,
	`type S struct {
	f int
	g string
}
var a = S{1}
var b = S{1, "a", 2}
var c = S{1, "a", 2, 3}
var d = S{"a", 1}
var e = S{1.5, 2}
var f = S{nil, nil}
var g = S{f: "a"}
var h = S{f: 1.5, g: 1}
var i = S{f: 1 << 70}
var j = S{x, y}
var k = S{f: x, g: y}`,
	`type S struct {
	f int
	g string
}
var a = S{f: 1, "a"}
var b = S{1, g: "a"}
var c = S{f: 1, "a", g: "b", 2}
var d = S{1, g: "a", f: 2, 3}
var e = S{f: 1, x}
var f = S{x, g: y}`,
	`type S struct {
	f int
	g string
}
var a = S{1: 2}
var b = S{(f): 1}
var c = S{"f": 1}
var d = S{a.f: 1}
var e = S{*f: 1}
var f = S{S{}: 1}
var g = S{f + 1: x}
var h = S{1: x, f: y}`,
	`type S struct {
	f int
	Gh string
}
var a = S{x: 1}
var b = S{F: 1}
var c = S{gh: "a"}
var d = S{GH: "a"}
var e = S{_: 1}
var f = S{a: 1}
var g = S{S: S{}}
var h = S{int: 1}
var i = S{x: y}
var j = S{F: y, gh: z}`,
	`type S struct {
	f int
	f string
	g int
}
var a = S{f: 1}
var b = S{f: "a"}
var c = S{1, "a", 2}
var d = S{1, 2}
var e = S{g: 1, f: 2}`,
	`type S struct {
	f int
	_ string
	_ int
}
var a = S{1, "a", 2}
var b = S{f: 1}
var c = S{_: "a"}
var d = S{f: 1, _: 2}
var e = S{1, "a"}`,
	`type S struct {
	f int
	g string
}
var a = S{f: 1, f: 2}
var b = S{f: 1, g: "a", f: 2, g: "b"}
var c = S{g: "a", g: 1}
var d = S{f: 1, f: x}
var e = S{f: x, f: 1}
var f = S{f: 1, f: 2, f: 3}`,
	`type E struct{ x, y int }
type S struct {
	E
	z int
}
var a = S{x: 1}
var b = S{x: 1, y: 2, z: 3}
var c = S{E: E{1, 2}, z: 3}
var d = S{E{1, 2}, 3}
var e = S{E: E{}, x: 1}
var f = S{x: 1, E: E{}}
var g = S{y: 1, x: 2, E: E{}}
var h = S{x: 1, x: 2}
var i = S{x: "a"}
var j = S{E: 1}`,
	`type C struct{ x, y int }
type B struct {
	C
	w int
}
type A struct {
	v int
	B
}
var a = A{x: 1, y: 2, w: 3, v: 4}
var b = A{y: 1, x: 2, C: C{}}
var c = A{C: C{}, y: 1}
var d = A{y: 1, w: 2, x: 3, B: B{}}
var e = A{w: 1, y: 2, B: B{}}
var f = A{B: B{}, C: C{}}
var g = A{C: C{}, B: B{}}
var h = A{x: 1, C: C{}, B: B{}}
var i = A{y: 1, x: 2, C: C{}, w: 3, B: B{}}
var j = A{v: 1, v: 2, x: 3, x: 4}`,
	`type C struct{ x, y int }
type D struct{ x, z int }
type S struct {
	C
	D
}
var a = S{x: 1}
var b = S{y: 1, z: 2}
var c = S{X: 1}
var d = S{C: C{}, D: D{}}
var e = S{y: 1, C: C{}}
var f = S{z: 1, C: C{}}
var g = S{z: 1, y: 2, D: D{}, C: C{}}`,
	`type E struct{ x int }
type S struct{ *E }
type T struct {
	S
	y int
}
var a = S{x: 1}
var b = S{E: &E{1}}
var c = S{E: &E{x: 1}}
var d = T{x: 1}
var e = T{E: nil}
var f = T{S: S{}, y: 1}
var g = S{&E{}}
var h = S{E: E{}}`,
	`type I interface{ m() }
type S struct {
	I
	error
	x int
}
var a = S{m: nil}
var b = S{I: nil}
var c = S{Error: nil}
var d = S{error: nil}
var e = S{M: nil}
var f = S{ERROR: nil}
var g = S{eRROR: nil}
var h = S{errOR: nil}
var i = S{Xrror: nil}
var j = S{X: 1}`,
	`type E = struct{ x int }
type F = E
type S struct {
	E
	F
}
type T struct{ F }
var a = S{E: E{1}, F: F{2}}
var b = S{x: 1}
var c = T{x: 1}
var d = T{F: E{1}}
var e = T{E: E{1}}`,
	`type S struct{ f int }
type A = S
type B A
type P *S
type Q = *S
var a = A{f: 1}
var b = B{f: 1}
var c = P{f: 1}
var d = Q{f: 1}
var e = struct{ f int }{f: 1}
var f = struct{ f int }{1}
var g = struct{}{}
var h = struct{}{1}
var i = struct{ S }{f: 1}
var j = struct{ S; f string }{f: "a"}`,
	`type S struct{ f int }
var f = 1
var g = "a"
var a = S{f: f}
var b = S{f: g}
var c = S{g: f}
var d = S{a: f}
var e = S{f: a.f}
var h = S{f: h.f}`,
	`type S struct{ f int; g S2 }
type S2 struct{ h []int; i map[string]int }
var a = S{g: S2{}}
var b = S{g: {}}
var c = S{1, {}}
var d = S{g: S2{h: {1}}}
var e = S{g: S2{i: {"a": 1}}}
var f = S{g: S2{h: []int{1}, i: map[string]int{"a": 1}}}
var g = S{{}, {}}`,
	`type S struct{ f int }
var a = S{f: int}
var b = S{f: len}
var c = S{int}
var d = S{len}
var e = S{f: S}
var f = S{f: nil}
var g = S{f: _}
var h = S{_}
var i = S{f: iota}
const j = S{}
const k int = S{}.f`,
	`type S struct{ f int }
var a = S{}.f
var b = S{1}.f + 1
var c = (&S{}).f
var d = &S{}.f
var e = &(S{}.f)
var f = S{}.g
var g = S{} == S{}
var h = S{1} != S{f: 2}
var i = S{} == nil
var j = -S{}
var k = S{} + S{}
var l = *&S{}
var m = *S{}
var n = <-S{}`,
	`type S struct{ f int }
type T struct{ f int }
var a = T(S{1})
var b = S(T{f: 1})
var c = S(S{})
var d = int(S{})
var e = S{}()
var f = S{}(1)
var g = S{f: 1}.f()
var h any = S{}
var i interface{ m() } = S{}
var j S = T{}
var k = any(S{}) == S{}`,
	`type S struct{ a [S{}.a]int }
type T struct{ a int; b [T{}.a]int }
type U [U{}]int
type V struct{ f [len]int }`,
	`type S struct{ f int; next *S }
var a = S{1, &S{2, &S{3, nil}}}
var b = S{next: &S{next: &S{}}}
var c = &S{next: a.next}
var d = S{next: S{}}
var e = S{next: &a}
var f = S{next: {}}`,
	// Array and slice literals.
	`var a = []int{}
var b = []int{1, 2, 3}
var c = [3]int{1, 2, 3}
var d = [...]int{1, 2, 3}
var e = [...]string{}
var f = [2]int{}
var g = [2]int{1}
var h = []string{"a", "b",}
var i [3]int = [...]int{1, 2, 3}
var j [2]int = [...]int{1, 2, 3}
var k = &[]int{1}
var l = &[...]int{1, 2}`,
	`var a = [2]int{1, 2, 3}
var b = [0]int{1}
var c = [1]int{1, 2, 3, 4}
var d = [...]int{5: 1, 2, 3}
var e = []int{5: 1, 2, 3}
var f = [3]int{2: 1, 2}
var g = [3]int{3: 1}
var h = [3]int{1, 2, 5: 3}
var i = [3]int{-1: 1}
var j = [2]int{2: x, 3: y}`,
	`var a = []int{0: 1, 0: 2}
var b = []int{1, 0: 2}
var c = []int{1, 2, 1: 3}
var d = []int{1: 1, 2, 2: 3, 4, 3: 5}
var e = [...]int{2: 1, 1: 2, 3, 0: 4}
var f = []int{5: 1, 4: 2, 3, 6: 4, 5}
var g = []int{0: 1, 1: 2, 0: 3, 1: 4}
var h = [4]int{3: 1, 2, 3: 3}`,
	`const c = 2
const d int8 = 3
const e uint64 = 1 << 63
const f = 1.0
const g = 1.5
type I int
const h I = 1
var x = 1
var a1 = []int{c: 1, d: 2}
var a2 = []int{e: 1}
var a3 = []int{f: 1, g: 2}
var a4 = []int{h: 1, h + 1: 2}
var a5 = []int{x: 1}
var a6 = []int{x + 1: 1, x: 2, x: 3}
var a7 = []int{'a': 1, "a": 2, true: 3, nil: 4}
var a8 = []int{1 << 70: 1}
var a9 = []int{-c: 1, c - 3: 2}`,
	`var a = []int{1.0: 1, 2.5: 2}
var b = []int{1e3: 1}
var c = []int{0x10: 1, 0b11: 2, 0o7: 3, 1_0: 4}
var d = []int{1i: 1, 2 + 0i: 2}
var e = []int{int8(1): 1, uint(2): 2, float64(3): 4}
var f = []int{undefined: 1}
var g = []int{int: 1}
var h = []int{len: 1}
var i = [2]int{2: 1, 3: 2, 1: 3}
var j = []int{(1): 1, +2: 2, 1 + 2: 3}`,
	`const bad int = "a"
const worse = 1 / 0
var a = []int{bad: 1}
var b = []int{bad: 1, bad: 2, 3}
var c = []int{worse: 1}
var d = [2]int{bad: 1, 2, 3}
var e = map[int]int{bad: 1, bad: 2}
var f = map[int]int{worse: 1, worse: 2}`,
	`var a = [...]int{9223372036854775807: 1}
var b = [...]int{9223372036854775806: 1, 2}
var c = []int{9223372036854775807: 1, 2, 3}
var d = [...]int{9223372036854775807: 1, 2, 3}
var e = []int{9223372036854775807: 1, 9223372036854775807: 2}
var f = [...]int{9223372036854775808: 1}
var g = [5]int{9223372036854775807: 1, 2}`,
	`var a = []int{"a"}
var b = []string{1}
var c = []uint8{255, 256, -1}
var d = []float32{1e100, 1.5}
var e = []any{1, "a", nil, 1.5, 'a', true}
var f = []int{nil}
var g = []int{int, len}
var h = []int{1.5, 2.0}
var i = []rune{'a', "b"}
var j = []bool{1 < 2, 1}
var k = []*int{nil, 0}
var l = []int{x, y}`,
	`type S struct{ f int }
var a = []S{{1}, {f: 2}, {}}
var b = []*S{{1}, {f: 2}, {}, nil, &S{}}
var c = [2]S{{1}}
var d = [...]S{{1}, {2}}
var e = [][]int{{1, 2}, {}, nil}
var f = [][2]int{{1, 2}, {3}}
var g = [...][2]int{{1}, {2}, {3}}
var h = []map[string]int{{"a": 1}, {}}
var i = [][]S{{{1}, {2}}, {{f: 3}}}
var j = [][][]int{{{1}}, {{2, 3}, {4}}}`,
	`type S struct{ f int }
type P *S
type Q = *S
type PP **S
var a = []**S{{}}
var b = []P{{1}, {}}
var c = []Q{{1}, {f: 2}}
var d = []PP{{}}
var e = []any{{}}
var f = []int{{1}}
var g = []func(){{}}
var h = []chan int{{}}
var i = []*int{{}}
var j = []*[]int{{1, 2}, {}}
var k = []*map[int]int{{1: 2}}
var l = []*[2]int{{1}, {1, 2, 3}}`,
	`type T []T
type M map[string]M
type A [1]*A
type P *P
var a = T{{}, {{}}, {{{}, {}}}}
var b = M{"a": {"b": {}}, "c": nil}
var c = A{{{}}}
var d = []P{{}}
var e = T{1}
var f = M{"a": 1}`,
	`var a = [...][...]int{{1}}
var b [...]int = [...]int{1}
var c = [...]undefined{1, 2}
var d = [...][]int{{1}, {2, 3}}
var e = []([...]int){{1}}
var f = [...]int
var g = [...]int{1}.x
type A [...]int
var h = ([...]int){1, 2}`,
	`var a = [-1]int{1, 2}
var b = [n]int{1, 2}
var c = [1.5]int{1}
var d = ["a"]int{x}
var e = [1 << 70]int{1}
var x = 1
var f = [x]int{1, 2}
var g = [2]undefined{1, 2}
var h = []undefined{x, y}`,
	`var a = []int{1,
	2,
	3}
var b = []int{
	0: 1,
	0: 2,
}
var c = [2]int{
	1,
	2,
	3,
}
var d = []string{
	"a": "b",
}`,
	// Map literals.
	`var a = map[string]int{}
var b = map[string]int{"a": 1, "b": 2}
var c = map[int]string{1: "a", 2: "b",}
var d = map[string]int{"a": 1, "a": 2}
var e = map[int]int{1: 1, 2: 2, 1: 3, 2: 4}
var f = map[bool]int{true: 1, false: 2, true: 3, 1 < 2: 4}
var g = &map[string]int{"a": 1}
var h map[string]int = map[string]int{}
var i map[int]int = map[string]int{}`,
	`var a = map[string]int{1}
var b = map[string]int{"a"}
var c = map[string]int{"a": 1, 2, "b": 3}
var d = map[string]int{x}
var e = map[string]int{1: 1}
var f = map[string]int{"a": "b"}
var g = map[string]int{"a": undefined, undefined: 1}
var h = map[int]int{"a": undefined}
var i = map[int]int{undefined: alsoUndefined}
var j = map[int]int{nil: 1, 1: nil}
var k = map[int]int{int: 1, 1: int, len: 2, 3: len}`,
	`var a = map[float64]int{1: 1, 1.0: 2, 0.5: 3, 0.5: 4, 1e0: 5}
var b = map[float32]int{0.1: 1, 0.1: 2, 1e-50: 3, 0: 4}
var c = map[complex128]int{1: 1, 1 + 0i: 2, 1i: 3, 1i: 4, 1.0: 5, 0.5: 6, 0.5 + 0i: 7}
var d = map[int64]int{-1: 1, -1: 2, 1 << 62: 3, 1 << 62: 4}
var e = map[uint64]int{1 << 63: 1, 1 << 63: 2, 1<<64 - 1: 3, 18446744073709551615: 4}
var f = map[rune]int{'a': 1, 97: 2, 'b': 3}
var g = map[uint8]int{1: 1, 257: 2, 1: 3}
var h = map[complex64]int{1 + 2i: 1, 1 + 2i: 2, 2i + 1: 3}`,
	`const big float64 = 1e100
const same = big
const other float64 = 1e100
const neg float64 = -1e100
const small float64 = 1 << 62
const mid float64 = 1 << 63
const edge float64 = 1 << 64
var a = map[float64]int{big: 1, big: 2}
var b = map[float64]int{big: 1, same: 2}
var c = map[float64]int{big: 1, other: 2}
var d = map[float64]int{1e100: 1, 1e100: 2}
var e = map[float64]int{big: 1, +big: 2, (big): 3}
var f = map[float64]int{big: 1, float64(big): 2, big + 0: 3, big * 1: 4, -(-big): 5}
var g = map[float64]int{neg: 1, neg: 2, -big: 3, -big: 4}
var h = map[float64]int{small: 1, small: 2, mid: 3, mid: 4, edge: 5, edge: 6}
var i = map[float64]int{1 << 63: 1, 1 << 63: 2, 1 << 64: 3, 1 << 64: 4}`,
	`const z complex128 = 1e100
const w complex128 = 1e100 + 1i
const v = z
const big float64 = 1e100
const u = 1e100
const t = 1 << 100
var a = map[complex128]int{z: 1, z: 2}
var b = map[complex128]int{w: 1, w: 2}
var c = map[complex128]int{z: 1, v: 2, +z: 3}
var d = map[complex128]int{z: 1, complex128(z): 2, z + 0: 3}
var e = map[complex128]int{big: 1, big: 2}
var f = map[float64]int{u: 1, u: 2, t: 3, t: 4}
var g = map[any]int{u: 1, u: 2, z: 3, z: 4, big: 5, big: 6}
var h = map[float32]int{u: 1, t: 2, t: 3}`,
	`type I int
type F float64
const c I = 1
const d F = 1
var a = map[any]int{1: 1, 1: 2, 1.0: 3, 1.0: 4, "a": 5, "a": 6}
var b = map[any]int{1: 1, int8(1): 2, int8(1): 3, c: 4, I(1): 5, d: 6, F(1): 7}
var c1 = map[interface{}]int{true: 1, 1 < 2: 2, 'a': 3, 97: 4, int32(97): 5, 'a': 6}
var d1 = map[interface{ m() }]int{nil: 1, nil: 2}
var e = map[any]any{1: 1, nil: nil, 1: nil}
var f = map[error]int{nil: 1, 1: 2}
var g = map[any]int{1i: 1, 1i: 2, complex64(1i): 3, complex64(1i): 4, 0.5: 5, float32(0.5): 6, float32(0.5): 7}
var h = map[any]int{uint64(1 << 63): 1, uint64(1 << 63): 2, 1 << 62: 3, int64(1 << 62): 4}
var i = map[I]int{1: 1, c: 2, I(1): 3}
var j = map[F]int{1: 1, d: 2, 1.0: 3}`,
	`type S struct{ f int }
type A [2]int
var x = 1
var a = map[S]int{{1}: 1, {f: 1}: 2, S{1}: 3}
var b = map[*S]int{{1}: 1, {}: 2, nil: 3, &S{}: 4}
var c = map[A]S{{1, 2}: {3}, {}: {}}
var d = map[int]S{1: {1}, 2: {f: 2}, 3: {}}
var e = map[string]*S{"a": {}, "b": nil, "c": &S{}}
var f = map[string][]int{"a": {1, 2}, "b": {}}
var g = map[string]map[string]int{"a": {"b": 1}, "c": {}}
var h = map[int]int{x: 1, x: 2, x + 1: 3}
var i = map[S]int{{1}: 1, {1}: 2}
var j = map[[]int]int{{1}: 1, nil: 2}
var k = map[any]int{{}: 1}
var l = map[string]int{{}: 1, "a": {}}`,
	`type M map[string]int
type N = map[int]bool
type O M
var a = M{"a": 1}
var b = N{1: true, 1: false}
var c = O{"a": 1, "a": 2}
var d = map[undefined]int{1: 2}
var e = map[int]undefined{1: 2}
var f = map[undefined]alsoUndefined{x: y}
var g = map[string]int{"a": 1}.x
var h = map[string]int{} == nil
var i = map[string]int{} == map[string]int{}`,
	`var a = map[string]int{"a": 1, "` + "\\x61" + `": 2, ` + "`a`" + `: 3}
var b = map[string]int{"": 1, "": 2, "a" + "b": 3, "ab": 4}
var c = map[string]int{"` + long(80)[10:] + `": 1, "` + long(80)[10:] + `": 2}
var d = map[string]string{"a": "a", "b": "a"}
var e = map[int]int{1 + 1: 1, 2: 2, 4 / 2: 3, 1 << 1: 4}
var f = map[uint]int{1 << 63: 1, 9223372036854775808: 2, -1: 3}`,
	// Types that have no literals, and literals without a type.
	`type S struct{ f int }
type P *S
type I interface{}
type F func()
type C chan int
var x = 1
var a = int{}
var b = int{1}
var c = string{x, y}
var d = P{f: x}
var e = I{}
var f = F{}
var g = C{1}
var h = any{a: x, b}
var i = error{f: undefined, g: {1}}
var j = (*S){}
var k = *S{}
var l = undefined{x, y: x, undefined: z}
var m = x{1}
var n = nil{}
var o = len{}`,
	`type S struct{ f []int; g S2 }
type S2 struct{ h int }
var a = S{f: {1}}
var b = S{{1}, {2}}
var c = S{f: {x}, g: {y}}
var d = S{f: {{1}}}
var e = int{{1}, {2}}
var f = undefined{{x}}
var g = S{g: {h: {}}}`,
	`type S struct{ f int }
var a = [S{}.f]int{}
var b [S{1}.f]int
var c = [[]int{1}]int{}
const d = len
type T [S{}]int
type U struct{ f [[]U{{}}]int }
type V struct{ f [[]*V{{}}]int }
type W struct{ f [map[string]W{"a": {}}]int }`,
	`type S struct{ f int }
var a, b = S{1}, []int{2}
var c, d = S{}
var e = S{f: g}
var g = h.f
var h = S{f: 1}
var i = []int{j}
var j = k
var k = i
var l = S{f: l.f}
var m = []int{n: 1}
const n = 2`,
	`var a = []int{1}{2}
var b = S{}{}
var c = [][]int{{1}}{}
type S struct{}
var d = S{}.x{}
var e = (S{}){}
var f = []int{:1}
var g = []int{1:}
var h = S{:}
var i = []int{,}
var j = S{f: 1, , g: 2}`,
	`const (
	a = iota
	b
)
var c = []int{a: 1, b: 2}
var d = [...]string{a: "a", b: "b"}
const (
	e = S{iota}.f
	f
)
type S struct{ f int }
const (
	g, h = iota, []int{iota: 1}
	i, j
)`,
	// What the deliberate breaks passed until 300,000 random packages
	// caught them: an element that is no expression is assigned
	// nothing, and an index past the end that is met twice is no
	// duplicate.
	`var a = [16]byte{0, 1, 2, 3, 4, 5, 6, 7, , 8}
var b = []string{"a", , 1}
var c = map[string]int{"a": , "b": 2}`,
	`var a = [2]int{0, 1, 2, 1: 0, 3}
var b = [1]string{"a", "b", 0: "c", "d", "e"}`,
	// And what breaks by hand passed: an index that was met before the
	// ones below it, and an index that is no constant, which is not
	// held against the indices before it.
	`var a = []int{1: 0, 0: 1, 9}
var b = [...]string{2: "a", 0: "b", "c", "d"}
var v int
var c = []int{5: 0, 4: 1, v: 2, 3}
var d = [8]int{5: 0, 4: 1, v + 1: 2, 3, 4: 5}`,
	// The elements of an array that counts them are variables: their
	// type cannot be a constraint.
	`type C interface{ ~int | ~string }
var a = [...]C{}
var b = [...]interface{ comparable }{nil}
var c = [2]C{}
var d = []C{}`,
	// The type of the elements is for the literal that is an element,
	// and for none after it.
	`type T struct{ x int }
type S struct{ f T }
var a = []T{{1}}
var b = S{f: {1}}
var c = []T{T{2}}
var d = S{f: {3}}
var e = []int{1}
var f = S{f: {4}}
var g = map[T]T{{5}: T{6}}
var h = S{f: {7}}
type U struct{ g []int; f T }
var i = U{g: []int{1}, f: {8}}
var j = U{[]int{1}, {9}}`,
	// Two structs without a name that embed each other behind a
	// pointer, which Go takes for no cycle beside T: a name is found in
	// them, and Go never ends on a name that they do not have.
	`type T struct{ y U }
type A struct{ B }
type U = struct{ A; *B }
type B = struct{ U }
var b = U{}
var c = b.A
var d = b.U
var e = b.B
var f = U{A: A{}, B: nil}
var g = b.A.B.U.A
var h = b == b`,
	`type T struct{ y U }
type A struct{ B }
type U = struct{ A; *B }
type B = struct{ U }
var b = U{x: 1}`,
}

// composedPackages are packages of several files that write composite
// literals, and what the Go version of a file decides of them.
var composedPackages = [][]string{
	{"package p\n\ntype E struct{ x int }\ntype S struct{ E }\nvar a = S{x: 1}\n", "//go:build go1.26\n\npackage p\n\nvar b = S{x: 2}\n",
		"//go:build go1.27\n\npackage p\n\nvar c = S{x: 3}\n"},
	{"//go:build go1.27\n\npackage p\n\ntype E struct{ x int }\ntype S struct{ *E }\nvar a = S{x: 1}\n", "package p\n\nvar b = S{x: 2}\n"},
	{"package p\n\ntype S struct{ f int; g T }\nvar a = S{1, {x: 1}}\n", "package p\n\ntype T struct{ x int }\nvar b = []T{{1}, a.g}\n"},
	{"package p\n\nvar a = []T{{b}}\n", "package p\n\ntype T struct{ x int }\nvar b = c.x\n", "package p\n\nvar c = T{x: 1}\n"},
	{"package p\n\ntype S struct{ f int }\nvar a = S{g: 1}\n//line x.go:7\nvar b = S{1, 2}\n"},
	{"package main\n\ntype S struct{ main, init int }\nvar a = S{main: 1, init: 2}\nvar b = []int{init: 1}\n"},
	{"package p\n\ntype S struct{ f int }\nvar a = S{f: 1}[0]\n"},
	{"package p\n\nvar a = []int{1}[0]\n"},
	{"package p\n\nvar a = []func(){func() {}}\n"},
	{"package p\n\ntype S[P any] struct{ f P }\nvar a = S[int]{f: 1}\n"},
	{"package p\n\nvar a = len([]int{1})\n"},
}
