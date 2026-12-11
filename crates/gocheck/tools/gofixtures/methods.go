package main

// methodBodies are declarations of one file of package p that declare
// functions and methods with no body or an empty one.
var methodBodies = []string{
	// Functions, their results and what refers to them.
	`func f()
func g() {}
func h(x int, y ...string) (z int) {}
func i() int {}
func j() (int, string)
func k() () {}
var a = f
var b = h
var c = f == nil
var d func(int, ...string) int = h
var e func() = i`,
	// Names: twice, blank, and as other objects.
	`func f() {}
func f() {}
func _() {}
func _() {}
var g int
func g() {}
func h()
const h = 1
type T int
func T() {}`,
	// init and main outside package main.
	`func init() {}
func init() {}
func init(x int) {}
func init() int { }
func init()
var a = init
func main(x int) int {}
var b = main`,
	// Methods of a struct, by value and by pointer.
	`type T struct{ x int }
func (T) m() {}
func (t T) n(x int) string {}
func (t *T) p(y, z int) {}
func (*T) q() {}
func (_ T) r() {}
var a T
var b *T
var c = a.m
var d = a.p
var e = b.m
var f = b.p
var g = T.n
var h = (*T).p
var i = (*T).m
var j = T{}.p
var k = T.p
var l = T{}.m
var m = a.M
var n = a.x
var o = (&a).q`,
	// Methods twice, a field and a method of one name, a blank method.
	`type T struct{ m, n int; _ int }
func (T) m() {}
func (*T) m() {}
func (T) n() {}
func (T) o() {}
func (T) o(int) {}
func (T) _() {}
func (*T) _() {}
var a = T{}.o`,
	// Receivers that are no defined type of the package.
	`type P *int
type I interface{ m() }
type F func()
type A = int
type B = *T
type T struct{}
func (int) a() {}
func (*error) b() {}
func (P) c() {}
func (I) d() {}
func (F) e() {}
func (A) f() {}
func (*B) g() {}
func (B) h() {}
func (**T) i() {}
func ([]T) j() {}
func (undefined) k() {}
func (x) l() {}
var x int
func (struct{}) m() {}
func (error) n() {}
func (any) o() {}`,
	// Receivers through aliases and parentheses.
	`type T struct{}
type A = T
type B = A
type C = *T
type D = (*A)
func (A) m() {}
func (*B) n() {}
func (C) o() {}
func ((*T)) p() {}
func (((T))) q() {}
func (D) r() {}
var a T
var b = a.m
var c = a.n
var d = a.o
var e = a.p
var f = A.q
var g = a.r`,
	// A ring of aliases as a receiver, and a cgo name.
	`type A = B
type B = A
func (A) m() {}
type _Ctype_int int
func (_Ctype_int) n() {}
type C = _Ctype_int
func (*C) o() {}`,
	// Receivers missing, twice, or with two names.
	`type T struct{}
type U struct{}
func () f() {}
func (T, U) g() {}
func (a, b T) h() {}
func (a T, b *U) i() {}
func (t T) j(t int) {}
func (t T) k() (t int) {}
func (T) l(x, x int) {}`,
	// A function or a method that its own signature refers to.
	`func f(x [f == nil]int) {}
type T struct{}
func (T) m(x [T.m == nil]int) {}
func (T) n(x [T{}.n == nil]int) {}
func g() [len([1]int{g == nil: 1})]int {}
var h = f
type U [unsafe.Sizeof(U.m)]int
func (U) m() {}`,
	// Promoted methods and pointer methods through embedded fields.
	`type T struct{}
func (T) m() {}
func (*T) n() {}
type S struct{ T }
type P struct{ *T }
type Q struct{ S; *T }
var s S
var p P
var q Q
var a = s.m
var b = s.n
var c = S{}.n
var d = S.n
var e = (*S).n
var f = p.n
var g = P{}.n
var h = P.n
var i = q.m
var j = Q.n`,
	// Methods and interfaces.
	`type T struct{}
func (T) m() {}
func (*T) n() int {}
type I interface{ m() }
type J interface{ m(); n() int }
var a I = T{}
var b J = T{}
var c J = &T{}
var d = I(T{})
var e = T{}.(I)
var f = any(T{}).(J)
var g = any(&T{}).(J)
var h = J(nil).(T)`,
	// The order of the values goes around functions.
	`var a = f
var b = 1
func f() {}
var c = T{}.m
var d = c
type T struct{}
func (T) m() {}
var e = g
func g() int`,
	// Method expressions with named receivers and parameters.
	`type T struct{}
func (t T) a(x int) {}
func (T) b(x int) {}
func (_ T) c(x int) {}
func (t T) d(int) {}
func (t *T) e(x, y int) (z int) {}
func (T) f(...int) {}
var a = T.a
var b = T.b
var c = T.c
var d = T.d
var e = (*T).e
var f = (*T).a
var g = T.f
var h = a == nil`,
	// Missing returns, with names and without.
	`func f() int {}
func g() (x int) {}
func h() (x, y int) { }
func i() (int, string) {}
func j() ()
func k() {
}
type T struct{}
func (T) m() error {}
func (*T) n() (T) {}`,
	// Types that are invalid in a signature.
	`func f(x undefined) {}
func g() [-1]int {}
func h(x [2]f) {}
func i(int) (x, y map[[]int]int) {}
func j(x interface{ int }) {}
func k(x ...interface{ comparable }) {}
type T struct{}
func (x T) m(y T.m) {}`,
	// Dots where they are no last parameter, also in a receiver.
	`type T int
func (T... U) a() {}
func (...error) b() {}
func (t ...T) c()
func f(x, y ...int)
func g(a ...int, b int) {}
func h() (...int)`,
	// Methods of a type that is invalid before it is checked, or
	// after a cycle through a variable.
	`type T T
func (T) m(f func()) (x, y int) {}
func ((T)) m(p *U) {}
type S struct{ y [c.X << 1]int; S }
var c S
func (S) S() {}
func (S) y() {}`,
	// The methods that the question whether T implements an interface
	// checks, before their declarations come.
	`var a interface{ m(); n() int }
var b = T(a)
type T struct{}
func (T) m(x undefined1) {}
func (T) n(y undefined2) int {}
func (*T) y(q undefined3) {}
func (T) z(q undefined4) {}`,
	// The methods that the question whether T implements an interface
	// checks, before their declarations come.
	`var a interface{ m(); n() int }
var c T = a
type T struct{}
func (T) m(x undefined1) {}
func (T) n(y undefined2) int {}
func (*T) y(q undefined3) {}
func (T) z(q undefined4) {}`,
	// The methods that the question whether T implements an interface
	// checks, before their declarations come.
	`var a interface{ m(); n() int }
var d interface{ M() } = T{}
type T struct{}
func (T) m(x undefined1) {}
func (T) n(y undefined2) int {}
func (*T) y(q undefined3) {}
func (T) z(q undefined4) {}`,
	// The methods that the question whether T implements an interface
	// checks, before their declarations come.
	`var a interface{ m(); n() int }
var e = a.(T)
type T struct{}
func (T) m(x undefined1) {}
func (T) n(y undefined2) int {}
func (*T) y(q undefined3) {}
func (T) z(q undefined4) {}`,
	// The methods that the question whether T implements an interface
	// checks, before their declarations come.
	`var a interface{ m(); n() int }
var f = a == T{}
type T struct{}
func (T) m(x undefined1) {}
func (T) n(y undefined2) int {}
func (*T) y(q undefined3) {}
func (T) z(q undefined4) {}`,
	// The methods that the question whether T implements an interface
	// checks, before their declarations come.
	`var a interface{ m(); n() int }
var g interface{ n() int; m() } = &T{}
type T struct{}
func (T) m(x undefined1) {}
func (T) n(y undefined2) int {}
func (*T) y(q undefined3) {}
func (T) z(q undefined4) {}`,
	// The methods that the question whether T implements an interface
	// checks, before their declarations come.
	`var a interface{ m(); n() int }
var h = a.(*T)
type T struct{}
func (T) m(x undefined1) {}
func (T) n(y undefined2) int {}
func (*T) y(q undefined3) {}
func (T) z(q undefined4) {}`,
	// The methods that the question whether T implements an interface
	// checks, before their declarations come.
	`var a interface{ m(); n() int }
var i interface{ m(); y() } = T{}
type T struct{}
func (T) m(x undefined1) {}
func (T) n(y undefined2) int {}
func (*T) y(q undefined3) {}
func (T) z(q undefined4) {}`,
	// The methods that the question whether T implements an interface
	// checks, before their declarations come.
	`var a interface{ m(); n() int }
var j = interface{ z(int) }(T{})
type T struct{}
func (T) m(x undefined1) {}
func (T) n(y undefined2) int {}
func (*T) y(q undefined3) {}
func (T) z(q undefined4) {}`,
	// A conversion to an invalid type asks no type set, also with methods.
	`var g = B(c)
var c interface {
	a()
	a(uint8)
}
type B len
func (*U) f(t T) U {}`,
	// An interface that allows every type, and one with no type, ask
	// for no method.
	`var a interface{} = T{}
var b interface{ int; m() } = T{}
var c interface{ int; string; m() } = T{}
type T struct{}
func (T) m(x undefined1) {}`,
	// A receiver with type arguments declares type parameters.
	`type T struct{}
func (T[int]) m() {}`,
	// A method declared on a type of a type declaration that refers to
	// the method.
	`type T struct{ f [len(T{}.m)]int }
func (T) m() {}
type U struct{ g func() }
func (U) g() {}
var u U
var v = u.g`,
	// A field found at one depth ends the lookup before the embedded
	// types of the next depth are compared: comparing the two
	// interfaces would compute the type set of U and report its
	// duplicate method early.
	`type U = interface{ x(); V; x(a, b string) (c, d int) }
var d V
var f = d.x
type V struct{ any; *U; x int }
var g = 1 + "a"`,
	// A method of two receivers belongs to the type of the first.
	`type T struct{}
type U struct{}
func (T, U) m() {}
var x = T.m
var y = U.m`,
	// A method that a selector finds before its declaration is
	// checked: whether its receiver is a pointer is known from the
	// receiver as written, also through aliases, and two pointers
	// join it to no type.
	`type T struct{}
var x = T{}.m
var y = T.m
var z = T.n
func (*T) m() {}
type A = *T
func (*A) n() {}
type B = T
func (*B) o() {}
var w = T{}.o
var v = T{}.p
type C = *T
func (C) p() {}`,
	// A method declared twice is a method of the type once: the index
	// of the next one shows it.
	`type T struct{}
func (T) m() {}
func (T) m() {}
func (T) n() {}
var x = T.n`,
	// Type names that cgo makes, and one that only looks like them.
	`type _Ctype_int int
func (_Ctype_int) m() {}
type _Cx int
func (_Cx) m() {}`,
	// Methods that an assignment, a comparison, an assertion or a
	// conversion declares while it asks for them, each followed by an
	// error that shows whether the method was declared before it.
	`var a interface{ m() } = (*T)(nil)
var b = 1 + "a"
type T undefined1
func (T) m(x undefined2) {}`,
	`var i interface{ m() }
var t U
var a interface{ m() } = t
var b = 1 + "a"
var c = i.(U)
var d = 1 + "b"
type U undefined1
func (U) m(x undefined2) {}`,
	`var a interface{ int; string; m() } = T{}
var b = 1 + "a"
type T struct{}
func (T) m(x undefined1) {}`,
	`var i interface{ m() }
var t T
var a = i == t
var b = 1 + "a"
var c T = i
var d = 1 + "b"
var e = i.(T)
var f = 1 + "c"
type T struct{}
func (T) M(x undefined1) {}`,
	`var a interface{ m(); n() } = T{}
var b = 1 + "a"
type T struct{ m func() }
func (T) n(x undefined1) {}`,
	`var a interface{ m(); n() } = T{}
var b = 1 + "a"
type T struct{}
func (T) m() {}
func (T) n(x undefined1) {}`,
	// A third method of one name is declared already at the first.
	`type T struct{}
func (T) m() {}
func (T) m(int) {}
func (T) m(string) {}`,
	// A receiver of a type with uintptr under it is valid.
	`type V uintptr
func (V) m() {}`,
	// A value of an interface type that is not strictly comparable
	// does not implement comparable outside a constraint.
	`type T interface{ m() }
var c comparable
var x = struct{ x T }(c)
var y = struct{ x int }(c)`,
	// A method of a pointer receiver that a value lacks is not
	// declared while the value is held against an interface.
	`var a interface{ m() } = T{}
var b = 1 + "a"
type T struct{}
func (*T) m(x undefined1) {}`,
	// A function that the value of a constant refers to is checked
	// outside the constant's declaration: iota is not there.
	`const k = len([1]int{f: 1})
func f(x [iota]int) {}`,
	// What the signature of a function refers to is no reference of
	// the function: x does not wait for y.
	`var x = f
var z = 1
var y = [2]int{z}
func f(a [len(y)]int) {}`,
}

// methodPackages are packages of several files or of package main with
// functions and methods.
var methodPackages = [][]string{
	{"package main\n\nfunc main() {}\nfunc main() {}\nfunc init() {}\nfunc main(x int) {}\nfunc main() int\n"},
	{"package main\n\nfunc main()\nvar main = 1\ntype init int\n"},
	{"package main\n\nvar a = main\nvar b = init\nfunc init() {}\nfunc main() {}\n"},
	{"package p\n\ntype T struct{}\nfunc (T) m() {}\n", "package p\n\nfunc (T) m() {}\nfunc (*T) n() {}\nvar a = T{}.m\nvar b = T.n\n"},
	{"package p\n\nfunc (A) m() {}\n", "package p\n\ntype A = B\n", "package p\n\ntype B struct{ m int }\n"},
	{"package p\n\nfunc f() int {}\n", "//line z.go:7\npackage p\n\nfunc g() int {}\nfunc (T) m() {}\ntype T int\nfunc (T) m() {}\n"},
	{"package p\n\nvar a = f\n", "package p\n\nfunc f()\nvar b = 2\n"},
	{"//go:build go1.20\n\npackage p\n\ntype T struct{}\nfunc (T) m(x any) {}\n"},
	// Errors of receivers and of bodies are reported in the file of
	// the method after every file is read.
	{"package p\n\ntype T *int\nfunc (T) m() int {}\n", "package p\n\nvar x = 1\n\n\nfunc (x *U) n() (int, string) {}\ntype U = int\n"},
	{"package p\n\nvar a interface{ n() } = W(nil)\nvar b interface{ o() } = X(0)\n", "package p\n\ntype W *int\n\n\nfunc (W) n() {}\ntype X int\nfunc (X) o() int {}\n"},
	{"package p\n\nvar a = 1\n", "package p\n\n\nfunc g() int {}\n"},
	{"package p\n\nvar a = 1\n", "package p\n\n\ntype W *int\nfunc (W) n() {}\n"},
}
