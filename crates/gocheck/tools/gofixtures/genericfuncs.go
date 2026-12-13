package main

import "strings"

// genericFuncs are declarations of one file of package p with functions
// that have type parameters: Go checks the body once, against the type
// sets of the constraints.
var genericFuncs = []string{
	// Generic functions as first written: declarations, bodies, and what a type parameter can do by its constraint.
	`func f[P any](x P) P { return x }`,
	`func f[P any, Q interface{ ~int }](x P, y Q) (P, Q) { var z P; _ = z; return x, y + 1 }`,
	`func init[P any]() {}
func g[P any]()
func h[P any, P int]() {}`,
	`func f[P comparable](x, y P) bool { return x == y }
func g[P any](x, y P) bool { return x == y }`,
	`func f[P ~int | ~float64](x P) P { return x * 2 + P(1) }
func g[P ~string](x P) string { return string(x) + "a" }`,
	`func f[P any](x P) { var i interface{} = x; _ = i; var p *P = &x; *p = x }
func g[P any](x P) { var y int = x }`,
	`func f[P interface{ m() int }](x P) int { return x.m() }`,
	`func f[P ~[]int](x P) int { return x[0] + len(x) }`,
	`func f[P any]() { type L struct{ p P }; var l L; _ = l.p }`,
	`func f[P ~int, Q ~int](x P, y Q) { _ = x + y; _ = P(y); _ = x < 1; _ = x << 2; _ = -x }`,
	// Assigning to and from a type parameter: each type of the type set must take the value.
	`type I interface{ m() }
type S []int
type N int
func a1[P ~int](x P) int       { var y int = x; return y }
func a2[P int](x P) int         { var y int = x; return y }
func a3[P ~[]int](x P) []int    { var y []int = x; return y }
func a4[P ~[]int](x []int) P    { var y P = x; return y }
func a5[P ~[]int | ~[]string](x []int) P { var y P = x; return y }
func a6[P ~[]int](x P) S        { var y S = x; return y }
func a7[P ~[]int](x S) P        { var y P = x; return y }
func a8[P I](x P) I             { var y I = x; return y }`,
	`type I interface{ m() }
type S []int
type N int
func a9[P any](x P) I           { var y I = x; return y }
func a10[P I](x I) P            { var y P = x; return y }
func a11[P any](x P) any        { var y any = x; return y }
func a12[P chan int](x P) <-chan int { var y <-chan int = x; return y }
func a13[P <-chan int | chan int](x P) <-chan int { var y <-chan int = x; return y }
func a14[P, Q any](x P) Q       { var y Q = x; return y }
func a15[P ~[]int, Q ~[]int](x P) Q { var y Q = x; return y }
func a16[P *int | []int](x P)   { x = nil; _ = x }`,
	`type I interface{ m() }
type S []int
type N int
func a17[P *int | int](x P)     { x = nil; _ = x }
func a18[P any](x P)            { x = nil; _ = x }
func a19[P ~int | ~string](x P) { x = 1; _ = x }
func a20[P ~int | ~int8](x P)   { x = 1000; _ = x }
func a21[P ~int | ~float64](x P) { x = 1.5; _ = x }
func a22[P interface{ ~int; m() }](x P) I { var y I = x; return y }
func a23[P interface{ ~[]int; m() }](x P) []int { var y []int = x; return y }
func a24[P ~struct{ f int }](x P) struct{ f int } { return x }`,
	`type I interface{ m() }
type S []int
type N int
func a25[P ~struct{ f int }](x struct{ f int }) P { return x }
func a26[P ~[]int | ~[]string](x P) []int { return x }
func a27[P interface{ int; string }](x P) int { return x }
func a28[P *N](x P) I { return x }
func a29[P ~func()](x P) func() { return x }
func a30[P ~func()](x func()) P { return nil }`,
	// Conversions to and from type parameters, of values and of constants.
	`type I interface{ m() }
type S []int
func c1[P ~int](x P) int             { return int(x) }
func c2[P ~int](x int) P             { return P(x) }
func c3[P ~int | ~string](x P) int   { return int(x) }
func c4[P ~int | ~string](x int) P   { return P(x) }
func c5[P ~int, Q ~float64](x P) Q   { return Q(x) }
func c6[P ~int | ~string, Q ~float64 | ~[]byte](x P) Q { return Q(x) }
func c7[P any](x P) int              { return int(x) }
func c8[P any](x int) P              { return P(x) }`,
	`type I interface{ m() }
type S []int
func c9[P any, Q any](x P) Q         { return Q(x) }
func c10[P ~int]() P                 { return P(1) }
func c11[P ~int8]() P                { return P(1000) }
func c12[P ~int | ~string]() P       { return P(1) }
func c13[P ~int | ~string]() P       { return P("a") }
func c14[P ~[]byte | ~string]() P    { return P("a") }
func c15[P any]() P                  { return P(1) }
func c16[P ~float64 | ~int]() P      { return P(1.5) }`,
	`type I interface{ m() }
type S []int
func c17[P ~float64 | ~float32]() P  { return P(1.5) }
func c18[P interface{ int; string }]() P { return P(1) }
func c19[P ~[]int](x P) [1]int       { return [1]int(x) }
func c20[P ~[]int](x P) *[1]int      { return (*[1]int)(x) }
func c21[P *int](x P) *int           { return (*int)(x) }
func c22[P any](x *P) *int           { return (*int)(x) }
func c23[P ~int](x *P) *int          { return (*int)(x) }
func c24[P I](x P) I                 { return I(x) }`,
	`type I interface{ m() }
type S []int
func c25[P I](x I) P                 { return P(x) }
func c26[P ~string](x P) []byte      { return []byte(x) }
func c27[P ~[]byte | ~[]rune](x string) P { return P(x) }
func c28[P ~int](x P) any            { return any(x) }
func c29[P ~int]() P                 { return P(nil) }
func c30[P ~int | ~uint]() P         { return P(-1) }
func c31[P ~int | ~[]int](x P) P     { return P(x) }
func c32[P ~string]() P              { return P(65) }`,
	"type I interface{ m() }\ntype S []int\nfunc c33[P ~string | ~int]() P       { const c = 65; return P(c) }\nfunc c34[P ~struct{ f int } | ~int, Q ~struct{ f int `a:\"b\"` }](x P) Q { return Q(x) }",
	// Comparisons of values of type-parameter type.
	`type I interface{ m() }
func e1[P comparable](x, y P) bool        { return x == y }
func e2[P any](x, y P) bool               { return x == y }
func e3[P ~int](x, y P) bool              { return x < y }
func e4[P ~int | ~[]int](x, y P) bool     { return x == y }
func e5[P ~int | ~[]int](x, y P) bool     { return x < y }
func e6[P ~[]int](x P) bool               { return x == nil }
func e7[P ~[]int | ~int](x P) bool        { return x == nil }
func e8[P any](x P) bool                  { return x == nil }`,
	`type I interface{ m() }
func e9[P ~int](x P) bool                 { return x == 1 }
func e10[P ~int | ~string](x P) bool      { return x == 1 }
func e11[P ~int](x P, y int) bool         { return x == y }
func e12[P, Q comparable](x P, y Q) bool  { return x == y }
func e13[P comparable](x P, y any) bool   { return x == y }
func e14[P I](x P, y I) bool              { return x == y }
func e15[P interface{ comparable; m() }](x P, y I) bool { return x == y }
func e16[P ~struct{ f []int }](x, y P) bool { return x == y }`,
	`type I interface{ m() }
func e17[P ~[2]func()](x, y P) bool       { return x == y }
func e18[P interface{ int; string }](x, y P) bool { return x == y }
func e19[P ~int | ~string](x, y P) bool   { return x <= y }
func e20[P ~int | ~bool](x, y P) bool     { return x <= y }
func e21[P comparable](x, y P) bool       { return x < y }
func e22[P comparable](x P) bool          { return 1 < x }
func e23[P ~[]int](x P, y []int) bool     { return x == y }
func e24[P any](x [2]P, y [2]P) bool      { return x == y }`,
	`type I interface{ m() }
func e25[P any](x struct{ f P }) bool     { return x == x }
func e26[P comparable](x struct{ f P }) bool { return x == x }
func e27[P *int](x P) bool                { return x == nil }
func e28[P ~float64](x P) bool            { return x == "a" }
func e29[P ~int](x P) P { switch x { case 1: case "a": }; return x }
func e30[P any](x P) P { switch x { case x: }; return x }`,
	// Operators with one operand, receives, sends and what a pointer points to.
	`type C chan int
func u1[P ~int](x P) P                 { return -x }
func u2[P ~int | ~string](x P) P       { return -x }
func u3[P ~int | ~float64](x P) P      { return ^x }
func u4[P ~bool](x P) P                { return !x }
func u5[P any](x P) P                  { return +x }
func u6[P ~int](x P) *P                { return &x }
func u7[P chan int](x P) int           { return <-x }
func u8[P chan int | <-chan int](x P) int { return <-x }`,
	`type C chan int
func u9[P chan int | chan<- int](x P) int { return <-x }
func u10[P chan int | chan string](x P) int { return <-x }
func u11[P chan int | int](x P) int    { return <-x }
func u12[P any](x P) int               { return <-x }
func u13[P <-chan int | chan<- int](x P) int { return <-x }
func u14[P chan int](x P)              { x <- 1 }
func u15[P chan int | <-chan int](x P) { x <- 1 }
func u16[P chan int | chan<- int](x P) { x <- 1 }`,
	`type C chan int
func u17[P any](x P)                   { x <- 1 }
func u18[P chan<- int | chan<- string](x P) { x <- 1 }
func u19[P ~int](x P) P                { return ~x }
func u20[P ~string](x P) P             { return ~x }
func u21[P chan E, E any](x P) E       { v, ok := <-x; _ = ok; return v }
func u22[P ~int](x chan P) P           { return <-x }
func u23[P interface{ chan int; m() }](x P) int { return <-x }
func u24[P interface{ int; string }](x P) int { return <-x }`,
	`type C chan int
func u25[P C | chan int](x P) int     { return <-x }
func u26[P C | <-chan string](x P) int { return <-x }
func u27[P ~int](x *P) P               { return *x }
func u28[P *int](x P) int              { return *x }
func u29[P *int | *string](x P) int    { return *x }
func u30[P any](x P) int               { return *x }`,
	// Operators with two operands, shifts and untyped constants beside a type parameter.
	`func o1[P ~int](x, y P) P               { return x + y }
func o2[P ~int | ~string](x, y P) P     { return x + y }
func o3[P ~int | ~string](x, y P) P     { return x - y }
func o4[P ~int | ~float64](x, y P) P    { return x % y }
func o5[P ~int](x P) P                  { return x + 1 }
func o6[P ~int | ~string](x P) P        { return x + 1 }
func o7[P ~int | ~float64](x P) P       { return x + 1.5 }
func o8[P ~int | ~float64](x P) P       { return x / 0 }`,
	`func o9[P ~float64](x P) P              { return x / 0 }
func o10[P ~int](x P) P                 { return x / 0 }
func o11[P ~int](x P, y int) P          { return x + y }
func o12[P, Q ~int](x P, y Q) P         { return x + y }
func o13[P ~int](x P) P                 { return x << 1 }
func o14[P ~int | ~float64](x P) P      { return x << 1 }
func o15[P ~int](x P, s P) P            { return x << s }
func o16[P ~float64](x int, s P) int    { return x << s }`,
	`func o17[P ~int](s P) int               { return 1 << s }
func o18[P ~int](s P) P                 { var x P = 1 << s; return x }
func o19[P ~uint | ~int](x int, s P) int { return x >> s }
func o20[P ~bool](x, y P) P             { return x && y }
func o21[P ~int](x, y P) P              { return x && y }
func o22[P ~int](x P) P                 { x++; x += 2; x <<= 1; return x }
func o23[P ~string](x P) P              { x++; return x }
func o24[P ~string](x P) P              { x += "a"; return x }`,
	`func o25[P any](x P) P                  { x += x; return x }
func o26[P ~int | ~uint8](x P) P        { return x + 1000 }
func o27[P ~int](x P) bool              { return x+1 == 2 }
func o28[P ~int](x P) float64           { return float64(x) + 1.5 }
func o29[P ~int]() P                    { const c = 1; return c + 2 }
func o30[P ~complex128](x P) P          { return x + 1i }
func o31[P ~int](x P) P                 { return 1.0 << x }
func o32[P ~int](x P) P                 { return x + nil }`,
	`func o33[P ~int](x P) P                 { return x + "a" }
func o34[P ~int8](x P) P                { return x << 100 }
func o35[P ~int](x P) P                 { return x << -1 }
func o36[P ~int](x P) P                 { return x << 1.5 }`,
	// Index and slice expressions of a value whose type is a type parameter.
	`type MS []int
func i1[P ~[]int](x P) int               { return x[0] }
func i2[P ~[]int | ~[3]int](x P) int     { return x[2] }
func i3[P ~[]int | ~[3]int](x P) int     { return x[3] }
func i4[P ~[3]int | ~[]int](x P) int     { return x[3] }
func i5[P ~[5]int | ~[3]int](x P) int    { return x[4] }
func i6[P ~string](x P) byte             { return x[0] }
func i7[P ~string | ~[]byte](x P) byte   { return x[0] }
func i8[P ~string | ~[]byte](x P)        { x[0] = 1 }`,
	`type MS []int
func i9[P ~[]byte](x P)                  { x[0] = 1 }
func i10[P ~map[string]int](x P) int     { return x["a"] }
func i11[P ~map[string]int | ~map[string]int](x P) int { v, ok := x["a"]; _ = ok; return v }
func i12[P ~map[string]int | ~[]int](x P) int { return x[0] }
func i13[P ~map[string]int | ~map[int]int](x P) int { return x[0] }
func i14[P ~[]int | ~[]string](x P)      { _ = x[0] }
func i15[P any](x P)                     { _ = x[0] }
func i16[P *[3]int](x P) int             { return x[5] }`,
	`type MS []int
func i17[P *[3]int | []int](x P) *int    { return &x[1] }
func i18[P [3]int](x P) *int             { return &x[1] }
func i19[P [3]int]() int                 { return P{}[1] }
func i20[P ~[]int](x P) int              { return x[0, 1] }
func i21[P ~map[string]int](x P) int     { return x[1] }
func i22[P ~[]int, I ~int](x P, i I) int { return x[i] }
func i23[P ~[]int, I ~float64](x P, i I) int { return x[i] }
func i24[P ~[]int, I ~int | ~string](x P, i I) int { return x[i] }`,
	`type MS []int
func i25[P interface{ ~[]int; m() }](x P) int { return x[0] }
func i26[P *int](x P) int                { return x[0] }
func i27[P interface{ []int; string }](x P) { _ = x[0] }
func s1[P ~[]int](x P) P                 { return x[1:2] }
func s2[P ~[]int | ~[]string](x P)       { _ = x[1:2] }
func s3[P ~string](x P) P                { return x[1:2] }
func s4[P ~string | ~[]byte](x P) P      { return x[1:2] }
func s5[P ~string | ~[]byte](x P) P      { return x[1:2:3] }`,
	`type MS []int
func s6[P any](x P)                      { _ = x[1:2] }
func s7[P ~[3]int](x P) []int            { return x[1:2] }
func s8[P ~[3]int | ~[]int](x P) []int   { return x[1:2] }
func s9[P *[3]int](x P) []int            { return x[1:5] }
func s10[P ~[]int | ~[]int](x P) []int   { return x[2:1] }
func s11[P ~string | ~[]int](x P)        { _ = x[:] }
func s12[P ~int](x P)                    { _ = x[:] }
func s13[P MS | []int](x P) P            { return x[:] }`,
	`type MS []int
func s14[P MS | string](x P) P           { return x[:] }`,
	// Built-in functions with arguments of type-parameter type.
	`func l1[P ~[]int](x P) int                { return len(x) + cap(x) }
func l2[P ~string](x P) int               { return len(x) }
func l3[P ~string](x P) int               { return cap(x) }
func l4[P ~map[int]int | ~[]int](x P) int { return len(x) }
func l5[P ~map[int]int | ~[]int](x P) int { return cap(x) }
func l6[P any](x P) int                   { return len(x) }
func l7[P ~[3]int](x P) int               { const c = len(x); return c }
func l8[P *[3]int | chan int](x P) int    { return cap(x) }`,
	`func l9[P ~int | ~[]int](x P) int         { return len(x) }
func k1[P ~map[int]int | ~[]int](x P)     { clear(x) }
func k2[P ~map[int]int | ~[3]int](x P)    { clear(x) }
func k3[P any](x P)                       { clear(x) }
func k4[P chan int | chan<- int](x P)     { close(x) }
func k5[P chan int | <-chan int](x P)     { close(x) }
func k6[P chan int | int](x P)            { close(x) }
func k7[P any](x P)                       { close(x) }`,
	`func k8[P ~map[int]int | ~map[int]string](x P) { delete(x, 1) }
func k9[P ~map[int]int | ~map[string]int](x P) { delete(x, 1) }
func k10[P ~map[int]int | ~[]int](x P)    { delete(x, 1) }
func k11[P any](x P)                      { delete(x, 1) }
func k12[P ~map[K]int, K comparable](x P, k K) { delete(x, k) }
func m1[P ~[]int]() P                     { return make(P, 1) }
func m2[P ~[]int]() P                     { return make(P) }
func m3[P ~[]int | ~map[int]int]() P      { return make(P, 1) }`,
	`func m4[P ~map[int]int | ~map[int]int]() P { return make(P) }
func m5[P ~[]int | ~int]() P              { return make(P, 1) }
func m6[P any]() P                        { return make(P) }
func m7[P chan int | chan<- int]() P      { return make(P) }
func m8[P chan int | chan string]() P     { return make(P) }
func m9[P <-chan int | chan<- int]() P    { return make(P, 1, 2, 3) }
func m10[P ~int]() *P                     { return new(P) }
func c1[P ~[]int](x, y P) int             { return copy(x, y) }`,
	`func c2[P ~[]int, Q ~[]string](x P, y Q) int { return copy(x, y) }
func c3[P ~[]byte, Q ~string](x P, y Q) int { return copy(x, y) }
func c4[P ~[]byte, Q ~string | ~[]byte](x P, y Q) int { return copy(x, y) }
func c5[P ~[]byte, Q ~string | ~[]int](x P, y Q) int { return copy(x, y) }
func c6[P ~[]int, Q ~string](x P, y Q) int { return copy(x, y) }
func c7[P ~[]int | ~[]string](x P, y []int) int { return copy(x, y) }
func c8[P any](x P, y []int) int          { return copy(x, y) }
func c9[P any](x []int, y P) int          { return copy(x, y) }`,
	`func c10[P ~[]int | ~[3]int](x P, y []int) int { return copy(x, y) }
func a1[P ~[]int](x P) P                  { return append(x, 1) }
func a2[P ~[]int | ~[]string](x P) P      { return append(x) }
func a3[P ~[]byte, Q ~string](x P, y Q) P { return append(x, y...) }
func a4[P ~[]byte, Q ~string | ~[]byte](x P, y Q) P { return append(x, y...) }
func a5[P ~[]byte, Q ~[]byte](x P, y Q) P { return append(x, y...) }
func a6[P ~[]byte, Q ~[]byte | ~int](x P, y Q) P { return append(x, y...) }
func a7[P any](x P) P                     { return append(x, 1) }`,
	`func a8[P ~[]E, E any](x P, e E) P        { return append(x, e, e) }
func a9[P ~[]int, Q ~[]int](x P, y Q) P   { return append(x, y...) }
func a10[P ~[]int, Q ~[]int | ~[]string](x P, y Q) P { return append(x, y...) }`,
	// complex, real and imag make a type parameter of their own; min, max and package unsafe.
	`import "unsafe"
func n1[P ~complex128](x P) float64         { return real(x) }
func n2[P ~complex128 | ~complex64](x P)    { _ = imag(x) }
func n3[P ~complex128 | ~float64](x P)      { _ = imag(x) }
func n4[P any](x P)                         { _ = real(x) }
func n5[P ~float64](x, y P)                 { _ = complex(x, y) }
func n6[P ~float64 | ~float32](x P)         { _ = complex(x, 1) }
func n7[P ~float64 | ~int](x P)             { _ = complex(x, x) }
func n8[P ~float64, Q ~float64](x P, y Q)   { _ = complex(x, y) }`,
	`import "unsafe"
func n9[P ~complex128](x P) P               { r := real(x); var f float64 = r; return P(complex(f, 0)) }
func n10[P ~float64](x P)                   { c := complex(x, x); _ = real(c) }
func x1[P ~int | ~string](x, y P) P         { return max(x, y) }
func x2[P ~int | ~bool](x, y P) P           { return min(x, y) }
func x3[P ~int](x P) P                      { return max(x, 1) }
func x4[P ~int | ~float64](x P) P           { return max(x, 1.5) }
func x5[P any](x P) P                       { return max(x) }
func x6[P ~int, Q ~int](x P, y Q) P         { return max(x, y) }`,
	`import "unsafe"
func p1[P any](x P)                         { print(x); println(x, 1); panic(x) }
func z1[P any](x P) uintptr                 { return unsafe.Sizeof(x) }
func z2[P any](x P) uintptr                 { const c = unsafe.Sizeof(x); return c }
func z3[P any](x struct{ a int; b P }) uintptr { return unsafe.Offsetof(x.b) + unsafe.Alignof(x) }
func z4[P *int | *int](x P)                 { _ = unsafe.Slice(x, 1) }
func z5[P *int | *string](x P)              { _ = unsafe.Slice(x, 1) }
func z6[P ~[]int | ~[]int](x P)             { _ = unsafe.SliceData(x) }
func z7[P ~[]int | ~[]string](x P)          { _ = unsafe.SliceData(x) }`,
	`import "unsafe"
func z8[P ~string](x P)                     { _ = unsafe.StringData(x) }
func z9[P ~*byte](x P)                      { _ = unsafe.String(x, 1) }
func z10[P ~int](x unsafe.Pointer, n P)     { _ = unsafe.Add(x, n) }
func z11[P ~string](x unsafe.Pointer, n P)  { _ = unsafe.Add(x, n) }
func z12[P ~uintptr](x P) unsafe.Pointer    { return unsafe.Pointer(x) }
func z13[P unsafe.Pointer | uintptr](x P) unsafe.Pointer { return unsafe.Pointer(x) }
func z14[P ~[3]int](x P)                    { const c = unsafe.Sizeof(x) }
func z15[P any]()                           { var a [unsafe.Sizeof(*new(P))]int; _ = a }`,
	// Composite literals of a type parameter, and fields and methods of one.
	`type S struct{ f int }
func (S) m()                             {}
func t1[P ~[]int]() P                    { return P{1, 2} }
func t2[P ~[]int | ~[3]int]() P          { return P{1, 2} }
func t3[P ~struct{ f int }]() P          { return P{f: 1} }
func t4[P ~struct{ f int }]() P          { return P{1} }
func t5[P ~struct{ f int } | S]() P      { return P{f: 1} }
func t6[P ~map[string]int]() P           { return P{"a": 1} }
func t7[P any]() P                       { return P{} }
func t8[P ~int]() P                      { return P{} }`,
	`type S struct{ f int }
func (S) m()                             {}
func t9[P ~[]int | ~[]string]() P        { return P{} }
func t10[P ~[]int]() []P                 { return []P{{1}, {2}} }
func t11[P *S]() []P                     { return []P{{1}} }
func t12[P *S | *S]() []P                { return []P{{f: 1}} }
func t13[P ~[2]int]() P                  { return P{1, 2, 3} }
func t14[P ~[]E, E ~int]() P             { return P{1, E(2)} }
func t15[P ~struct{ f int }]() P         { return P{g: 1} }
func t16[P interface{ ~[]int; m() }]() P { return P{1} }`,
	`type S struct{ f int }
func (S) m()                             {}
func t17[P ~[]int | ~[]int]() P          { return P{0: 1, 0: 2} }
func t18[P any]() map[P]int              { return map[P]int{} }
func t19[P comparable](x P) map[P]int    { return map[P]int{x: 1, x: 2} }
func t20[P ~int]() map[P]int             { return map[P]int{1: 1, 1: 2} }
func t21[P ~func()]() P                  { return P{} }
func t22[P ~*S]() P                      { return &P{} }
func t23[P ~[]int](x P) *P               { return &x }
func t24[P ~struct{ f int }](x P) int    { return x.f }`,
	`type S struct{ f int }
func (S) m()                             {}
func t25[P *S](x P) int                  { return x.f }
func t26[P ~struct{ f int } | ~struct{ f int }](x P) int { return x.f }
func t27[P S](x P) int                   { return x.f }
func t28[P interface{ m() }](x P)        { x.m() }
func t29[P interface{ m() }](x *P)       { x.m() }
func t30[P any](x P)                     { x.m() }
func t31[P S](x P)                       { x.m() }
func t32[P interface{ S; m() }](x P)     { x.m(); _ = x.f }`,
	`type S struct{ f int }
func (S) m()                             {}
func t33[P interface{ m() }](x P)        { f := x.m; f(); g := P.m; g(x) }
func t34[P interface{ *S; m() }](x P)    { x.m(); _ = x.f }`,
	// Range, calls, type switches, conditions and results in generic functions.
	`type S struct{ f int }
type I interface{ m() }
func r1[P ~[]int](x P)                 { for i, v := range x { _, _ = i, v } }
func r2[P ~[]int | ~[3]int](x P)       { for i, v := range x { _, _ = i, v } }
func r3[P ~[]int | ~[]string](x P)     { for i, v := range x { _, _ = i, v } }
func r4[P ~string](x P)                { for i, v := range x { _, _ = i, v } }
func r5[P ~int](x P)                   { for i := range x { _ = i } }
func r6[P ~int | ~uint](x P)           { for i := range x { _ = i } }
func r7[P any](x P)                    { for i := range x { _ = i } }
func r8[P chan int | <-chan int](x P)  { for v := range x { _ = v } }`,
	`type S struct{ f int }
type I interface{ m() }
func r9[P chan int | chan<- int](x P)  { for v := range x { _ = v } }
func r10[P ~map[string]int](x P)       { for k, v := range x { _, _ = k, v } }
func r11[P ~func(func(int) bool)](x P) { for v := range x { _ = v } }
func r12[P ~func(Y), Y ~func(int) bool](x P) { for v := range x { _ = v } }
func r13[P ~func(Y), Y any](x P)       { for v := range x { _ = v } }
func r14[P ~func(Y), Y ~func(int) bool | ~func(string) bool](x P) { for v := range x { _ = v } }
func r15[P *[3]int](x P)               { for i, v := range x { _, _ = i, v } }
func r16[P ~int](x P)                  { for i, v := range x { _, _ = i, v } }`,
	`type S struct{ f int }
type I interface{ m() }
func r17[P ~int]()                     { var p P; for p = range 10 { } }
func r18[P ~int]()                     { for i := range P(10) { _ = i } }
func f1[P ~func() int](x P) int        { return x() }
func f2[P ~func() int | ~func() int](x P) int { return x() }
func f3[P ~func() int | ~func() string](x P)  { x() }
func f4[P ~func() int | ~int](x P)     { x() }
func f5[P any](x P)                    { x() }
func f6[P ~func(int)](x P)             { x(1); x("a"); x() }`,
	`type S struct{ f int }
type I interface{ m() }
func f7[P ~func(...int)](x P)          { x(1, 2); x([]int{}...) }
func f8[P ~func(P)](x P)               { x(x) }
func f9[P interface{ ~func(); m() }](x P) { x(); x.m() }
func w1[P any](x P)                    { switch x.(type) {} }
func w2[P any](x P)                    { _ = x.(int) }
func w3[P I](x P)                      { _ = x.(I) }
func w4[P any](x P)                    { switch any(x).(type) { case P: case int: case []P: } }
func w5[P, Q any](x any)               { switch x.(type) { case P: case Q: case P: } }`,
	`type S struct{ f int }
type I interface{ m() }
func w6[P any](x any) P                { return x.(P) }
func w7[P I](x I) P                    { return x.(P) }
func w8[P any](x I) P                  { return x.(P) }
func w9[P ~int](x I) P                 { return x.(P) }
func b1[P ~bool](x P)                  { if x {}; for x {} }
func b2[P ~bool | ~int](x P)           { if x {} }
func b3[P any](x P)                    { if x {} }
func g1[P any](x P)                    { go x(); defer x() }`,
	`type S struct{ f int }
type I interface{ m() }
func h1[P any](x P) (y P)              { return }
func h2[P any](x P) P                  { }
func h3[P any]() P                     { var zero P; return zero }
func h4[P any]() (P, error)            { return *new(P), nil }
func h5[P any, Q any](x P) (P, Q)      { return x, x }`,
	// Generic types, closures and plain statements inside generic functions.
	`type T[P any] struct{ f P }
type E1[P any] struct{ P }
type E2[P any] struct{ *P }
type E3[P any] struct{ T[P] }
func v1[P any](x T[P]) P               { return x.f }
func v2[P any](x P) T[P]               { return T[P]{x} }
func v3[P any](x P) T[P]               { return T[P]{f: x} }
func v4[P any](x P) T[int]             { return T[int]{x} }
func v5[P ~int](x P) T[int]            { return T[int]{int(x)} }
func v6[P any](x []P) []T[P]           { var r []T[P]; for _, v := range x { r = append(r, T[P]{v}) }; return r }
func v7[P comparable](m map[P]T[P], k P) P { return m[k].f }
func v8[P any](m map[P]int)            {}`,
	`type T[P any] struct{ f P }
type E1[P any] struct{ P }
type E2[P any] struct{ *P }
type E3[P any] struct{ T[P] }
func v9[P any]() { type L struct{ a P; b []P }; var l L; _ = l.a; _ = l.b[0] }
func v10[P any]() { type L[Q any] struct{ a P; b Q } }
func v11[P any](x P) func() P          { return func() P { return x } }
func v12[P any](x P) { var f func(P) P = func(y P) P { return y }; _ = f(x) }
func v13[P any](x P) { const c = 1; var a [c]P; a[0] = x; _ = a }
func v14[P any](x ...P) []P            { return x }
func v15[P any](x ...P) int            { return len(x) }
func v16[P ~[]E, E any](x P) E         { return x[0] }`,
	`type T[P any] struct{ f P }
type E1[P any] struct{ P }
type E2[P any] struct{ *P }
type E3[P any] struct{ T[P] }
func v17[P ~[]E, E any](x P) E         { for _, e := range x { return e }; var z E; return z }
func v18[P interface{ *E }, E any](x P) E { return *x }
func v19[P interface{ ~[]E }, E interface{ ~int | ~string }](x P) E { return x[0] + x[1] }
func v20[K comparable, V any](m map[K]V) []K { r := make([]K, 0, len(m)); for k := range m { r = append(r, k) }; return r }
func v21[P any](x P) any               { return x }
func v22[P any](x P) interface{ m() }  { return x }
func v23[P interface{ m() }](x P) interface{ m() } { return x }
func v24[P interface{ m() }](x P) interface{ n() } { return x }`,
	`type T[P any] struct{ f P }
type E1[P any] struct{ P }
type E2[P any] struct{ *P }
type E3[P any] struct{ T[P] }
func v25[P interface{ ~int; m() }](x P) interface{ m() } { return x }
func v26[P any](p *P) P                { return *p }
func v27[P any](p *P, x P)             { *p = x }
func v28[P any](c chan P, x P) P       { c <- x; return <-c }
func v29[P any](f func(P) P, x P) P    { return f(x) }
func v30[P any](f func(...P), x P)     { f(x, x); f() }
func v31[P, Q any](x P, y Q)           { x = y }
func v32[P any](x, y P)                { x, y = y, x }`,
	`type T[P any] struct{ f P }
type E1[P any] struct{ P }
type E2[P any] struct{ *P }
type E3[P any] struct{ T[P] }
func v33[P any](x P)                   { var y = x; y = x; _ = y }
func v34[P any](x P)                   { y := x; y, z := x, x; _, _ = y, z }
func v35[P any](x P) (r struct{ a, b P }) { r.a, r.b = x, x; return }
func v36[P fmt](x P)                   {}
func v37[P int | string](x P) string   { return string(x) }
func v38[P int | string](x P) int      { var y int = x; return y }`,
	// An array length inside a generic type that has a value of type-parameter type.
	`import "unsafe"

type A1[P any] [unsafe.Sizeof(*new(P))]int
type A2[P any] [len([1]P{})]int
type A3[P ~int] [P(1)]int
type A4[P any] struct{ a [unsafe.Sizeof(struct{ x P }{})]int }
type A5[P ~[4]int] [len(P{})]int
type A6[P any] [cap([2]P{}) + 1]P
type A7[P ~int] [1 << P(1)]int
type A8[P any] [unsafe.Sizeof(int(0))]P
type A9[P ~string] [len(P("ab"))]int
type A10[P any] [unsafe.Offsetof(struct{ a int; b P }{}.b)]int
type A11[P ~int] [unsafe.Sizeof(P(0))]int
type A12[P interface{ ~[2]int | ~[3]int }] [len(P{})]int
type A13[P any] interface{ m([unsafe.Alignof(*new(P))]int) }`,
	// What deliberate breaks of the checker and the large recordings asked for: the shortest array of a type set,
	// slices of strings beside slices of bytes, a comparison whose second operand alone is a type parameter,
	// constants that do not fit a type of the set, a broken type parameter list, constraints with a method twice,
	// and type sets that are empty.
	`func i1[P [2]int | [3]int](p P) int { return p[1] + p[2] + p[3] }
func i2[P [3]int | [2]int](p P) int { return p[1] + p[2] + p[3] }
func i3[P [0]int | [3]int](p P) int { return p[0] }
func i4[P [3]int | [3]int](p *P) int { return p[2] + p[3] }
func i5[P []int | [2]int](p P) int { return p[5] }
func i6[P [2]int | []int](p P) int { return p[5] }`,
	`func s1[P ~string | ~[]byte](p P) { var a string = p[1:]; var b []byte = p[1:]; var c P = p[1:]; _, _, _ = a, b, c }
func s2[P ~string](p P) { var a string = p[1:]; var c P = p[1:2:3]; _, _ = a, c }
func s3[P ~string | ~[]int](p P) { _ = p[1:]; var a int = p[1:] }
func s4[P ~[]int | ~string | ~[]bool](p P) { var a int = p[1:] }
func s5[P ~[]int | ~[]bool | ~string](p P) { var a int = p[1:] }
func s6[P ~[]int | ~[]bool | ~[]uint8](p P) { var a int = p[1:] }
func s7[P ~string | ~[]uint8](p P) { var a int = append(p[1:], 1) }
func s8[P any](p P) { _ = p[1:] }
func s9[P interface{ int; string }](p P) { _ = p[1:] }`,
	`func c1[P ~[]int](x []int, y P) bool { return x < y }
func c2[P ~[]int](x []int, y P) bool { return y < x }
func c3[P ~int](x int, y P) bool { return x < y }
func c4[P any, R []P](x []P, y R) { _ = x < y; _ = x == y; _ = y == x }
func c5[P interface{ int; string }](x, y P) bool { return x == y }
func c6[P interface{ m() }](x, y P) bool { return x == y }
func c7[P interface{ comparable; []int }](x, y P) bool { return x == y }
func c8[P any](x, y P) bool { return x == y }
func c9[P ~func()](x, y P) bool { return x == y }
func c10[P ~func() | ~[]int](x P) bool { return x == nil }`,
	`func k1[P ~float32](x P) { _ = P(1 << 1000); _ = P(1e1000) }
func k2[P ~int8 | ~float32](x P) { _ = P(300); _ = P(1.5) }
func k3[P ~float32 | ~int8](x P) { _ = P(300); _ = P(1.5) }
func k4[P ~[]int, int *int](i P) { _ = P("a") }
func k5[P ~[]byte | ~[]rune](i P) { _ = P("a") }
func k6[P ~[]byte | ~string, Q ~[]Q](i P) { _ = P("a"); _ = Q("a") }
func k7[P ~complex64](x P) { _ = P(1 << 1000) }`,
	`type V = map[T][]T
func T [...]T
const c = T`,
	`func n1[P interface{ m(); m() }](p P) { var x P = p; _ = x }
func n2[P interface{ m(); m() }](p P) { x := p; _ = x }
func n3[P ~complex64 | ~complex128](p P) { r := real(p); var q float32 = r; _ = imag(p) + r; _ = complex(r, r) }
func n4[P ~complex64, Q interface{ m(); m() }](p P, q Q) { r := real(p); _ = r }`,
	`func e1[P interface{ int; string }](p P) { var s string = p; p.x = 1 }
func e2[P interface{ int; m() }](p P) { var s string = p }
func e3[P interface{ ~int; ~string }](p P) { var q P = 1.5; var s string = p; var t string = q }`,
	`func i7[P [3]int | [0]int](p P) int { return p[0] }
func i8[P [3]int | [0]int | [2]int](p *P) int { return p[1] }
func k8[P ~float32](x P) { _ = P(1 << 200); _ = P(1e39) }
func k9[P ~float32 | ~int](x P) { _ = P(1 << 200) }
func n5[P interface{ m(); m() }](p P) { var x P = p; var y int = "a"; _, _ = x, y }
func n6[P ~complex64](p P) { r := real(p); var y int = "a"; _ = r }`,
	// A conversion to a type parameter asks for the type set of its constraint before the argument is read:
	// in an old file the element of the constraint is reported before what the argument names.
	`func G[Q ~int8 | ~uint](x [complex128(Q(a)) & 1]int) {}`,
	`func G[Q ~int8 | ~uint](x [Q(a)]int, y undefined) {}`,
}

var (
	// funcBounds are the constraints of the type parameters of a
	// random generic function: type sets that its body can index,
	// call, range over, add, compare, receive from or look into, and
	// ones it cannot.
	funcBounds = []string{"any", "any", "any", "comparable", "comparable", "~int", "~int", "int", "~int | ~string",
		"~int | ~float64", "~int8 | ~uint", "~float64 | ~float32", "~complex128", "~complex128 | ~complex64", "~string",
		"~string | ~[]byte", "~bool", "~[]int", "~[]int", "~[]int | ~[3]int", "~[]int | ~[]string", "~[]byte", "[]Q", "~[]Q",
		"~[2]int | ~[4]int", "*[3]int", "~map[int]string", "~map[int]string | ~map[string]string", "~map[int]int | ~[]int",
		"map[Q]P", "chan int", "chan int | <-chan int", "chan int | chan<- int", "<-chan int | chan<- int", "chan Q",
		"~func() int", "~func(int) int | ~func(int) int", "~func() | ~int", "~func(func(int) bool)", "*int", "*Q",
		"*int | *string", "*T", "~struct{ n int }", "~struct{ n int } | T", "T", "U", "interface{ m() }",
		"interface{ ~int; m() }", "interface{ n() int }", "interface{ comparable; m() }", "interface{ int; string }",
		"interface{ ~[]int; m() }", "error", "~int | error", "P", "[]P", "x", "int | string | []int", "~uintptr",
		"interface{ ~int | ~string; ~string | ~float64 }", "T[P]", "~[]T", "~*T", "any | int"}
	// funcVars are the parameters of a random generic function: the
	// names that the statements of a random body use.
	funcVars = []string{"x", "y", "z", "a", "b", "s", "m", "p", "ch", "c", "f", "t", "e", "i", "v", "r"}
	// boundTypes are the types of the parameters of a random generic
	// function, where P and Q stand for two of its type parameters.
	boundTypes = []string{"P", "P", "P", "P", "Q", "Q", "[]P", "[]P", "*P", "*Q", "map[P]Q", "map[Q]P", "chan P", "<-chan Q",
		"func(P) Q", "func() P", "[2]P", "struct{ n P }", "T", "int", "string", "any", "interface{ m() }", "[]int", "error",
		"func(...P)", "T[P]", "[]T", "map[string]P"}
	// boundValues are values of a random generic function's body that
	// make sense of parameters of type-parameter type, where P and Q
	// stand for two of its type parameters.
	boundValues = []string{"P(x)", "Q(x)", "P(y)", "P(1)", "Q(1.5)", "P(\"a\")", "P(nil)", "P{}", "Q{1, 2}", "P{n: 1}",
		"[]P{x}", "map[P]Q{x: z}", "make(P, 1)", "make(Q)", "new(P)", "*new(Q)", "x[0]", "y[1]", "x[1:2]", "z[:]", "x[y]",
		"len(x)", "cap(y)", "x()", "y(1)", "x.m()", "z.n", "x.n()", "real(x)", "imag(z)", "complex(x, y)", "append(x, y)",
		"append(s, x)", "append(x, 1)", "append(x, s...)", "copy(x, y)", "copy(s, x)", "max(x, y)", "min(x, 1)",
		"min(x, 1.5)", "x == y", "x != z", "x < y", "x == nil", "x == 1", "x + y", "x + 1", "x + 1.5", "x + \"a\"", "x - z",
		"x / 0", "x % y", "-x", "^y", "!x", "+z", "x << y", "x << 1", "1 << x", "x >> z", "x && y", "<-x", "<-z", "*x", "*p",
		"&x", "x.(P)", "any(x).(P)", "any(x).(Q)", "x.(int)", "int(x)", "string(x)", "float64(z)", "[]byte(x)", "any(x)",
		"interface{ m() }(x)", "T(x)", "*p == x", "s[0] == x", "m[x]", "m[z]", "<-ch == x", "f(x)", "f()", "t == x",
		"func() P { return x }", "func(q Q) P { return P(q) }()", "[2]P{x, y}", "struct{ n P }{x}", "x.(type)", "len(P{})",
		"x[len(x)-1]", "x[5]", "(*P)(nil)", "(*Q)(p)", "[]Q(s)", "P(z)", "Q(y)", "x, y", "T[P]{}", "x = y", "c + x"}
	// boundStmts are statements of the body of a random generic
	// function, of the same kind.
	boundStmts = []string{"x = y", "x = z", "x = nil", "x = 1", "x = 1.5", "x = \"a\"", "x, y = y, x", "var q P", "var q Q = x",
		"var q P = 1", "var q int = x", "var q any = x", "var q interface{ m() } = x", "q := x", "x++", "z--", "x += y",
		"x += 1", "x <<= 1", "x <- y", "x <- 1", "z <- x", "ch <- x", "close(x)", "clear(x)", "clear(z)", "delete(x, y)",
		"delete(x, 1)", "delete(m, x)", "x.m()", "x()", "go x()", "defer x()", "return x", "return P(z)", "return *new(P)",
		"return nil", "return 1", "for i, v := range x {\n\t\t_, _ = i, v\n\t}", "for v := range x {\n\t\t_ = v\n\t}",
		"for i, v := range z {\n\t\t_, _ = i, v\n\t}", "for range x {\n\t}", "for x = range y {\n\t}",
		"switch x.(type) {\n\t}", "switch any(x).(type) {\n\tcase P:\n\tcase Q:\n\tcase int:\n\t}",
		"switch x {\n\tcase y:\n\tcase 1:\n\t}", "if x {\n\t}", "if x == y {\n\t}", "for x {\n\t}", "for x < y {\n\t\tx++\n\t}",
		"select {\n\tcase v := <-x:\n\t\t_ = v\n\tcase z <- x:\n\t}", "type L struct{ n P }", "type L[R any] struct {\n\t\ta P\n\t\tb R\n\t}",
		"type L = P", "type L P", "const k = len(x)", "var q [len(P{})]int", "_ = x", "_ = [...]P{x}", "panic(x)", "print(x, z)",
		"*p = x", "s[0] = x", "m[x] = z", "t = T(x)", "x.n = 1", "x[0] = 1", "x[0] = y", "x[y] = z", "*x = 1"}
)

// bound writes the names of a random generic function's type
// parameters in place of P and Q in a text of the lists above.
func (g *generator) bound(text string) string {
	if len(g.tnames) == 0 {
		return text
	}
	return strings.NewReplacer("P", g.tnames[0], "Q", g.tnames[len(g.tnames)-1]).Replace(text)
}

// genericFunc is a random declaration of a function with one to
// three type parameters, whose parameters are mostly of types made
// of them and whose body, of random statements, uses them: now and
// then it has no body, a receiver, or the name of another function.
func (g *generator) genericFunc() string {
	kept := g.tnames
	g.tnames = nil
	out := "func "
	if g.chance(15) {
		out += "(" + pick(g, receivers) + ") "
	}
	if g.chance(6) {
		out += pick(g, funcNames)
	} else {
		out += pick(g, []string{"G", "G", "F", "gen", "H"})
	}
	var fields []string
	for _, name := range []string{"P", "Q", "R"}[:1+g.random.IntN(5)/2] {
		if g.chance(12) {
			name = pick(g, paramNames)
		}
		g.tnames = append(g.tnames, name)
		bound := pick(g, funcBounds)
		if g.chance(8) {
			bound = pick(g, constraints)
		}
		fields = append(fields, name+" "+bound)
	}
	out += g.bound("[" + strings.Join(fields, ", ") + "]")
	out = g.genericRest(out)
	g.tnames = kept
	return out
}

// methodParams are lists of type parameters of a generic method whose
// receiver declares P and Q: some bounds name them, one repeats a name.
var methodParams = []string{"[M any]", "[M ~[]P]", "[M interface{ ~*P }, N any]", "[Q any]", "[M comparable]", "[M P]", "[M any, N ~map[M]P]", "[_ any]"}

// genericMethod is a random method whose receiver has type arguments,
// with parameters, results and a body like those of genericFunc that
// use the type parameters the receiver declares; now and then it has
// type parameters of its own.
func (g *generator) genericMethod() string {
	kept := g.tnames
	g.tnames = nil
	recv := pick(g, recvArgs)
	for _, name := range []string{"P", "Q", "R"} {
		if strings.Contains(recv, name) {
			g.tnames = append(g.tnames, name)
		}
	}
	head := "func (" + recv + ") " + pick(g, funcNames)
	if g.chance(3) {
		own := pick(g, methodParams)
		head += own
		if strings.Contains(own, "M") {
			g.tnames = append(g.tnames, "M")
		}
	}
	out := g.genericRest(head)
	g.tnames = kept
	return out
}

// genericRest is the parameters, results and now and then the body of
// a generic function or method whose declaration so far is out.
func (g *generator) genericRest(out string) string {
	out += "("
	var params []string
	for _, name := range funcVars {
		if g.chance(3) {
			typ := pick(g, boundTypes)
			if g.chance(8) {
				typ = g.typ(1)
			}
			params = append(params, name+" "+g.bound(typ))
		}
	}
	out += strings.Join(params, ", ") + ")"
	if !g.chance(3) {
		out += " " + g.bound(pick(g, []string{"P", "P", "Q", "(P, Q)", "(r P)", "[]P", "*P", "(P, error)", "int", "bool"}))
	}
	if g.chance(20) {
		return out
	}
	out += " {\n"
	for range g.random.IntN(7) {
		switch g.random.IntN(4) {
		case 0:
			out += "\t" + g.stmt(2) + "\n"
		case 1:
			out += "\t" + pick(g, []string{"_ = ", "q := ", "x = ", "return ", "y := ", "var q = "}) + g.bound(pick(g, boundValues)) + "\n"
		default:
			out += "\t" + g.bound(pick(g, boundStmts)) + "\n"
		}
	}
	return out + "}"
}
