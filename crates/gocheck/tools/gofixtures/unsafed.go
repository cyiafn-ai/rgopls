package main

// unsafePackages are packages that import package unsafe: its
// functions with arguments of every kind, its pointer type and the
// conversions of it, sizes that are not constant because a type is
// declared still, here or in another package, and the versions of Go
// that the functions ask for.
var unsafePackages = [][]string{
	// The functions and what Go says of wrong arguments, the
	// conversions, a pointer as an embedded field and as a receiver,
	// types whose sizes wait for themselves.
	{`package p

import "unsafe"

type S struct {
	a bool
	b int64
	c struct{ d, e int32 }
	*T
}

type T struct{ x, y int }

func (S) m() {}

var s S
var p *S

const (
	c1 = unsafe.Sizeof(s)
	c2 = unsafe.Alignof(s.b)
	c3 = unsafe.Offsetof(s.c)
	c4 = unsafe.Offsetof(s.c.e)
	c5 = unsafe.Offsetof(p.b)
	c6 = unsafe.Offsetof(s.x)
	c7 = unsafe.Offsetof(s.m)
	c8 = unsafe.Offsetof(s)
	c9 = unsafe.Offsetof(s.zz)
	c10 = unsafe.Sizeof(1)
	c11 = unsafe.Sizeof(nil)
	c12 = unsafe.Sizeof()
	c13 = unsafe.Sizeof(1, 2)
)

var up unsafe.Pointer = unsafe.Pointer(&s)
var u = uintptr(up)
var q = (*T)(up)
var r = unsafe.Pointer(u)
var bad = unsafe.Pointer(1.5)
var bad2 = int(up)
var a1 = unsafe.Add(up, 1)
var a2 = unsafe.Add(up, -1)
var a3 = unsafe.Add(u, 1)
var a4 = unsafe.Add(up, 1.5)
var s1 = unsafe.Slice(&s, 2)
var s2 = unsafe.Slice(s, 2)
var s3 = unsafe.Slice(&s, -1)
var s4 = unsafe.SliceData([]int{1})
var s5 = unsafe.SliceData(1)
var s6 = unsafe.String(new(byte), 3)
var s7 = unsafe.String(&s, 3)
var s8 = unsafe.StringData("a")
var s9 = unsafe.StringData(1)
var f = unsafe.Sizeof
var _ unsafe.Sizeof
var _ = unsafe.Missing
var _ = unsafe.pointer
var _ = up == nil
var _ unsafe.Pointer = nil
const cp unsafe.Pointer = nil

type E struct{ unsafe.Pointer }

func (unsafe.Pointer) m() {}

type A [unsafe.Sizeof(A{})]int
type B struct{ f [unsafe.Sizeof(vb)]byte }

var vb B

func g() {
	unsafe.Sizeof(1)
	_ = unsafe.Slice(p, 1)[0]
}
`},
	// Package unsafe behind a dot and behind another name, names
	// of the package that the file declares too, types that are too
	// large, operators and conversions of the pointer type, the
	// functions as statements and their lengths.
	{`package p

import . "unsafe"
import u "unsafe"

type Pointer int

var Sizeof = 1

func Add() {}

var x Pointer
var s struct {
	a int8
	b [1 << 40]int64
	c [1 << 40][1 << 30]int64
}

const (
	k1 = Sizeof(x)
	k2 = u.Sizeof(s.b)
	k3 = u.Sizeof(s)
	k4 = Alignof(s)
	k5 = Offsetof(s.c)
	k6 = (u.Sizeof)(x)
	k7 = u.Offsetof((s.b))
	k8 = u.Offsetof((s).b)
	k9 = u.Sizeof(1 << 70)
	k10 = u.Sizeof("a") + u.Sizeof(1.5) + u.Sizeof('a') + u.Sizeof(1i) + u.Sizeof(true)
	k11 uint8 = u.Sizeof([300]byte{})
	k12 = u.Alignof(struct{}{}) + u.Alignof([0]int64{}) + u.Alignof(complex64(1)) + u.Alignof(any(nil))
)

var up u.Pointer
var _ = up + 1
var _ = up < up
var _ = up == up
var _ = *up
var _ = up.x
var _ = u.Pointer(nil)
var _ = u.Pointer(uintptr(0))
var _ = uintptr(u.Pointer(nil))
var _ = (*int)(nil) == up
var _ = u.Pointer(&up)
var _ = u.Pointer(up)
var _ = u.Pointer("a")
var _ = u.Pointer([]int{})
var _ = u.Pointer(func() {})
var _ = (func())(up)
var _ = (chan int)(up)
var _ = map[u.Pointer]int{nil: 1, up: 2}
var _ = []u.Pointer{nil, &x, up}

type N u.Pointer
type M uintptr
type PI *int

var n N
var _ = N(up)
var _ = u.Pointer(n)
var _ = N(&x)
var _ = M(up)
var _ = u.Pointer(M(1))
var _ = PI(up)
var _ = u.Pointer(PI(nil))
var _ = N(M(1))
var _ = M(n)
var _ = PI(n)

func f() {
	u.Sizeof(x)
	u.Add(up, 1)
	u.Slice(&x, 1)
	u.String(nil, 1)
	u.StringData("")
	u.SliceData([]int{})
	u.Offsetof(s.a)
	defer u.Sizeof(x)
	go u.Add(up, 1)
	defer u.Add(up, 1)
	var i8 int8
	var f32 float32
	_ = u.Add(up, i8)
	_ = u.Add(up, f32)
	_ = u.Slice(&x, i8)
	_ = u.Slice(&x, 1<<70)
	_ = u.Add(up, 1<<70)
	_ = u.Add(up, -1<<70)
	_ = u.Slice(PI(nil), uint8(3))
	_ = u.Slice(nil, 1)
	_ = u.SliceData(nil)
	_ = u.SliceData([...]int{1})
	type SL []string
	_ = u.SliceData(SL{})
	_ = u.String(nil, 2)
	type BP *byte
	_ = u.String(BP(nil), 2)
	_ = u.String((*uint8)(nil), 2)
	_ = u.String((*int8)(nil), 2)
	type ST string
	_ = u.StringData(ST("a"))
	_ = u.Sizeof(x...)
	_ = u.Add(up, 1...)
	_, _ = u.Sizeof(x)
	var a, b = u.Add(up, 1)
	_, _ = a, b
	_ = u.Sizeof(f)
	_ = u.Sizeof(f())
	_ = u.Sizeof(u)
	_ = u.Sizeof(int)
	_ = u.Offsetof(u.Sizeof)
	_ = u.Offsetof(int.x)
	_ = u.Offsetof(undefined.x)
	_ = u.Offsetof(s.undefined.x)
	_ = len(u.Slice(&x, 1))
}
`},
	// Files that ask for a version of Go older than a function is.
	{`//go:build go1.16

package p

import "unsafe"

var up unsafe.Pointer
var x int
var _ = unsafe.Add(up, 1)
var _ = unsafe.Slice(&x, 1)
var _ = unsafe.SliceData([]int{})
var _ = unsafe.String(nil, 1)
var _ = unsafe.StringData("")
var _ = unsafe.Add(x, 1)
var _ = unsafe.Slice(x, 1)
var _ = unsafe.SliceData(1)
`,
		`//go:build go1.19

package p

import "unsafe"
import _ "unsafe"
import us "unsafe"

var _ = unsafe.Add(up, 1)
var _ = unsafe.Slice(&x, 1)
var _ = unsafe.SliceData([]int{})
var _ = unsafe.String(nil, 1)
var _ = unsafe.StringData("")
`},
	// Sizes of the types of other packages: a recursive type, whose
	// answer the other package has found, and the type that the
	// compiler sizes in a package of path simd.
	{`package p

import "unsafe"
import "q"
import "simd"

const a = unsafe.Sizeof(q.U{})
const b = unsafe.Sizeof(q.V{})
const c = unsafe.Sizeof(q.W{})
const d = unsafe.Sizeof(simd.V{})
const e = unsafe.Sizeof(q.R{})
const f = unsafe.Sizeof(q.Ok{})
const g = unsafe.Offsetof(q.X.F)
const h = unsafe.Alignof(q.X)
const i = unsafe.Sizeof(simd.W{})

type T struct{ a [unsafe.Sizeof(U{})]int }
type U struct{ t T }

type T2 [unsafe.Sizeof(x2)]int

var x2 struct{ f T2 }

type T3 struct{ f [unsafe.Offsetof(y3.g)]int }

var y3 struct {
	g int
	h T3
}

type A1 = [unsafe.Sizeof(A1{})]int
type A2 = struct{ f [unsafe.Sizeof(A3{})]int }
type A3 = A2

func fn() {
	type L [unsafe.Sizeof(L{})]int
	type L2 struct{ f [unsafe.Sizeof(v)]int }
	var v L2
	type L3 struct{ f [unsafe.Sizeof(L4{})]int }
	type L4 struct{ g L3 }
	_ = v
}
`,
		":q", `package q

import "unsafe"

type U [2]U
type V struct{ v V }
type W struct{ f [unsafe.Sizeof(W{})]int }
type R struct{ r *R; s []R; m map[int]R }
type Ok struct{ a, b int }

var X struct{ E, F Ok; G V }

const S = unsafe.Sizeof(V{})
const S2 = unsafe.Sizeof(V{})
`,
		":simd", `package simd

import "unsafe"

type _simd struct{}

type V struct {
	_simd
	a int
}

type W struct{ v [2]V }

const S = unsafe.Sizeof(V{})
const O = unsafe.Offsetof(V{}.a)
const A = unsafe.Alignof(V{})
`},
	// A package of the name unsafe beside the real one, so that the
	// pointer type is written with its path, pointer types of another
	// package, calls in the argument of a size and wrong counts of
	// arguments.
	{`package p

import "unsafe"
import "q"
import xu "x/unsafe"

type N unsafe.Pointer

func (N) m()  {}
func (*N) pm() {}

type E1 struct{ unsafe.Pointer }
type E2 struct{ *unsafe.Pointer }
type E3 struct{ N }
type E4 struct{ *N }
type E5 struct{ q.UP }
type E6 struct{ q.NP }

var _ N = nil
var _ = N(nil)
var _ = unsafe.Pointer(0)
var _ = unsafe.Pointer(uintptr(0))
var _ = unsafe.Pointer("a")
var _ int = q.UP
var _ int = q.NV
var _ xu.Pointer = q.UP
var _ unsafe.Pointer = xu.P
var _ = xu.Sizeof(1)
var _ = unsafe.Offsetof(q.X)
var _ = unsafe.Offsetof(q.X.F)
var _ = unsafe.Offsetof(q.C)
var _ = unsafe.Offsetof(unsafe.Pointer)
var _ = unsafe.Offsetof(xu.P.f)
var _ = unsafe

func f() (s struct{ x, y int }) { return }
func g() (int, int)             { return 0, 0 }

var arr [4]int

const _ = len([1]uintptr{unsafe.Sizeof(f())})
const _ = len([1]uintptr{unsafe.Sizeof(arr)})
const _ = len([1]uintptr{unsafe.Offsetof(f().y)})
const _ = len([1]uintptr{unsafe.Sizeof(W{})})
const _ = unsafe.Sizeof(g())
const _ = unsafe.Sizeof(undefined)
const _ = unsafe.Sizeof(up) + unsafe.Alignof(up)
const _ = iota + unsafe.Sizeof([iota + 3]byte{})

type W [unsafe.Sizeof(W{})]int

var up unsafe.Pointer
var _ [unsafe.Sizeof(up)]int = [9]int{}
var _ int8 = unsafe.Sizeof([300]byte{})
var _ = unsafe.Add(nil, 1)
var _ = unsafe.Add(N(nil), 1)
var _ = unsafe.Add(up, arr)
var _ = unsafe.Add(up)
var _ = unsafe.Add()
var _ = unsafe.Add(up, 1, 2)
var _ = unsafe.Slice()
var _ = unsafe.Slice(&arr)
var _ = unsafe.Slice(&arr, "a")
var _ = unsafe.String()
var _ = unsafe.String(nil)
var _ = unsafe.StringData()
var _ = unsafe.SliceData()
var _ = unsafe.Offsetof()
var _ = unsafe.Offsetof(arr.x, arr.y)
var _ = unsafe.Alignof()
var _ = any(up).(unsafe.Pointer)
var _ = any(up).(N)

func h() {
	switch any(up).(type) {
	case unsafe.Pointer, N:
	}
	for range up {
	}
	var unsafe = 1
	_ = unsafe.Sizeof
	up.m()
	N(up).m()
	(*N).pm(nil)
	up++
	up = nil
	up = &arr
	up = unsafe.Pointer(&arr)
	var p *int = up
	_ = p
}
`,
		":q", `package q

import "unsafe"

type NP unsafe.Pointer

var UP unsafe.Pointer
var NV NP
var X struct{ E, F int }

const C = 1
`,
		":x/unsafe", `package unsafe

type Pointer *int

var P struct{ f Pointer }

func Sizeof(int) int { return 0 }
`},
	// What the breaks of the checker showed to be missing: an offset
	// through embedded structs and through pointers, of a method and of
	// a field too far in, sizes of nothing, a size that is asked again
	// once its type is declared, a cycle whose first type in the source
	// is not the one that closes it, a size behind an alias, the size
	// of a defined type of the universe, typed lengths that overflow,
	// the results of the functions as values that are no variables,
	// and packages that are named or placed like simd without being
	// it.
	{`package p

import "unsafe"
import "q"
import xs "x/simd"
import "y"
import "simd"

const a = unsafe.Sizeof(q.A2{})
const b = unsafe.Sizeof(q.A2{})
const c = unsafe.Sizeof(xs.V{})
const d = unsafe.Sizeof(y.V{})
const e = unsafe.Alignof(nil)
const f = unsafe.Sizeof(nil)

type In struct {
	a int8
	b int64
}
type Out struct {
	c int8
	In
	d struct {
		e int16
		In
	}
}

var o Out
var pi *int
var ppo **Out
var po *Out

const g = unsafe.Offsetof(o.b)
const h = unsafe.Offsetof(o.d.b)
const i = unsafe.Offsetof(pi.x)
const j = unsafe.Offsetof(ppo.c)
const k = unsafe.Offsetof(po.b)
const l = unsafe.Offsetof(o.In.b)

type T struct{ a [unsafe.Sizeof(U{})]int }
type U struct{ t T }

const m = unsafe.Sizeof(T{})
const n = unsafe.Sizeof(U{})

var _ = unsafe.Add(unsafe.Pointer(po), 1) == nil
var up unsafe.Pointer

func fn() {
	p := &up
	*p = unsafe.Add(up, 2)
	_ = &unsafe.Add(up, 2)
	unsafe.Add(up, 2) = nil
	unsafe.Slice(pi, 2)[0] = 1
	unsafe.Slice(pi, 2) = nil
	unsafe.SliceData([]int{}) = nil
	unsafe.StringData("") = nil
	unsafe.String(nil, 0) = ""
}

type PM struct{ In }

func (*PM) pm() {}
func (PM) vm()  {}

type EP struct {
	*In
	z int
}

var pmv PM
var ep *EP
var big struct {
	a [1 << 40][1 << 30]int64
	b int
}

const (
	s0 = unsafe.Sizeof(struct{}{})
	s1 = unsafe.Sizeof([0]int{})
	s2 = unsafe.Offsetof((o))
	s3 = unsafe.Offsetof((pmv.vm))
	s4 = unsafe.Offsetof(pmv.pm)
	s5 = unsafe.Offsetof(po.zz)
	s6 = unsafe.Offsetof(ep.a)
	s7 = unsafe.Offsetof(big.b)
	s8 = unsafe.Offsetof(big.a)
	s9 = unsafe.Sizeof(y.Plain{})
	s10 = unsafe.Offsetof((&pmv).pm)
	s11 = unsafe.Offsetof(ep.z)
)

func gn() {
	v := 1
	_ = unsafe.Offsetof(v)
	w := o
	_ = unsafe.Offsetof(w.c)
	var bp *byte
	var sv []int
	var sp *int
	var str string
	unsafe.String(bp, 0) = ""
	unsafe.SliceData(sv) = nil
	unsafe.Slice(sp, 1) = nil
	unsafe.StringData(str) = nil
	unsafe.Add(up, 1) = nil
	_ = &unsafe.String(bp, 0)
	_ = unsafe.Sizeof(simd.Plain{})
}

var v2 X2

type Y2 struct{ a [unsafe.Sizeof(X2{})]int }
type X2 struct{ y Y2 }

const big64 uint64 = 1 << 63

var _ = unsafe.Add(up, big64)
var _ = unsafe.Slice(pi, big64)
var _ = unsafe.String(nil, big64)
var _ = unsafe.String(nil, 1.5)
var _ = unsafe.String(nil, -1)
var _ = unsafe.String(nil, "a")
var _ = unsafe.Add(up, -big64)

type T0 struct{ x *X3 }
type Y3 struct{ a [unsafe.Sizeof(X3{})]int }
type X3 struct{ y Y3 }

type T4 struct{ a [unsafe.Sizeof(AT4{})]int }
type AT4 = T4

type T5 struct{ a [unsafe.Sizeof(struct{ f AT5 }{})]int }
type AT5 = T5

type T00 struct{ x *T8 }
type U8 struct{ t T8 }
type T8 struct{ a [unsafe.Sizeof(U8{})]int }

var err error
var cmp comparable

const (
	e0 = unsafe.Sizeof(err)
	e1 = unsafe.Sizeof(cmp)
	e2 = unsafe.Sizeof(struct{ e error }{})
	e3 = unsafe.Alignof(err)
)
`,
		":q", `package q

type A2 struct{ b B2 }
type B2 struct{ b [2]B2 }
`,
		":x/simd", `package simd

type _simd struct{}

type V struct {
	_simd
	a int
}
`,
		":y", `package y

type _simd struct{}

type V struct {
	_simd
	a int
}

type Plain struct{ a int }
`,
		":simd", `package simd

type _simd struct{}

type Plain struct{ a int }
`},
	// Two dot imports that bring one name: the other declaration is
	// named only if it has a place, which no object of unsafe has.
	{"package p\n\nimport . \"unsafe\"\nimport . \"unsafe\"\n\nvar _ = Sizeof(0)\n"},
	{"package p\n\nimport . \"unsafe\"\nimport . \"q\"\n\nvar _ Pointer\n", ":q", "package q\n\ntype Pointer int\n\nfunc Sizeof() {}\n"},
	{"package p\n\nimport . \"q\"\nimport . \"unsafe\"\n\nvar _ Pointer\n", ":q", "package q\n\ntype Pointer int\n\nfunc Sizeof() {}\n"},
	// A package named unsafe that imports the real one.
	{"package unsafe\n\nimport \"unsafe\"\n\ntype Pointer int\n\nvar _ int = unsafe.Pointer(nil)\nvar _ Pointer = unsafe.Pointer(nil)\nvar _ = unsafe.Sizeof(Pointer(0))\n"},
	// Imports of unsafe that nothing uses.
	{"package p\n\nimport \"unsafe\"\nimport u \"unsafe\"\nimport . \"unsafe\"\nimport _ \"unsafe\"\n"},
	// Names of the package and of what a dot import brings that
	// another file declares: Go names no other declaration for an
	// object of unsafe, which has no place.
	{"package p\n\nimport \"unsafe\"\n\nvar _ unsafe.Pointer\n", "package p\n\nvar unsafe int\n\nfunc Pointer() {}\n", "package p\n\nimport . \"unsafe\"\n\nvar _ = Sizeof(1)\n"},
	// The path written in other ways, in a package that another
	// imports, and paths that only look like it.
	{"package p\n\nimport \"\\x75nsafe\"\n"},
	{"package p\n\nimport `unsafe`\n\nvar _ = unsafe.Sizeof(0)\n"},
	{"package p\n\nimport \"q\"\n\nvar _ = q.C\n", ":q", "package q\n\nimport \"unsafe\"\n\nconst C = unsafe.Sizeof(0)\n"},
	{"package p\n\nimport \"unsafe \"\nimport \"c\"\nimport \"Unsafe\"\n"},
}

// endlessDep is a package with a struct type that holds itself, found
// only after an array length asked what is under the type: the type
// is invalid, and the struct stays under it.
const endlessDep = `package q

type B struct{ z struct{ z B } }
type T struct {
	B
	f map[uint8]B
}

var F [map[T]int{{B{}, nil}: 1}]int

type E [0]B
type N [2]E
type S struct{ e E }
type Fine struct {
	A int
	B [2]string
}
type W struct {
	Fine
	T
}
type Z = [0]B
`

// endlessPackages ask for sizes of types that hold themselves: Go
// measures such a type until its stack overflows, but for the size of
// an array without elements, here and in a package that imports the
// type.
var endlessPackages = [][]string{
	{"package p\n\nimport \"q\"\nimport \"unsafe\"\n\nconst _ = unsafe.Sizeof(q.T{})\n", ":q", endlessDep},
	{"package p\n\nimport \"q\"\nimport \"unsafe\"\n\nconst _ = unsafe.Alignof(q.E{})\n", ":q", endlessDep},
	{"package p\n\nimport \"q\"\nimport \"unsafe\"\n\nconst _ = unsafe.Sizeof(q.S{})\n", ":q", endlessDep},
	{"package p\n\nimport \"q\"\nimport \"unsafe\"\n\nconst _ = unsafe.Sizeof([3]q.B{})\n", ":q", endlessDep},
	{"package p\n\nimport \"q\"\nimport \"unsafe\"\n\nconst _ = unsafe.Offsetof(q.W{}.Fine)\n", ":q", endlessDep},
	{"package p\n\nimport \"q\"\nimport \"unsafe\"\n\nconst _ = unsafe.Offsetof(q.W{}.Fine.B)\n", ":q", endlessDep},
	{"package p\n\nimport \"q\"\nimport \"unsafe\"\n\nvar _ [unsafe.Sizeof(struct {\n\ta int\n\tb [0]q.B\n}{})]int\n", ":q", endlessDep},
	{"package p\n\nimport \"q\"\nimport \"unsafe\"\n\nconst (\n\t_ = unsafe.Sizeof(q.E{})\n\t_ = unsafe.Sizeof(q.N{})\n\t_ = unsafe.Sizeof([3][0]q.B{})\n\t_ = unsafe.Sizeof([0][3]q.B{})\n\t_ = unsafe.Sizeof(q.Fine{})\n\t_ = unsafe.Alignof(q.Fine{})\n\t_ = unsafe.Offsetof(q.Fine{}.B)\n\t_ = unsafe.Sizeof(struct{ a, b q.Fine }{})\n\t_ = unsafe.Alignof([2]struct{ a, b [2]q.Fine }{})\n\t_ = unsafe.Sizeof(q.Z{})\n)\n", ":q", endlessDep},
	{"package p\n\nimport \"unsafe\"\n\ntype B struct{ z struct{ z B } }\ntype T struct {\n\tB\n\tf map[uint8]B\n}\n\nvar F [map[T]int{{B{}, nil}: 1}]int\n\nfunc f() { _ = unsafe.Sizeof(T{}) }\n"},
	{"package p\n\nimport \"unsafe\"\n\ntype A [2]A\ntype T struct {\n\ta A\n\tf map[uint8]A\n}\n\nvar F [map[T]int{{A{}, nil}: 1}]int\n\nfunc f() { _ = unsafe.Sizeof(A{}) }\n"},
	{"package p\n\nimport \"unsafe\"\n\ntype A [2]A\ntype T struct {\n\ta A\n\tf map[uint8]A\n}\n\nvar F [map[T]int{{A{}, nil}: 1}]int\n\nfunc f() { _ = unsafe.Alignof([0]A{}) }\n"},
	{"package p\n\nimport \"unsafe\"\n\ntype A [2]A\ntype T struct {\n\ta A\n\tf map[uint8]A\n}\n\nvar F [map[T]int{{A{}, nil}: 1}]int\n\nfunc f() {\n\t_ = unsafe.Sizeof([0]A{})\n\t_ = unsafe.Sizeof(struct{}{})\n}\n"},
}
