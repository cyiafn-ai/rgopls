package main

// objectPathSeeds are pairs of a package q to import, or no text, and
// a file with each kind of object that objectpath.For gives a path
// or refuses one: objects of the package, fields, parameters and
// results at every depth of a type, methods of types and of
// interfaces, aliases that come first by name, types that share a
// struct, type parameters, local objects, and objects of the
// universe and of another package.
var objectPathSeeds = [][2]string{
	{"", `package p

type T struct {
	A  int
	b  string
	In struct{ X, y int }
	F  func(a int, B string) (r *T, Err error)
	M  map[struct{ Key int }]struct{ K int }
	C  chan []*[2]struct{ Deep int }
}

type I interface {
	Get(k int) (v string)
	set(V string)
}

type J interface {
	I
	Extra() struct{ Q int }
}

func (t T) Value(n int) (m int) { return t.A + n }
func (t *T) Ptr()               {}
func (t T) lower(X int)         {}

type alias = T
type Alias = struct{ Z int }
type u struct{ Up int }

var V, W struct{ Shared int }
var v struct{ hidden, Seen int }

const C, c = 1, 2

func F(P int, q T) (R struct{ Res int }) {
	var local struct{ L int }
	type Local struct{ LF int }
	x := Local{LF: local.L + P + q.A + R.Res}
	_ = x.LF + V.Shared + W.Shared + v.Seen + C + c + q.In.X + q.In.y
	g := func(Inner int) (Out int) { return Inner }
	_ = g
lbl:
	for {
		break lbl
	}
	return
}

func f(Up int) {}

func init() {}
`},
	// An alias that comes before its type by name, types that share
	// a struct, and what only a variable that is not exported holds.
	{"", `package p

type B = T2
type T2 struct{ F int }

func (T2) M(X int) (Y int) { return X }
func (*T2) N()             {}

type A struct{ X int }
type Z A
type Y Z

type D C2
type C2 struct{ Shared int }

var hidden struct{ Exp int }
var Shown = hidden
var Again = Shown

type Fn func(cb func(X int) (Y string)) (out func() struct{ Z int })

type Ptr *struct{ P int }
type Arr [3]struct{ E int }
type Sl []struct{ S int }
type Mp map[struct{ MK int }]struct{ MV int }
type Ch chan struct{ CE int }

func use(a A, z Z, y Y, d D, c C2, b B, t T2) int {
	t.M(1)
	b.N()
	return a.X + z.X + y.X + d.Shared + c.Shared + b.F + hidden.Exp + Shown.Exp + Again.Exp
}
`},
	// The methods of interfaces in the order of their ids, embedded
	// ones too, and the same method reached twice.
	{"", `package p

type Reader interface {
	Read(p []byte) (n int, err error)
	close()
}

type Writer interface {
	Write(p []byte) (n int, err error)
	Close() error
}

type Both interface {
	Reader
	Writer
	Zed(arg struct{ ZF int })
	also(Arg int)
	error
}

type Wrap struct{ Both }

var Anon interface {
	Reader
	Anon(X int)
}

var e error

func use(b Both, w Wrap) {
	b.Read(nil)
	b.close()
	b.Write(nil)
	b.Close()
	b.Zed(struct{ ZF int }{})
	b.also(1)
	_ = b.Error()
	w.Read(nil)
	Anon.Anon(1)
	Anon.Read(nil)
	_ = e.Error()
	_ = len("") + cap([]int(nil))
	var x int = nil
	_ = x
}
`},
	// Type parameters of types that are declared.
	{"", `package p

type G[T any, U interface{ M(X int) }] struct {
	F T
	S []U
}

type H[K comparable] interface {
	Key() K
}

type P[T any] *T
`},
	{"", `package p

func Gen[T any, U interface{ Do(V T) }](x T, u U) (y T) {
	u.Do(x)
	return x
}

type G[T any] struct{ F T }

func (g G[T]) M(X T) (Y T) { return g.F }

type GA[T any] = struct{ X T }

var Inst G[int]
var _ = Inst.F
`},
	// Receivers with type parameters, without the generic alias that
	// the checker declines.
	{"", `package p

type G[T any] struct{ F T }

func (g G[T]) M(X T) (Y T) { return g.F }

type Pair[K comparable, V any] struct{ Key K }

func (p *Pair[K, V]) Get(k K) (v V) { return v }
`},
	// An alias inside a type, a method that two parts of one type
	// lead to, receivers named by aliases, and names that are
	// exported without a letter of ASCII.
	{"", `package p

type A []Alias2
type Alias2 = struct{ Z int }

type AF func(interface{ I2 }) interface{ I2 }
type I2 interface{ N(Y int) }

type B map[interface{ I }]interface{ I }
type C func(interface{ I }) interface{ I }

type I interface{ M(X int) }

type T struct{}
type AT = T
type AP = *T

func (t AT) Via(P int)     {}
func (t *AT) PtrVia(Q int) {}
func (t AP) Ptr(R int)     {}

var Ωmega struct{ F int }
var ωmega struct{ G int }

func use(a A, b B, c C, t T) int {
	t.Via(1)
	t.PtrVia(2)
	t.Ptr(3)
	return a[0].Z + Ωmega.F + ωmega.G
}
`},
	// Objects of another package, of package unsafe and names of
	// packages.
	{`package q

type QI interface {
	QM(A int) (B string)
	qm()
}

type QT struct {
	QF int
	In struct{ Deep int }
}

func (QT) Meth(P int) {}

type QA = QT

var QV struct{ VF int }

var qv struct{ Hid int }

func QFn(a int) (r struct{ RF int }) { return }

func QHid() *struct{ Hid int } { return &qv }
`, `package p

import (
	"unsafe"

	"q"
	other "q"
)

type E interface {
	q.QI
	Own(x q.QT) q.QT
	Before()
}

type S struct {
	q.QT
	F other.QA
}

type QAlias = q.QT

var x = q.QV.VF + q.QT{}.QF + q.QT{}.In.Deep + q.QFn(1).RF + q.QHid().Hid

var size = unsafe.Sizeof(x) + uintptr(unsafe.Offsetof(S{}.F))

var ptr unsafe.Pointer

func use(s S, e E) {
	s.Meth(1)
	s.QT.Meth(2)
	e.QM(1)
	e.Own(s.F)
	e.Before()
	_ = s.QF
}
`},
}
